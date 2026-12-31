use super::*;

#[cfg(windows)]
#[test]
fn package_apply_refuses_watch_and_serve_before_staging() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let project = root.join("Test démo");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("default.project.json"),
        r#"{"tree":{"$className":"DataModel"}}"#,
    )
    .unwrap();
    let manifest = project.join("wally.toml");
    fs::write(&manifest, "# unchanged\n[dependencies]\n").unwrap();
    let check = |reason: &str| {
        let ipc = tempfile::tempdir_in(&root).unwrap();
        let selection = Selection::install(
            project.clone(),
            "evaera/promise",
            "4.0.0",
            "Promise",
            rproj_core::Realm::Shared,
        )
        .unwrap();
        let request = Request {
            protocol: PROTOCOL,
            id: ipc.path().file_name().unwrap().to_str().unwrap().into(),
            action: Action::Apply(Plan {
                selection,
                inputs: "captured".into(),
                outputs: "reviewed".into(),
                changes: vec!["Install Promise".into()],
                blockers: vec![],
            }),
        };
        write_atomic(&ipc.path().join("request.json"), &request).unwrap();
        let error = job(ipc.path()).unwrap_err();
        assert!(error.to_string().contains(reason), "{error:#}");
        let report: Report = read_json(&ipc.path().join("report.json")).unwrap();
        report.verify(&request, false).unwrap();
        assert!(matches!(
            report.state,
            State::Failed {
                possible_writes: false,
                ..
            }
        ));
        assert_eq!(
            fs::read_to_string(&manifest).unwrap(),
            "# unchanged\n[dependencies]\n"
        );
        assert_eq!(fs::read_dir(&project).unwrap().count(), 2);
    };
    crate::background_watch::with_unresponsive_fixture(&project, || check("Stop background Watch"));
    crate::background_watch::with_test_root(&root.join("watch"), || {
        crate::commands::serve::with_active_serve(&project, || check("Stop Serve"));
    });
}

#[test]
fn update_preserves_comments_crlf_unrelated_aliases_and_forks() {
    let source = "# tools\r\n[tools]\r\nfmt = 'fork/editor@1.2.0' # unrelated\r\neditor = \"owner/editor@1.2.0\" # used in CI\r\n";
    assert_eq!(
        edit(
            source,
            "tools",
            "editor",
            "owner/editor@1.2.0",
            "owner/editor@2.0.0"
        )
        .unwrap(),
        source.replace("owner/editor@1.2.0", "owner/editor@2.0.0")
    );
    assert!(
        edit(
            source,
            "tools",
            "editor",
            "other/editor@1.2.0",
            "owner/editor@2.0.0"
        )
        .is_err()
    );
    assert_eq!(
        edit(
            source,
            "tools",
            "fmt",
            "fork/editor@1.2.0",
            "fork/editor@1.2.0"
        )
        .unwrap(),
        source
    );
}

#[test]
fn atomic_commit_preserves_changed_or_new_user_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("custom ç.toml");
    let missing = file_state(&path, false).unwrap();
    fs::write(&path, "user file").unwrap();
    assert!(replace(&path, b"new", &missing).is_err());
    let before = file_state(&path, false).unwrap();
    fs::write(&path, "edited").unwrap();
    assert!(replace(&path, b"new", &before).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"edited");
}

#[test]
fn linked_or_external_mounts_refuse_preparation() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("default.project.json"),
        r#"{"tree":{"Workspace":{"$path":"../outside"}}}"#,
    )
    .unwrap();
    assert!(packages::source_tree(dir.path(), false).is_err());
}

#[test]
#[cfg(windows)]
fn originals_exclude_open_writers_even_after_rename() {
    use std::os::windows::fs::OpenOptionsExt;
    let project = tempfile::tempdir().unwrap();
    let path = project.path().join("rproj.toml");
    let backup = project.path().join("previous-files/rproj.toml");
    fs::write(&path, "original").unwrap();
    let state = file_state(&path, false).unwrap();
    let write = |target: &Path| {
        fs::OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(target)
    };
    let editor = write(&path).unwrap();
    assert!(guard_original(&path, &state).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "original");
    drop(editor);
    let guard = guard_original(&path, &state).unwrap();
    replace_preserving(&path, b"reviewed", &state, &backup).unwrap();
    assert!(write(&backup).is_err());
    assert_eq!(file_state(&backup, false).unwrap(), state);
    drop(guard);
    assert!(write(&backup).is_ok());
}

#[test]
fn replacement_keeps_the_first_original_if_a_later_write_is_blocked() {
    let project = tempfile::tempdir().unwrap();
    let path = project.path().join("rproj.toml");
    let backup = project.path().join("previous-files/rproj.toml");
    fs::write(&path, "original").unwrap();
    let original = file_state(&path, false).unwrap();
    replace_preserving(&path, b"reviewed", &original, &backup).unwrap();
    assert!(replace_preserving(&path, b"stale", &original, &backup).is_err());
    assert_eq!(fs::read_to_string(backup).unwrap(), "original");
    assert_eq!(fs::read_to_string(path).unwrap(), "reviewed");
}

#[test]
fn active_jest_sources_participate_in_overlap_checks() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("default.project.json"), r#"{"tree":{}}"#).unwrap();
    fs::write(
        dir.path().join("jest.project.json"),
        r#"{"tree":{"custom":{"$path":"wally.toml"}}}"#,
    )
    .unwrap();
    assert!(packages::source_tree(dir.path(), false).is_ok());
    assert!(packages::source_tree(dir.path(), true).is_err());
}

#[cfg(windows)]
#[test]
fn package_directory_move_never_replaces_a_new_destination() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("staged");
    let to = dir.path().join("Packages");
    fs::create_dir(&from).unwrap();
    fs::create_dir(&to).unwrap();
    fs::write(to.join("local.luau"), "local edit").unwrap();
    assert!(move_exclusive(&from, &to).is_err());
    assert!(from.is_dir());
    assert_eq!(fs::read(to.join("local.luau")).unwrap(), b"local edit");
}
