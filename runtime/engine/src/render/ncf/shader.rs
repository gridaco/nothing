//! The shaders that authors write: their files, and what a scene says about
//! them.
use super::{
    Element, elements,
    moment::{Moment, Shaders},
};
use crate::{media::probe::check_regular_file, render_policy::ShaderRefused};
use anyhow::{Context, Result, anyhow, bail};
use nothing_format::ncf::{self, NcfDocument, UnqualifiedAttributes, shader::check_name};
use nothing_paint_wgpu::look::{Control, Kind, LONGEST, Program};
use nothing_picture::{Look, Shader, Shared, Value};
use std::{
    fs::File,
    io::Read,
    path::Path,
    sync::{Arc, Mutex, PoisonError, Weak},
};

/// The shaders that some scene has open. A film can link the same one from each
/// of its scenes, and every edit opens all of them again.
static OPEN: Mutex<Vec<Weak<Program>>> = Mutex::new(Vec::new());

/// Read a shader's file. This doesn't run it.
pub(super) fn open(path: &Path) -> Result<Arc<Program>> {
    check_regular_file(path)?;
    let mut text = String::new();
    File::open(path)
        // Of a file that is too long, so much is enough to refuse it.
        .and_then(|file| file.take(LONGEST as u64 + 1).read_to_string(&mut text))
        .with_context(|| format!("read {}", path.display()))?;
    let file = path.to_owned();
    let shader = Shader { file, text };
    let open = || OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = open()
        .iter()
        .filter_map(Weak::upgrade)
        .find(|program| **program.shader() == shader);
    if let Some(program) = known {
        return Ok(program);
    }
    let program = Arc::new(Program::read(Shared::new(shader))?);
    let mut open = open();
    open.retain(|program| program.strong_count() > 0);
    open.push(Arc::downgrade(&program));
    Ok(program)
}

/// See that a scene gives every control of a shader a value of its kind, and
/// nothing else. All keys of a value are of the same kind.
pub(super) fn check(doc: &NcfDocument, shader: Element<'_, '_>, program: &Program) -> Result<()> {
    let file = program.shader().file.display();
    let controls = program.controls();
    for param in params(shader) {
        let at = || ncf::location(doc.path(), param);
        let name = name(param);
        let Some(control) = controls.iter().find(|control| control.name == name) else {
            bail!(
                "{}: {file} has no control {name:?}. {}",
                at(),
                names(controls)
            );
        };
        let value = param.unqualified_attribute("value").unwrap_or_default();
        let kind = |value| match ncf::shader::Value::parse(value) {
            Ok(value) => Ok(value.kind()),
            Err(error) => Err(anyhow!("{}: {error}", at())),
        };
        let (wanted, is) = (kind(written(control.kind).0)?, kind(value)?);
        if wanted != is {
            bail!(
                "{}: control {name:?} of {file} takes {wanted}, and this is {is}",
                at()
            );
        }
    }
    let is_given = |control: &Control| params(shader).any(|param| name(param) == control.name);
    if let Some(Control { name, kind }) = controls.iter().find(|control| !is_given(control)) {
        let at = ncf::location(doc.path(), shader);
        check_name(name).map_err(|error| anyhow!("{at}: {file}: {error}"))?;
        let (value, _) = written(*kind);
        bail!(
            "{at}: {file} needs a value for its control {name:?}, such as \
             <param name={name:?} value={value:?}/>"
        );
    }
    Ok(())
}

/// What a shader does at a moment. Nothing of it runs before this, and it only
/// gets past here if it may. `None` if it is left out.
pub(super) fn look(ctx: &Moment<'_>, shader: Element<'_, '_>) -> Result<Option<Look>> {
    let href = shader.unqualified_attribute("href").unwrap_or_default();
    let program = ctx.file.shaders.get(href);
    let program = program.with_context(|| ctx.error(shader, "missing prepared shader"))?;
    match ctx.shaders {
        Shaders::Run => {}
        Shaders::Refused => bail!(ShaderRefused(program.shader().file.clone())),
        Shaders::LeftOut => return Ok(None),
    }
    let value = |Control { name, kind }: &Control| -> Result<Value> {
        let param = params(shader).find(|param| self::name(*param) == name);
        let param = param.with_context(|| format!("control {name:?} has no value"))?;
        let (_, now) = written(*kind);
        now(ctx, param).with_context(|| format!("control {name:?}"))
    };
    let values: Vec<_> = program
        .controls()
        .iter()
        .map(value)
        .collect::<Result<_>>()?;
    let reach = program.reach(&values)?;
    Ok(Some(Look::new(program.shader().clone(), values, reach)))
}

