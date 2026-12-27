use super::*;
use std::fs;

const PROJECT: &[u8] =
    br#"{"name":"MyGame","tree":{"$className":"DataModel","Shared":{"$path":"src"}}}"#;

struct Fixture {
    _root: tempfile::TempDir,
    request: Request,
    records: PathBuf,
    place: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("Game");
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(project.join(PROJECT_FILE), PROJECT).unwrap();
        fs::write(project.join("src/init.luau"), b"return {}").unwrap();
        Self {
            records: root.path().join("records"),
            place: project.join("build/MyGame.rbxl"),
            request: Request {
                project,
                output: None,
                format: None,
                consent: Consent::RecognizedOnly,
            },
            _root: root,
        }
    }

    fn build(&self, run: impl FnOnce(&Path) -> Result<()>) -> Result<SavedPlace> {
        execute(
            &self.request,
            Some(&self.records),
            &Control::default(),
            None,
            run,
        )
    }

    fn save(&self) -> SavedPlace {
        self.build(|stage| {
            fs::write(stage, b"good")?;
            Ok(())
        })
        .unwrap()
    }

    fn assert_intact(&self, expected: &[u8]) {
        assert_eq!(fs::read(&self.place).unwrap(), expected);
        let root = &self.request.project;
        assert_eq!(fs::read(root.join(PROJECT_FILE)).unwrap(), PROJECT);
        assert_eq!(fs::read(root.join("src/init.luau")).unwrap(), b"return {}");
        assert_eq!(
            fs::read_dir(self.place.parent().unwrap()).unwrap().count(),
            1
        );
    }
}

#[test]
fn a_new_destination_cannot_clobber_a_file_created_during_build() {
    let f = Fixture::new();
    let err = f
        .build(|stage| {
            // Windows can return a short alias for the temporary directory.
            assert_eq!(
                stage.parent().unwrap().canonicalize()?,
                f.place.parent().unwrap().canonicalize()?
            );
            assert_eq!(stage.extension(), f.place.extension());
            assert_ne!(stage.file_name(), f.place.file_name());
            assert!(!f.place.exists());
            fs::write(stage, b"new")?;
            fs::write(&f.place, b"someone else's work")?;
            Ok(())
        })
        .unwrap_err();
    assert!(err.to_string().contains("changed"), "{err:#}");
    f.assert_intact(b"someone else's work");
}

#[test]
fn intervening_edits_survive_recognition_and_overwrite() {
    let mut f = Fixture::new();
    assert!(f.save().warning.is_none());
    for consent in [Consent::RecognizedOnly, Consent::Overwrite] {
        f.request.consent = consent;
        let err = f
            .build(|stage| {
                fs::write(stage, b"replacement")?;
                fs::write(&f.place, b"edit")?;
                Ok(())
            })
            .unwrap_err();
        assert!(err.to_string().contains("changed"), "{err:#}");
        f.assert_intact(b"edit");
        f.request.consent = Consent::Overwrite;
        f.save();
    }
}

#[test]
fn removal_replacement_and_another_build_do_not_inherit_consent() {
    let mut f = Fixture::new();
    f.save();
    f.request.consent = Consent::Overwrite;
    let err = f
        .build(|stage| {
            let other = f.build(|_| panic!("competing build started")).unwrap_err();
            assert!(other.to_string().contains("reserve"));
            assert!(fs::rename(stage.parent().unwrap(), f.request.project.join("moved")).is_err());
            fs::remove_file(&f.place)?;
            fs::write(stage, "new")?;
            Ok(())
        })
        .unwrap_err();
    assert!(err.to_string().contains("changed"));
    assert!(!f.place.exists());
    f.save();
    let err = f
        .build(|stage| {
            fs::rename(&f.place, f.request.project.join("prior"))?;
            fs::write(&f.place, b"good")?;
            fs::write(stage, "new")?;
            Ok(())
        })
        .unwrap_err();
    assert!(err.to_string().contains("changed"));
    f.assert_intact(b"good");
    f.request.consent = Consent::RecognizedOnly;
    assert!(f.build(|_| panic!("identity was reused")).is_err());
}

