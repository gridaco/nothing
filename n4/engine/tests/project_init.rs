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
