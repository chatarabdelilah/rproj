use super::*;
use crate::test_common::Session;
use clap::Parser;
use std::{net::TcpStream, process::Command};

const DRIVER: &[&str] = &[
    "--exact",
    "commands::serve::tests::foreground",
    "--nocapture",
];
const ARGS: &str = "RPROJ_TEST_SERVE_ARGS";
const CUSTOM: &str = "Lobby's 日本 Room.project.json";

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    storage: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Game 日本");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir(root.join("lobby")).unwrap();
        fs::write(root.join("src/Hello.luau"), "return 'original'").unwrap();
        fs::write(root.join("lobby/Hello.luau"), "return 'lobby'").unwrap();
        fs::write(root.join(PROJECT_FILE), r#"{"name":"Game","tree":{"$className":"DataModel","ReplicatedStorage":{"$path":"src"}}}"#).unwrap();
        Self {
            storage: temp.path().join("state"),
            root,
            _temp: temp,
        }
    }

    fn custom(&self, port: u16) -> String {
        let doc = serde_json::json!({"name":"Lobby", "servePort":port, "serveAddress":"0.0.0.0",
            "tree":{"$className":"DataModel","ReplicatedStorage":{"$path":"lobby"}}})
        .to_string();
        fs::write(self.root.join(CUSTOM), &doc).unwrap();
        doc
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(DRIVER)
            .env(ARGS, serde_json::to_string(args).unwrap())
            .env("RPROJ_TEST_SERVE_ROOT", &self.storage)
            .current_dir(&self.root);
        cmd
    }

    fn start(&self, args: &[&str], path: &str) -> Session {
        let session = Session::start_program(
            &std::env::current_exe().unwrap(),
            &self.root,
            DRIVER,
            &[
                (ARGS, &serde_json::to_string(args).unwrap()),
                ("RPROJ_TEST_SERVE_ROOT", self.storage.to_str().unwrap()),
                ("PATH", path),
            ],
        );
        session.wait_for("Connect separately");
        session
    }
}

fn failure(cmd: &mut Command, expected: &str) -> String {
    let output = cmd.output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && error.contains(expected),
        "{output:?}"
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Serving \""));
    error.into_owned()
}

fn stop(mut session: Session, port: u16) {
    session.send("\x03");
    let result = session.finish();
    assert_eq!(result.code, 0, "{}", result.text);
    result.assert_contains("Stopped Serve");
    TcpListener::bind(("127.0.0.1", port)).unwrap();
}