#[test]
fn empty_output_failure_and_cancellation_keep_the_previous_place() {
    let f = Fixture::new();
    f.save();
    assert!(
        f.build(|_| Ok(()))
            .unwrap_err()
            .to_string()
            .contains("empty")
    );
    let error = f
        .build(|p| {
            fs::write(p, "partial")?;
            anyhow::bail!("fixture failed")
        })
        .unwrap_err();
    assert!(error.to_string().contains("fixture failed"));
    f.assert_intact(b"good");
    let control = Control::default();
    let err = execute(&f.request, Some(&f.records), &control, None, |p| {
        fs::write(p, "partial")?;
        assert!(control.cancel());
        Ok(())
    })
    .unwrap_err();
    assert!(crate::interrupt::is_cancelled(&err));
    f.assert_intact(b"good");
}

#[test]
fn a_locked_place_and_mapped_sources_are_protected_even_with_consent() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut f = Fixture::new();
    f.save();
    f.request.consent = Consent::Overwrite;
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&f.place)
        .unwrap();
    assert!(f.build(|_| panic!("locked destination")).is_err());
    drop(lock);
    f.assert_intact(b"good");

    let linked = f.request.project.join("linked.rbxl");
    fs::hard_link(f.request.project.join("src/init.luau"), &linked).unwrap();
    for path in [
        "src/game.rbxl",
        "SRC/other.rbxl",
        "linked.rbxl",
        "default.project.json",
    ] {
        f.request.output = Some(path.into());
        assert!(f.build(|_| panic!("unsafe output")).is_err());
    }
    f.assert_intact(b"good");
}

#[test]
fn a_cleanup_problem_keeps_the_cause_and_identifies_the_partial_file() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new();
    f.save();
    let mut locked = None;
    let err = f
        .build(|stage| {
            fs::write(stage, "partial")?;
            locked = Some((
                stage.to_owned(),
                fs::OpenOptions::new()
                    .read(true)
                    .share_mode(3)
                    .open(stage)?,
            ));
            Err(crate::interrupt::Cancelled.into())
        })
        .unwrap_err();
    let (path, _lock) = locked.unwrap();
    assert!(crate::interrupt::is_cancelled(&err));
    assert!(
        err.to_string().contains(&path.display().to_string()),
        "{err:#}"
    );
    assert_eq!(fs::read(path).unwrap(), b"partial");
    assert_eq!(fs::read(&f.place).unwrap(), b"good");
}

#[test]
fn custom_output_recognition_needs_project_identity_contents_and_reliable_storage() {
    let mut f = Fixture::new();
    f.request.output = Some("../exports/Game.rbxlx".into());
    let saved = f.save();
    let expected = f._root.path().join("exports/Game.rbxlx");
    assert_eq!(
        saved.path.canonicalize().unwrap(),
        expected.canonicalize().unwrap()
    );
    assert!(f.save().warning.is_none());
    let project = f.request.project.clone();
    fs::rename(&project, f._root.path().join("first")).unwrap();
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join(PROJECT_FILE), PROJECT).unwrap();
    assert!(f.build(|_| panic!("different project")).is_err());
    f.request.consent = Consent::Overwrite;
    f.save();
    f.request.consent = Consent::RecognizedOnly;
    fs::write(&saved.path, "edit").unwrap();
    assert!(f.build(|_| panic!("modified file")).is_err());
    f.request.consent = Consent::Overwrite;
    f.save();
    let blocked = f._root.path().join("blocked");
    fs::write(&blocked, "not a directory").unwrap();
    let saved = execute(
        &f.request,
        Some(&blocked),
        &Control::default(),
        None,
        |stage| {
            fs::write(stage, "good")?;
            Ok(())
        },
    )
    .unwrap();
    assert!(saved.warning.unwrap().contains("consent"));
    assert_eq!(fs::read(&saved.path).unwrap(), b"good");
    f.request.consent = Consent::RecognizedOnly;
    assert!(f.build(|_| panic!("stale recognition")).is_err());
}

