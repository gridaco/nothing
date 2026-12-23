//! Which fonts a scene asks for, found before anything is painted.
use super::{
    Element, Scene, attach,
    file::SceneFile,
    fonts,
    moment::{LayerState, Moment},
    prepare::{enter_reference, is_ncf, reference_path},
    text, view_rect,
};
use crate::{font_report::FontReportBuilder, project::normalize};
use anyhow::{Context, Result, ensure};
use nothing_format::{
    fonts::FontBindings,
    ncf::{self, NcfDocument, Sample, UnqualifiedAttributes},
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Inspect authored requests against one project font environment before opening its media.
pub(crate) struct AuthoredFonts {
    fonts: fonts::FontEnvironment,
}

impl AuthoredFonts {
    pub(crate) fn new(bindings: Arc<FontBindings>) -> Result<Self> {
        Ok(Self {
            fonts: fonts::FontEnvironment::new(bindings)?,
        })
    }

    pub(crate) fn collect(
        &self,
        document: Arc<NcfDocument>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        report: &mut FontReportBuilder,
    ) -> Result<()> {
        self.collect_file(&document, load, report, &mut BTreeSet::new())
    }

    fn collect_file(
        &self,
        document: &NcfDocument,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        report: &mut FontReportBuilder,
        stack: &mut BTreeSet<PathBuf>,
    ) -> Result<()> {
        let key = normalize(document.path());
        if !report.visit_file(&key) {
            return Ok(());
        }
        enter_reference(stack, &key, document.path())?;
        ncf::rig::validate(document)?;
        let xml = document.xml();
        let root = xml.root_element();
        let rate = ncf::scene_rate(root)?;
        text::collect_missing_fonts(
            document,
            root,
            Sample {
                time: None,
                rate: rate.as_ref(),
            },
            &self.fonts,
            report,
        )?;
        for node in root
            .descendants()
            .filter(|node| node.has_tag_name("sequence"))
        {
            let Some(href) = node.unqualified_attribute("href") else {
                continue;
            };
            let path = reference_path(document, node, href)?;
            if is_ncf(&path) {
                ensure!(
                    !stack.contains(&path),
                    "{}: recursive NCF scene reference to {}",
                    ncf::location(document.path(), node),
                    path.display()
                );
                if report.has_visited(&path) {
                    continue;
                }
                let child = load(&path).with_context(|| ncf::location(document.path(), node))?;
                self.collect_file(&child, load, report, stack)
                    .with_context(|| ncf::location(document.path(), node))?;
            }
        }
        stack.remove(&key);
        Ok(())
    }
}

impl Scene {
    pub(crate) fn freeze_fonts(self: &Arc<Self>) -> Result<Arc<Self>> {
        if !self.fonts.has_installed_fonts() {
            return Ok(Arc::clone(self));
        }
        let mut pending = vec![self.file.as_ref()];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !visited.insert(file.doc.path()) {
                continue;
            }
            let xml = file.xml();
            for node in xml.descendants().filter(|node| node.has_tag_name("text")) {
                text::prepare_font_inputs(file.doc.path(), node, &self.fonts)?;
            }
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(Arc::new(Self {
            fonts: Arc::new(self.fonts.frozen().expect("installed font environment")),
            ..Self::clone(self)
        }))
    }

    /// Check the authored font cascade without constructing a picture or using a GPU.
    pub(crate) fn validate_fonts(&self) -> Result<()> {
        let mut pending = vec![self.file.as_ref()];
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !visited.insert(file.doc.path()) {
                continue;
            }
            self.visit_base_text(file, text::validate_base_fonts)?;
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(())
    }

    /// Inventory authored font requests without sampling frames or constructing a picture.
    pub(crate) fn collect_missing_fonts(&self, report: &mut FontReportBuilder) -> Result<()> {
        let mut pending = vec![self.file.as_ref()];
        while let Some(file) = pending.pop() {
            if !report.visit_file(file.doc.path()) {
                continue;
            }
            let xml = file.xml();
            text::collect_missing_fonts(
                &file.doc,
                xml.root_element(),
                Sample {
                    time: None,
                    rate: file.rate.as_ref(),
                },
                &self.fonts,
                report,
            )?;
            pending.extend(file.references.values().map(AsRef::as_ref));
        }
        Ok(())
    }

    pub(super) fn visit_base_text(
        &self,
        file: &SceneFile,
        mut visit: impl FnMut(&Moment<'_>, Element<'_, '_>) -> Result<()>,
    ) -> Result<()> {
        let xml = file.xml();
        let viewport = file.viewport.unwrap_or([1., 1.]);
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = Moment {
            skia: &crate::render::skia::Kept::default(),
            to_pixels: &skia_safe::M44::new_identity(),
            brushes: None,
            layers: LayerState::default(),
            file,
            fonts: &self.fonts,
            sample: Sample {
                time: None,
                rate: file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: None,
        };
        for node in xml.descendants().filter(|node| node.has_tag_name("text")) {
            visit(&ctx, node)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::Scene;

    #[test]
    fn font_inventory_reports_base_overrides_and_animated_family_keys() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let document = NcfDocument::parse(
            root.join("test.nothing"),
            r#"<scene width="20" height="20" frame-rate="24">
<shape>
<text font-family="Missing Typeface" font-size="12">A<span>B</span>
<span font-weight="700">C</span><span font-family="NCF Arithmetic" font-weight="700">D</span>
<animate attributeName="font-family">
<key frame="0" value="NCF Arithmetic" ease="hold"/>
<key frame="1" value="Animated Typeface"/>
</animate>
</text>
</shape>
</scene>"#
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(root, &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let mut builder = FontReportBuilder::new(root);
        scene.collect_missing_fonts(&mut builder)?;
        let report = builder.finish();
        assert_eq!(report.missing_families.len(), 2);
        let animated = &report.missing_families[0];
        assert_eq!(animated.family, "Animated Typeface");
        assert_eq!(
            animated.uses,
            [crate::font_report::FontUse {
                file: "test.nothing".into(),
                line: 7,
                column: 1,
                element: "key".into(),
                weight: None,
                substitute: None,
            }]
        );
        let base = &report.missing_families[1];
        assert_eq!(base.family, "Missing Typeface");
        assert_eq!(base.uses.len(), 2);
        for (site, line, element, weight) in [
            (&base.uses[0], 3, "text", 400),
            (&base.uses[1], 4, "span", 700),
        ] {
            assert_eq!(site.file, Path::new("test.nothing"));
            assert_eq!((site.line, site.column), (line, 1));
            assert_eq!(site.element, element);
            assert_eq!(site.weight, Some(weight));
            assert_eq!(site.substitute.as_deref(), Some("NCF Arithmetic"));
        }
        Ok(())
    }

    #[test]
    fn source_font_inventory_reads_scenes_and_skips_media() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"Bound","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let fonts = AuthoredFonts::new(Arc::new(FontBindings::load(root, &mut |_| {})?))?;
        let scene = Arc::new(NcfDocument::parse(
            root.join("master.nothing"),
            r#"<scene width="20" height="20" frame-rate="24">
<sequence href="./child.nothing" begin="0f" dur="1f" source-start="0s"/>
<sequence href="sub/../child.nothing" begin="0f" dur="1f" source-start="0s"/>
<sequence href="missing.mp4" begin="0f" dur="1f" source-start="0s"/>
<shape><rect width="20" height="20"/><fill><paint><image href="missing.png"/></paint></fill></shape>
</scene>"#
                .into(),
        )?);
        let child = root.join("child.nothing");
        std::fs::write(
            &child,
            r#"<scene><shape><text font-family="Missing" font-size="12">A</text></shape></scene>"#,
        )?;
        let mut builder = FontReportBuilder::new(root);
        let reads = std::cell::Cell::new(0);
        let mut load = |path: &Path| {
            assert_eq!(path, child);
            reads.set(reads.get() + 1);
            NcfDocument::open(path).map(Arc::new)
        };
        fonts.collect(Arc::clone(&scene), &mut load, &mut builder)?;
        assert_eq!(reads.get(), 1);
        let report = builder.finish();
        assert_eq!(report.missing_families[0].family, "Missing");
        assert_eq!(report.missing_families[0].uses.len(), 1);
        assert_eq!(
            report.missing_families[0].uses[0].file,
            Path::new("child.nothing")
        );

        std::fs::remove_file(&child)?;
        let error = fonts
            .collect(
                Arc::clone(&scene),
                &mut load,
                &mut FontReportBuilder::new(root),
            )
            .unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("master.nothing:2:1 <sequence>"), "{error}");
        assert!(error.contains("child.nothing"), "{error}");

        std::fs::write(
            &child,
            r#"<scene frame-rate="24">
<sequence href="./master.nothing" begin="0f" dur="1f" source-start="0s"/>
</scene>"#,
        )?;
        let error = fonts
            .collect(scene, &mut load, &mut FontReportBuilder::new(root))
            .unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("recursive NCF scene reference"), "{error}");
        assert!(error.contains("child.nothing:2:1 <sequence>"), "{error}");
        Ok(())
    }
}