fn port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn foreground() {
    if let Ok(args) = std::env::var(ARGS) {
        let args: Vec<String> = serde_json::from_str(&args).unwrap();
        let cli = crate::Cli::parse_from(["rproj".to_owned()].into_iter().chain(args));
        let root = PathBuf::from(std::env::var_os("RPROJ_TEST_SERVE_ROOT").unwrap());
        let result =
            crate::background_watch::with_test_root(&root.join("watch"), || crate::dispatch(cli));
        std::process::exit(i32::from(crate::internal_result_exit_code(result)));
    }
    let f = Fixture::new();
    let shim = f._temp.path();
    let path = shim.to_str().unwrap();
    let command = |args: &[&str]| {
        let mut cmd = f.command(args);
        cmd.env("PATH", path);
        cmd
    };
    failure(&mut command(&["serve"]), "Rojo is missing");
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "tests/fixtures/serve_rojo.rs", "-o"])
            .arg(shim.join("rojo.exe"))
            .status()
            .unwrap()
            .success()
    );
    failure(&mut command(&["serve", "--project", CUSTOM]), "saved Rojo");
    let selected = port();
    let doc = f.custom(selected);
    let args = ["serve", "--project", CUSTOM];
    let independent = TcpListener::bind(("127.0.0.1", selected)).unwrap();
    let error = failure(&mut command(&args), "busy");
    let retry = error
        .split_once("rproj serve --project 'Lobby''s 日本 Room.project.json' --port ")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let alternate = f.start(&["serve", "--project", CUSTOM, "--port", retry], path);
    stop(alternate, retry.parse().unwrap());
    assert!(TcpStream::connect(independent.local_addr().unwrap()).is_ok());
    drop(independent);
    failure(
        command(&args).env("FAIL_SERVE", "1"),
        "Fixture startup failure",
    );
    let session = f.start(&args, path);
    let other = Fixture::new();
    failure(
        command(&["serve"]).current_dir(&other.root),
        "Another rproj Serve",
    );
    failure(
        &mut command(&["build", "-o", "LOBBY/Game.rbxl"]),
        "synced path",
    );
    failure(&mut command(&["upgrade", "--yes"]), "Ctrl+C");
    failure(&mut command(&["configure", "stylua"]), "Ctrl+C");
    fs::copy(shim.join("rojo.exe"), shim.join("lute.exe")).unwrap();
    let mut graph = crate::graph::ProjectGraph {
        package_workflow: crate::config::PackageWorkflow::None,
        ..Default::default()
    };
    graph.choose("test", Some("testez"));
    crate::config::project_file::save_to(&graph, &f.root).unwrap();
    for args in [&["watch"][..], &["test", "--", "tests"]] {
        let output = command(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    assert!(!f.root.join("lobby/Game.rbxl").exists());
    assert_eq!(fs::read_to_string(f.root.join(CUSTOM)).unwrap(), doc);
    assert!(TcpStream::connect(("127.0.0.1", selected)).is_ok());
    let manifest = "[package]\nname = \"example/game\"\nversion = \"1.0.0\"\nrealm = \"shared\"\n[dependencies]\nExample = \"example/library@1.0.0\"\n";
    fs::write(f.root.join("wally.toml"), manifest).unwrap();
    graph.package_workflow = crate::config::PackageWorkflow::Wally;
    crate::config::project_file::save_to(&graph, &f.root).unwrap();
    failure(&mut command(&["watch"]), "Ctrl+C");
    failure(&mut command(&["test", "--", "tests"]), "Ctrl+C");
    stop(session, selected);
    let crash = Fixture::new();
    crash.custom(selected);
    fs::write(crash.root.join("hold-launcher"), "").unwrap();
    let server = crash.start(&args, path);
    fs::write(crash.root.join("exit-listener"), "").unwrap();
    let outcome = server.finish();
    assert_ne!(outcome.code, 0);
    outcome.assert_contains("listener on");
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    failure(&mut command(&args), "Example");
    assert!(!f.root.join("wally.lock").exists());
    assert_eq!(
        fs::read_to_string(f.root.join("wally.toml")).unwrap(),
        manifest
    );
    fs::write(f.root.join(CUSTOM), doc.replace("\"lobby\"", "\"absent\"")).unwrap();
    failure(&mut command(&args), "absent");
}

#[test]
fn preparation_and_active_mounts_are_project_scoped() {
    use rproj_core::serve::Operation;
    let f = Fixture::new();
    let other = Fixture::new();
    let access = Access::new(&f.root).unwrap();
    assert!(compatibility::Gate::start(&f.root).is_err());
    drop(access);
    let gate = compatibility::Gate::start(&f.root).unwrap();
    assert!(Access::new(&f.root).is_err());
    let active = gate.publish(&f.root.join(PROJECT_FILE), &[]).unwrap();
    assert!(guard(&f.root, Operation::Configure).is_err());
    assert!(guard(&other.root, Operation::Configure).is_ok());
    let path = paths::resolved(&f.root.join("src/Game.rbxl")).unwrap();
    let control = rproj_core::build::Control::default();
    assert!(build_guard(&path, &control).is_err());
    drop(active);
    let mut pins = build_guard(&path, &control).unwrap();
    assert!(build_guard(&path.with_file_name("game.rbxl"), &control).is_err());
    build_guard(&path.with_file_name("other.rbxl"), &control).unwrap();
    let _unicode = build_guard(&path.with_file_name("AΣ1.rbxl"), &control).unwrap();
    assert!(build_guard(&path.with_file_name("Aσ1.rbxl"), &control).is_err());
    let gate = compatibility::Gate::start(&other.root).unwrap();
    assert!(
        gate.publish(
            &other.root.join(PROJECT_FILE),
            &[path.parent().unwrap().into()]
        )
        .is_err()
    );
    assert!(guard(&f.root, Operation::Configure).is_ok());
    let gate = compatibility::Gate::start(&f.root).unwrap();
    let project = f.root.join(CUSTOM);
    f.custom(34872);
    let _active = gate.publish(&project, &[]).unwrap();
    fs::write(
        &project,
        r#"{"tree":{"Nested":{"$path":"nested.project.json"}}}"#,
    )
    .unwrap();
    fs::write(
        f.root.join("nested.project.json"),
        r#"{"tree":{"Shared":{"$path":"src"},"Again":{"$path":"nested.project.json"}}}"#,
    )
    .unwrap();
    let error = before_save(&path, &mut pins, &control).unwrap_err();
    assert!(error.to_string().contains("synced path"), "{error:#}");
}

#[test]
fn nested_directory_projects_protect_external_and_missing_mounts() {
    let f = Fixture::new();
    let feature = f.root.join("src/Feature");
    fs::create_dir(&feature).unwrap();
    fs::write(
        feature.join(PROJECT_FILE),
        r#"{"tree":{"Shared":{"$path":"../../lobby"},"Missing":{"$path":"../../removed"}}}"#,
    )
    .unwrap();
    let project = f.root.join(PROJECT_FILE);
    let gate = compatibility::Gate::start(&f.root).unwrap();
    let _active = gate.publish(&project, &[]).unwrap();
    let control = rproj_core::build::Control::default();
    for folder in ["lobby", "removed"] {
        let output = paths::resolved(&f.root.join(folder).join("Game.rbxl")).unwrap();
        let err = build_guard(&output, &control).unwrap_err();
        assert!(err.to_string().contains("synced path"), "{err:#}");
    }
    let output = paths::resolved(&f.root.join("build/Game.rbxl")).unwrap();
    build_guard(&output, &control).unwrap();
}

#[test]
fn unrelated_listener_is_never_ready() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let std::net::SocketAddr::V4(address) = listener.local_addr().unwrap() else {
        unreachable!()
    };
    assert!(matches!(
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(listener::probe(address, u32::MAX, 0))
            .unwrap(),
        listener::State::Busy
    ));
    assert!(TcpStream::connect(address).is_ok());
}