#[test]
fn missing_invalid_and_alternate_projects_do_not_start_rojo() {
    let f = Fixture::new();
    let root = &f.request.project;
    fs::rename(root.join(PROJECT_FILE), root.join("jest.project.json")).unwrap();
    fs::write(f._root.path().join(PROJECT_FILE), PROJECT).unwrap();
    assert!(f.build(|_| panic!("alternate project")).is_err());
    for bytes in [b"{".as_slice(), b"{}", br#"{"tree":{"$path":"absent"}}"#] {
        fs::write(root.join(PROJECT_FILE), bytes).unwrap();
        assert!(
            f.build(|_| panic!("bad project or missing dependency"))
                .is_err()
        );
    }
    assert!(!f.place.exists());
}

#[test]
fn missing_wally_dependencies_are_reported_without_installing() {
    let f = Fixture::new();
    let root = &f.request.project;
    fs::write(
        root.join("wally.toml"),
        "[dependencies]\nExample = \"example/library@1.0.0\"\n",
    )
    .unwrap();
    let err = f.build(|_| panic!("missing dependency")).unwrap_err();
    assert!(err.to_string().contains("Example"), "{err:#}");
    assert!(!root.join("Packages").exists());
    assert!(!root.join("wally.lock").exists());
}

#[test]
fn a_junction_cannot_redirect_output() {
    let mut f = Fixture::new();
    let output = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J", "linked", "src"])
        .current_dir(&f.request.project)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    f.request.consent = Consent::Overwrite;
    f.request.output = Some("linked/Game.rbxl".into());
    assert!(f.build(|_| panic!("redirected output")).is_err());
    assert!(!f.request.project.join("src/Game.rbxl").exists());
}

const DRIVER: &[&str] = &[
    "--exact",
    "commands::build::tests::build_process",
    "--nocapture",
];
const ARGS: &str = "RPROJ_TEST_BUILD_ARGS";

pub(crate) fn build_while_watching(project: &Path, watch: &Path) {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(DRIVER)
        .env(ARGS, "[]")
        .env("RPROJ_TEST_BUILD_WATCH", watch)
        .current_dir(project)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(project.join("build/WatchAcceptance.rbxl").is_file());
}

#[test]
fn build_process() {
    use clap::Parser;
    use std::process::Command;

    if let Ok(args) = std::env::var(ARGS) {
        let args: Vec<String> = serde_json::from_str(&args).unwrap();
        let cli =
            crate::Cli::parse_from(["rproj", "build"].into_iter().map(String::from).chain(args));
        let root = std::env::var_os("RPROJ_TEST_BUILD_WATCH")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap().join("watch"));
        let result = crate::background_watch::with_test_root(&root, || crate::dispatch(cli));
        std::process::exit(i32::from(crate::internal_result_exit_code(result)));
    }

    let f = Fixture::new();
    let root = &f.request.project;
    let exe = std::env::current_exe().unwrap();
    let shim = f._root.path();
    let command = || {
        let mut cmd = Command::new(&exe);
        cmd.args(DRIVER)
            .env(ARGS, "[]")
            .env("PATH", shim)
            .current_dir(root);
        cmd
    };
    let missing = command().output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("Rojo is missing"));
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "tests/fixtures/build_rojo.rs", "-o"])
            .arg(shim.join("rojo.exe"))
            .status()
            .unwrap()
            .success()
    );
    fs::create_dir_all(root.join("watch")).unwrap();
    let gate = fs::File::create(root.join("watch/start.lock")).unwrap();
    gate.lock().unwrap();
    let blocked = command().output().unwrap();
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("Watch startup"));
    assert!(!f.place.exists());
    drop(gate);
    crate::background_watch::with_watching_fixture(|watch| {
        let success = command()
            .env("RPROJ_TEST_BUILD_WATCH", watch)
            .output()
            .unwrap();
        assert!(success.status.success(), "{success:?}");
        f.assert_intact(b"partial complete");
        let failure = command()
            .env("RPROJ_TEST_BUILD_WATCH", watch)
            .env("FAIL_BUILD", "1")
            .output()
            .unwrap();
        assert!(!failure.status.success());
        assert!(String::from_utf8_lossy(&failure.stderr).contains("Fixture build failed"));
        f.assert_intact(b"partial complete");

        let mut session = crate::test_common::Session::start_program(
            &exe,
            root,
            DRIVER,
            &[
                (ARGS, "[]"),
                ("RPROJ_TEST_BUILD_WATCH", watch.to_str().unwrap()),
                ("PATH", shim.to_str().unwrap()),
                ("HOLD_WRITER", "1"),
            ],
        );
        session.wait_for("Writer ready");
        session.send("\x03");
        let outcome = session.finish();
        assert_ne!(outcome.code, 0);
        outcome.assert_contains("cancelled");
        outcome.assert_lacks("Saved place");
        f.assert_intact(b"partial complete");
    });
}

