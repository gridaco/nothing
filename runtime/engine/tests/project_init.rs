use std::{fs, path::Path, process::Command};

const FILES: &[(&str, &[u8])] = &[
    (
        "composition.timeline",
        include_bytes!("../../templates/blank/composition.timeline"),
    ),
    (
        "scenes/center.nothing",
        include_bytes!("../../templates/blank/scenes/center.nothing"),
    ),
    (
        "scenes/studies.nothing",
        include_bytes!("../../templates/blank/scenes/studies.nothing"),
    ),
    (
        "scenes/macro.nothing",
        include_bytes!("../../templates/blank/scenes/macro.nothing"),
    ),
    (
        "scenes/main.nothing",
        include_bytes!("../../templates/blank/scenes/main.nothing"),
    ),
    (
        "scenes/period.nothing",
        include_bytes!("../../templates/blank/scenes/period.nothing"),
    ),
    (
        "assets/cue.wav",
        include_bytes!("../../templates/blank/assets/cue.wav"),
    ),
    (
        "thumbnail.nothing",
        include_bytes!("../../templates/blank/thumbnail.nothing"),
    ),
    (
        "README.md",
        include_bytes!("../../templates/blank/README.md"),
    ),
    (".ignore", include_bytes!("../../templates/blank/.ignore")),
    (
        ".gitignore",
        include_bytes!("../../templates/blank/.gitignore"),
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
        ".agents/skills/nothing-film/SKILL.md",
        include_bytes!("../../skills/nothing-film/SKILL.md"),
    ),
];

fn assert_starter(project: &Path) {
    let permissions = |file: &Path| fs::metadata(file).unwrap().permissions();
    let elsewhere = tempfile::tempdir().unwrap();
    let new = elsewhere.path().join("new");
    fs::write(&new, "").unwrap();
    for &(name, source) in FILES {
        let file = project.join(name);
        assert_eq!(fs::read(&file).unwrap(), source, "{name}");
        // Others can read the film like any new file.
        assert_eq!(permissions(&file), permissions(&new), "{name}");
    }
    let exports = fs::read_dir(project.join("exports")).expect("missing exports directory");
    assert_eq!(exports.count(), 0, "exports should start empty");
    assert_eq!(
        fs::read_dir(project.join(".agents/skills"))
            .unwrap()
            .count(),
        1
    );
    assert!(!project.join("CLAUDE.md").exists());
    assert!(!project.join(".claude").exists());
    assert!(!project.join(".git").exists());
}

fn rename_timeline(entry: &Path, title: &str) -> std::io::Result<std::process::Output> {
    Command::new(env!("CARGO_BIN_EXE_nothing"))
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
    nothing_engine::init_project(&child)?;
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
    let scene = child.join("scenes/main.nothing");
    let original_scene = fs::read(&scene)?;
    let name = |entry: &Path| -> anyhow::Result<_> {
        Ok(nothing_engine::AuthoringDocument::load(entry, None)?
            .inspection()?
            .name)
    };
    assert_eq!(name(&film)?, "untitled");
    let relative = Command::new(env!("CARGO_BIN_EXE_nothing"))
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

    let inspection = nothing_engine::AuthoringDocument::load(&root_index, None)?.inspection()?;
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
    let cli = env!("CARGO_BIN_EXE_nothing");
    let output = Command::new(cli)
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

    let moved = workspace.path().join("moved film");
    fs::rename(&project, &moved).unwrap();
    for path in [moved.clone(), moved.join("thumbnail.nothing")] {
        let output = Command::new(cli).arg("check").arg(&path).output().unwrap();
        assert!(output.status.success(), "{}: {output:?}", path.display());
    }

    let inspection = nothing_engine::AuthoringDocument::load(&moved, None)
        .unwrap()
        .inspection()
        .unwrap();
    assert_eq!(inspection.duration, 108);
    let rows: Vec<_> = inspection
        .placements
        .iter()
        .map(|placement| {
            (
                placement.definition.as_deref(),
                placement.track.as_str(),
                placement.local,
                placement.enabled,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (Some("scenes/studies.nothing"), "V1", [0, 48], true),
            (Some("scenes/macro.nothing"), "V1", [48, 72], true),
            (Some("scenes/main.nothing"), "V1", [72, 108], true),
            (Some("scenes/period.nothing"), "V2", [72, 108], true),
            (Some("assets/cue.wav"), "A1", [88, 92], false),
        ]
    );

    let repeat = Command::new(cli).arg("init").arg(&moved).output().unwrap();
    assert!(!repeat.status.success(), "{repeat:?}");
    assert!(
        String::from_utf8_lossy(&repeat.stderr).contains("composition.timeline already exists")
    );
    assert_starter(&moved);
}

#[test]
fn cli_init_preserves_existing_ignore_files() -> anyhow::Result<()> {
    let existing_rules = b"# Local files\r\n/private-exports/";
    for (existing, bundled) in [(".ignore", ".gitignore"), (".gitignore", ".ignore")] {
        let project = tempfile::tempdir()?;
        let ignore_file = project.path().join(existing);
        fs::write(&ignore_file, existing_rules)?;

        let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
            .arg("init")
            .arg(project.path())
            .output()?;
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read(&ignore_file)?, existing_rules);
        assert!(project.path().join(bundled).is_file());
        assert!(project.path().join("composition.timeline").is_file());
    }
    Ok(())
}