#[test]
#[ignore = "requires installed Rojo on PATH and free default port"]
fn real_rojo() {
    let f = Fixture::new();
    let path = std::env::var("PATH").unwrap();
    // Let the real tool reject an invalid Rojo node with redirected I/O.
    fs::write(
        f.root.join(CUSTOM),
        r#"{"name":"Bad","tree":{"$className":42}}"#,
    )
    .unwrap();
    failure(
        &mut f.command(&["serve", "--project", CUSTOM]),
        "Rojo exited",
    );
    let session = f.start(&["serve"], &path);
    session.wait_for("127.0.0.1:34872");
    let read = |endpoint: &str| {
        ureq::get(format!("http://127.0.0.1:34872/api/{endpoint}"))
            .call()
            .unwrap()
            .body_mut()
            .read_to_vec()
            .unwrap()
    };
    // Rojo sends MessagePack. Inspect the literal reference and source strings
    // in the disposable fixture without adding a protocol dependency.
    let info = read("rojo");
    let info = String::from_utf8_lossy(&info);
    let id = info
        .split_once("rootInstanceId")
        .and_then(|(_, tail)| {
            tail.split(|c: char| !c.is_ascii_hexdigit())
                .find(|s| s.len() == 32)
        })
        .unwrap_or_else(|| panic!("Cannot find the root reference in {info:?}"));
    let tree = format!("read/{id}");
    let contains = |source: &str| {
        read(&tree)
            .windows(source.len())
            .any(|s| s == source.as_bytes())
    };
    assert!(contains("return 'original'"));
    fs::write(f.root.join("src/Hello.luau"), "return 'changed'").unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while !contains("return 'changed'") {
        assert!(
            Instant::now() < deadline,
            "Rojo did not return the saved edit"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    stop(session, 34872);

    let independent = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = independent.local_addr().unwrap();
    let doc = f.custom(addr.port());
    let error = failure(&mut f.command(&["serve", "--project", CUSTOM]), "busy");
    let prefix = "rproj serve --project 'Lobby''s 日本 Room.project.json' --port ";
    let retry = error
        .split_once(prefix)
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let session = f.start(&["serve", "--project", CUSTOM, "--port", retry], &path);
    session.wait_for("Overriding");
    session.wait_for(&format!("127.0.0.1:{retry}"));
    failure(&mut f.command(&["serve"]), "Another rproj Serve");
    assert!(TcpStream::connect(addr).is_ok());
    let build = f.command(&["build"]).output().unwrap();
    assert!(build.status.success(), "{build:?}");
    assert!(f.root.join("build/Game.rbxl").is_file());
    stop(session, retry.parse().unwrap());
    assert!(TcpStream::connect(addr).is_ok());
    assert_eq!(fs::read_to_string(f.root.join(CUSTOM)).unwrap(), doc);
    drop(independent);
    let session = f.start(&["serve", "--project", CUSTOM], &path);
    session.wait_for(&addr.to_string());
    stop(session, addr.port());
}