#[test]
#[ignore = "requires installed Rojo on PATH"]
fn real_rojo_places_and_restart_consent() {
    use std::process::Command;

    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("Game 日本");
    fs::create_dir_all(project.join("src")).unwrap();
    let script = project.join("src/Hello.luau");
    fs::write(&script, "return true").unwrap();
    let config = project.join(PROJECT_FILE);
    let doc = r#"{"name":"My Game 日本","tree":{"$className":"DataModel","ReplicatedStorage":{"$path":"src"}}}"#;
    fs::write(&config, doc).unwrap();
    fs::write(project.join("jest.project.json"), "invalid").unwrap();
    let run = |args: &[&str], success: bool| {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(DRIVER)
            .env(ARGS, serde_json::to_string(args).unwrap())
            .current_dir(&project)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            success,
            "{args:?} {stdout} {stderr}"
        );
        assert_eq!(stdout.contains("Saved place"), success, "{stdout} {stderr}");
        assert_eq!(fs::read(&script).unwrap(), b"return true");
        stderr.into_owned()
    };
    let place = project.join("build/My Game 日本.rbxl");
    run(&[], true);
    let bytes = fs::read(&place).unwrap();
    assert!(bytes.starts_with(b"<roblox!"));
    run(&[], true);
    run(&["--format", "rbxlx"], true);
    let xml = fs::read_to_string(place.with_extension("rbxlx")).unwrap();
    assert!(xml.contains("<roblox") && xml.contains("return true"));
    let custom = ["-o", "../other folder/Game.rbxlx"];
    run(&custom, true);
    run(&custom, true);
    run(&["-o", "bad.rbxl", "--format", "rbxlx"], false);
    assert!(!project.join("bad.rbxl").exists());
    fs::write(&place, "edited").unwrap();
    assert!(run(&[], false).contains("--overwrite"));
    assert_eq!(fs::read(&place).unwrap(), b"edited");
    run(&["--overwrite"], true);
    let records = project.join("records");
    fs::rename(&records, project.join("prior")).unwrap();
    fs::write(&records, "blocked").unwrap();
    assert!(run(&["--overwrite"], true).contains("needs consent"));
    assert!(fs::read(&place).unwrap().starts_with(b"<roblox!"));
    run(&[], false);
    fs::write(&config, doc.replace("My Game 日本", "../unsafe")).unwrap();
    assert!(run(&[], true).contains("folder name"));
    assert!(project.join("build/Game 日本.rbxl").exists());
    fs::write(&config, doc.replace("\"DataModel\"", "123")).unwrap();
    let prior = fs::read(&place).unwrap();
    run(&["--overwrite"], false);
    assert_eq!(fs::read(&place).unwrap(), prior);
}