/// Says what the `value` of a `<param>` is at a moment.
type Now = fn(&Moment<'_>, Element<'_, '_>) -> Result<Value>;

/// How a scene writes a value for a control of this kind: an example, and who
/// reads it.
fn written(kind: Kind) -> (&'static str, Now) {
    match kind {
        Kind::Number => ("0", |ctx, param| {
            ctx.required(param, "value").map(Value::Number)
        }),
        Kind::Color => ("#000000FF", |ctx, param| {
            ctx.color(param, "value").map(Value::Color)
        }),
    }
}

fn params<'a, 'input>(shader: Element<'a, 'input>) -> impl Iterator<Item = Element<'a, 'input>> {
    elements(shader).filter(|node| node.has_tag_name("param"))
}

fn name<'a>(param: Element<'a, '_>) -> &'a str {
    param.unqualified_attribute("name").unwrap_or_default()
}

/// What there is, for whoever wrote another name.
fn names(controls: &[Control]) -> String {
    if controls.is_empty() {
        return "It has none".to_owned();
    }
    let names: Vec<_> = controls.iter().map(|it| format!("{:?}", it.name)).collect();
    format!("It has {}", names.join(", "))
}

#[cfg(test)]
mod cases;

#[cfg(test)]
mod tests {
    use super::super::Scene;
    use super::*;
    use nothing_format::ncf::NcfDocument;
    use std::{
        fs,
        path::{MAIN_SEPARATOR, PathBuf},
        sync::Arc,
    };

    const TINT: &str = "fn effect(p: vec2f, color: vec4f, much: f32, ink: vec4f) -> vec4f {\n\
                        return mix(color, ink * color.a, much);\n}\n";

    /// A scene that links a shader, with what stands inside of the link.
    fn linking(params: &str) -> String {
        format!(
            "<scene width=\"8\" height=\"8\">\n<shape><rect width=\"8\" height=\"8\"/>\n\
             <fill><paint><solid color=\"#FF0000FF\"/></paint></fill>\n\
             <filter><shader href=\"./looks/tint.wgsl\">{params}</shader></filter></shape></scene>"
        )
    }

    const BOTH: &str = r##"<param name="ink" value="#00FF00FF"/><param name="much" value="0.5"/>"##;

    /// Open a scene beside a shader, and say which files that took.
    fn open(folder: &Path, params: &str, shader: Option<&[u8]>) -> (Result<Scene>, Vec<PathBuf>) {
        if let Some(shader) = shader {
            fs::create_dir_all(folder.join("looks")).unwrap();
            fs::write(folder.join("looks/tint.wgsl"), shader).unwrap();
        }
        let mut seen = Vec::new();
        let document = NcfDocument::parse(folder.join("main.nothing"), linking(params));
        let scene = Scene::prepare(
            Arc::new(document.unwrap()),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |path| seen.push(path.to_owned()),
        );
        (scene, seen)
    }

    /// What is wrong, without the folder, and with the same slashes everywhere.
    fn wrong(params: &str, shader: Option<&[u8]>) -> String {
        let folder = tempfile::tempdir().unwrap();
        let (scene, seen) = open(folder.path(), params, shader);
        // Whoever watches the files learns of it when the mistake is gone.
        assert_eq!(seen, [folder.path().join("looks/tint.wgsl")]);
        let error = format!("{:#}", scene.expect_err("there is a mistake"));
        let folder = format!("{}{MAIN_SEPARATOR}", folder.path().display());
        error.replace(&folder, "").replace(MAIN_SEPARATOR, "/")
    }

    #[test]
    fn a_mistake_names_the_link_and_the_file_or_the_control() {
        let link = "main.nothing:4:9 <shader>: ";
        let error = wrong(BOTH, None);
        let missing = format!("{link}read looks/tint.wgsl: ");
        assert!(error.starts_with(&missing), "{error}");
        let error = wrong(BOTH, Some(b"// \xff\n"));
        assert!(error.starts_with(&missing), "{error}");
        for (shader, words) in [
            (
                TINT.replace("color.a", "colour.a"),
                "looks/tint.wgsl:2:25: no definition in scope for identifier: `colour`",
            ),
            (
                TINT.replace("much: f32", "much: i32")
                    .replace("much)", "0.5)"),
                "looks/tint.wgsl:1:35: `much` is `i32`, but a control is `f32` or `vec4f`",
            ),
            (
                " ".repeat(LONGEST + 9),
                "looks/tint.wgsl:1:1: a shader has 1 MB at most",
            ),
            (
                TINT.replace("p: vec2f", "at: vec2f")
                    .replace("much", "p")
                    .replace("mix(color, ink * color.a, p)", "color * p + ink"),
                "looks/tint.wgsl has no control \"much\". It has \"p\", \"ink\"",
            ),
        ] {
            let error = wrong(BOTH, Some(shader.as_bytes()));
            assert!(error.ends_with(words), "{words}: {error}");
        }
    }

    #[test]
    fn a_scene_gives_every_control_a_value_of_its_kind_and_nothing_else() {
        let first = "main.nothing:4:42 <param>: ";
        let second = "main.nothing:4:79 <param>: ";
        for (params, at, words) in [
            (
                BOTH.replace("much", "muhc"),
                second,
                "looks/tint.wgsl has no control \"muhc\". It has \"much\", \"ink\"",
            ),
            (
                BOTH.replace("#00FF00FF", "1"),
                first,
                "control \"ink\" of looks/tint.wgsl takes a color, and this is a number",
            ),
            (
                BOTH.replace("0.5", "#00FF0080"),
                second,
                "control \"much\" of looks/tint.wgsl takes a number, and this is a color",
            ),
            (
                BOTH.replace(r#"<param name="much" value="0.5"/>"#, ""),
                "main.nothing:4:9 <shader>: ",
                "looks/tint.wgsl needs a value for its control \"much\", such as \
                 <param name=\"much\" value=\"0\"/>",
            ),
            (
                BOTH.replace(r##"<param name="ink" value="#00FF00FF"/>"##, ""),
                "main.nothing:4:9 <shader>: ",
                "looks/tint.wgsl needs a value for its control \"ink\", such as \
                 <param name=\"ink\" value=\"#000000FF\"/>",
            ),
        ] {
            let error = wrong(&params, Some(TINT.as_bytes()));
            assert_eq!(error, format!("{at}{words}"));
        }
        let plain = "fn effect(at: vec2f, here: vec4f) -> vec4f { return here; }";
        let folder = tempfile::tempdir().unwrap();
        let (scene, _) = open(folder.path(), "", Some(plain.as_bytes()));
        assert!(scene.is_ok());
        let error = wrong(BOTH, Some(plain.as_bytes()));
        assert_eq!(
            error,
            format!("{first}looks/tint.wgsl has no control \"ink\". It has none")
        );
        // The point stands under this name in every shader.
        let taken = "fn effect(at: vec2f, here: vec4f, p: f32) -> vec4f { return here * p; }";
        let error = wrong("", Some(taken.as_bytes()));
        assert!(
            error.starts_with("main.nothing:4:9 <shader>: looks/tint.wgsl: \"p\" cannot name"),
            "{error}"
        );
    }

    #[test]
    fn scenes_share_a_file_that_is_the_same() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("tint.wgsl");
        fs::write(&file, TINT)?;
        let first = super::open(&file)?;
        assert!(Arc::ptr_eq(&first, &super::open(&file)?));
        fs::write(&file, TINT.replace("much)", "much * 0.5)"))?;
        assert!(first != super::open(&file)?);
        Ok(())
    }

    #[test]
    fn a_scene_changes_with_its_shader_and_with_its_controls() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let scene = |params: &str, shader: &str| {
            let (scene, _) = open(folder.path(), params, Some(shader.as_bytes()));
            scene
        };
        let first = scene(BOTH, TINT)?;
        assert!(first == scene(BOTH, TINT)?);
        assert!(first != scene(BOTH, &TINT.replace("ink * color.a", "ink"))?);
        assert!(first != scene(&BOTH.replace("0.5", "0.6"), TINT)?);
        assert!(first != scene(&BOTH.replace("#00FF00FF", "#00FF00FE"), TINT)?);
        Ok(())
    }
}