#[test]
fn existing_project_retains_its_bundled_skill() -> anyhow::Result<()> {
    let project = tempfile::tempdir()?;
    nothing_engine::init_project(project.path())?;
    let canonical = project.path().join(".agents/skills/nothing-film");
    let legacy = canonical.with_file_name("original-film");
    fs::rename(&canonical, &legacy)?;
    let instructions =
        b"Read [.agents/skills/original-film/SKILL.md](.agents/skills/original-film/SKILL.md).\n";
    let agents = project.path().join("AGENTS.md");
    fs::write(&agents, instructions)?;
    let skill = legacy.join("SKILL.md");
    let legacy_bytes = fs::read(&skill)?;

    let cli = env!("CARGO_BIN_EXE_nothing");
    let check = Command::new(cli)
        .arg("check")
        .arg(project.path())
        .output()?;
    assert!(check.status.success(), "{check:?}");
    let init = Command::new(cli).arg("init").arg(project.path()).output()?;
    assert!(!init.status.success(), "{init:?}");
    assert_eq!(fs::read(&agents)?, instructions);
    assert_eq!(fs::read(&skill)?, legacy_bytes);
    assert!(!canonical.exists());
    Ok(())
}

#[test]
fn init_rejects_directories_in_place_of_ignore_files() -> anyhow::Result<()> {
    for name in [".ignore", ".gitignore"] {
        let project = tempfile::tempdir()?;
        let existing = project.path().join(name);
        fs::create_dir(&existing)?;
        let error = nothing_engine::init_project(project.path()).unwrap_err();
        assert!(error.to_string().contains(name), "{error:?}");
        assert!(existing.is_dir());
        assert_eq!(fs::read_dir(project.path())?.count(), 1);
    }
    Ok(())
}

#[test]
fn a_conflict_preserves_existing_files_and_leaves_no_partial_project() {
    for name in [
        "AGENTS.md",
        "thumbnail.nothing",
        "assets/cue.wav",
        "exports",
    ] {
        let project = tempfile::tempdir().unwrap();
        let existing = project.path().join(name);
        let parent = existing.parent().unwrap();
        fs::create_dir_all(parent).unwrap();
        fs::write(&existing, "Existing project file").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
            .arg("init")
            .arg(project.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(name));
        assert_eq!(
            fs::read_to_string(&existing).unwrap(),
            "Existing project file"
        );
        assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
        assert_eq!(fs::read_dir(project.path()).unwrap().count(), 1);
    }
}

#[test]
fn cli_admits_only_the_current_authoring_formats() {
    let project = tempfile::tempdir().unwrap();
    let cli = env!("CARGO_BIN_EXE_nothing");
    for (name, bytes) in [
        ("edit.json", "{}"),
        ("scene.xml", "<scene/>"),
        ("composition.other", ""),
    ] {
        let path = project.path().join(name);
        fs::write(&path, bytes).unwrap();
        let output = Command::new(cli).arg("check").arg(path).output().unwrap();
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
    for (binary, init) in [
        (env!("CARGO_BIN_EXE_nothing-host"), "--init"),
        (env!("CARGO_BIN_EXE_nothing"), "init"),
    ] {
        let project = tempfile::tempdir().unwrap();
        let output = Command::new(binary)
            .arg(init)
            .arg(project.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{binary}: {output:?}");
        assert_starter(project.path());
    }
}
