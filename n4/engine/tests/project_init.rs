use std::{fs, path::Path, process::Command};

const FILES: &[(&str, &[u8])] = &[
    (
        "composition.timeline",
        include_bytes!("../../templates/blank/composition.timeline"),
    ),
    (
        "main.nothing",
        include_bytes!("../../templates/blank/main.nothing"),
    ),
    (
        "thumbnail.nothing",
        include_bytes!("../../templates/blank/thumbnail.nothing"),
    ),
    (
        "AGENTS.md",
        include_bytes!("../../templates/blank/AGENTS.md"),
    ),
    ("llms.txt", include_bytes!("../../templates/blank/llms.txt")),
    (
        "alpha.txt",
        include_bytes!("../../templates/blank/alpha.txt"),
    ),
    (
        ".agents/skills/n4-film/SKILL.md",
        include_bytes!("../../skills/n4-film/SKILL.md"),
    ),
];

fn assert_starter(project: &Path) {
    for &(name, source) in FILES {
        assert_eq!(fs::read(project.join(name)).unwrap(), source, "{name}");
    }
    assert!(!project.join("CLAUDE.md").exists());
    assert!(!project.join(".claude").exists());
    assert!(!project.join(".git").exists());
}

fn rename_timeline(entry: &Path, title: &str) -> std::io::Result<std::process::Output> {
    Command::new(env!("CARGO_BIN_EXE_n4"))
        .args(["timeline", "rename"])
        .arg(entry)
        .arg(title)
        .output()
}

#[test]
fn cli_renames_a_timeline_in_place_independently_of_its_uses() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let film = temp.path().join("untitled");
    let child = film.join("chapter");
    n4_engine::init_project(&child)?;
    let root_index = film.join("composition.timeline");
    let child_index = child.join("composition.timeline");
    let original_child = fs::read(&child_index)?;
    let index = concat!(
        "#timeline 0.9\r\n",
        "# opening edit\r\n",
        "composition fps 24/1 size 1920x1080  # canvas\r\n",
        "[0,48) V1 chapter # nested edit\r\n",
    );
    fs::write(&root_index, index)?;
    let scene = child.join("main.nothing");
    let original_scene = fs::read(&scene)?;
    let name = |entry: &Path| -> anyhow::Result<_> {
        Ok(n4_engine::AuthoringDocument::load(entry, None)?
            .inspection()?
            .name)
    };
    assert_eq!(name(&film)?, "untitled");
    let relative = Command::new(env!("CARGO_BIN_EXE_n4"))
        .args(["inspect", "."])
        .current_dir(&film)
        .output()?;
    assert!(relative.status.success(), "{relative:?}");
    let relative: serde_json::Value = serde_json::from_slice(&relative.stdout)?;
    assert_eq!(relative["name"], "untitled");

    for (entry, title) in [
        (root_index.as_path(), "Act I"),
        (film.as_path(), r#"Act II "서울" #2"#),
    ] {
        let result = rename_timeline(entry, title)?;
        assert!(result.status.success(), "{entry:?}: {result:?}");
    }
    assert_eq!(fs::read(&child_index)?, original_child);
    let result = rename_timeline(&child_index, "Alternate film")?;
    assert!(result.status.success(), "{result:?}");

    for (entry, title) in [
        (film.as_path(), "line\nbreak"),
        (scene.as_path(), "A study"),
    ] {
        let result = rename_timeline(entry, title)?;
        assert!(!result.status.success(), "{entry:?}: {result:?}");
    }

    let inspection = n4_engine::AuthoringDocument::load(&root_index, None)?.inspection()?;
    assert_eq!(inspection.name, r#"Act II "서울" #2"#);
    assert_eq!(inspection.placements[0].name, "chapter");
    assert_eq!(
        inspection.placements[0].definition.as_deref(),
        Some("chapter")
    );
    assert_eq!(name(&child)?, "Alternate film");
    assert_eq!(name(&scene)?, "main.nothing");
    assert_eq!(fs::read(&scene)?, original_scene);
    assert_eq!(
        fs::read_to_string(&root_index)?,
        index.replace(
            "1920x1080  # canvas",
            r#"1920x1080 name "Act II \"서울\" #2"  # canvas"#,
        ),
    );
    assert_eq!(
        fs::read_to_string(&child_index)?,
        std::str::from_utf8(&original_child)?
            .replace("size 1920x1080", r#"size 1920x1080 name "Alternate film""#),
    );
    assert!(!film.join("project.name").exists());
    assert!(!child.join("project.name").exists());
    assert!(!child.join("main.nothing.name").exists());
    Ok(())
}

#[test]
fn cli_renames_any_timeline_without_loading_its_references() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let alternate = temp.path().join("alternate.timeline");
    let unsigned = "composition fps 24/1 size 1920x1080\n[0,48) V1 missing.nothing\n";
    fs::write(&alternate, unsigned)?;
    let result = rename_timeline(&alternate, "Alternate cut")?;
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::read_to_string(&alternate)?,
        unsigned.replace("size 1920x1080", r#"size 1920x1080 name "Alternate cut""#),
    );
    Ok(())
}

#[test]
fn cli_creates_and_validates_an_offline_starter() {
    let workspace = tempfile::tempdir().unwrap();
    let project = workspace.path().join("new film");
    let n4 = env!("CARGO_BIN_EXE_n4");
    let output = Command::new(n4)
        .arg("init")
        .arg("new film")
        .current_dir(workspace.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_starter(&project);
    assert!(
        fs::read(project.join("composition.timeline"))
            .unwrap()
            .starts_with(b"#timeline 0.9\n")
    );

    for path in [project.clone(), project.join("thumbnail.nothing")] {
        let output = Command::new(n4)
            .arg("validate")
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}: {output:?}", path.display());
    }

    let repeat = Command::new(n4).arg("init").arg(&project).output().unwrap();
    assert!(!repeat.status.success(), "{repeat:?}");
    assert!(
        String::from_utf8_lossy(&repeat.stderr).contains("composition.timeline already exists")
    );
    assert_starter(&project);
}

#[test]
fn a_conflict_preserves_existing_files_and_leaves_no_partial_project() {
    for name in ["AGENTS.md", "thumbnail.nothing"] {
        let project = tempfile::tempdir().unwrap();
        let existing = project.path().join(name);
        fs::write(&existing, "Existing project file").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_n4"))
            .arg("init")
            .arg(project.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(name));
        assert_eq!(
            fs::read_to_string(existing).unwrap(),
            "Existing project file"
        );
        assert_eq!(fs::read_dir(project.path()).unwrap().count(), 1);
    }
}

#[test]
fn cli_admits_only_the_current_authoring_formats() {
    let project = tempfile::tempdir().unwrap();
    let n4 = env!("CARGO_BIN_EXE_n4");
    for (name, bytes) in [
        ("edit.json", "{}"),
        ("scene.xml", "<scene/>"),
        ("composition.n4", ""),
    ] {
        let path = project.path().join(name);
        fs::write(&path, bytes).unwrap();
        let output = Command::new(n4).arg("validate").arg(path).output().unwrap();
        assert!(!output.status.success(), "accepted {name}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("open a composition.timeline or .nothing scene"),
            "{name}: {output:?}"
        );
    }
}

#[cfg(feature = "host-audio")]
#[test]
fn host_init_uses_the_same_starter_without_a_frame_pipe() {
    let project = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_n4-host"))
        .arg("--init")
        .arg(project.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_starter(project.path());
}
