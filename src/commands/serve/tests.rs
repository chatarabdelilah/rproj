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
const MANIFEST: &str = "[package]\nname = \"example/game\"\nversion = \"1.0.0\"\nrealm = \"shared\"\n[dependencies]\nExample = \"example/library@1.0.0\"\n";

#[test]
fn background_worker() {
    if std::env::var_os(ARGS).is_some() {
        let payload = std::env::args()
            .skip_while(|a| a != "--skip")
            .nth(1)
            .unwrap();
        let root = PathBuf::from(std::env::var_os("RPROJ_TEST_SERVE_ROOT").unwrap());
        let args: Vec<String> = serde_json::from_str(&payload).unwrap();
        let argv = || args.iter().map(std::ffi::OsString::from);
        crate::background_watch::with_test_root(&root.join("watch"), || {
            background::internal(argv())
                .or_else(|| crate::background_watch::windows::internal(argv()))
                .unwrap()
        })
        .unwrap();
    }
}

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    storage: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.storage.join("serve/session.json").exists() {
            let _ = self.command(&["serve", "stop"]).output();
        }
        if self.storage.join("watch/session.json").exists() {
            let _ = self.command(&["watch", "stop"]).output();
        }
    }
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Player’s Game 日本");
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

#[track_caller]
fn failure(cmd: &mut Command, expected: &str) -> String {
    let output = cmd.output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && error.contains(expected),
        "Expected failure containing {expected:?}, got {output:?}"
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Serving \""));
    error.into_owned()
}

#[track_caller]
fn success(cmd: &mut Command, expected: &str) -> String {
    let output = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains(expected),
        "Expected success containing {expected:?}, got {output:?}"
    );
    text.into_owned()
}

fn stop_foreground(mut session: Session, port: u16) {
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
        let root = PathBuf::from(std::env::var_os("RPROJ_TEST_SERVE_ROOT").unwrap());
        let result = crate::background_watch::with_test_root(&root.join("watch"), || {
            if args == ["check"] {
                return crate::workbench::run_check(&std::env::current_dir()?);
            }
            if args.first().is_some_and(|verb| verb == "serve-v1") {
                let _reservation = if let Some(output) = std::env::var_os("RPROJ_TEST_SERVE_BUILD")
                {
                    Some(build_guard(
                        &paths::resolved(Path::new(&output))?,
                        &rproj_core::build::Control::default(),
                    )?)
                } else {
                    None
                };
                let report = super::worker(serde_json::from_str(&args[1])?)?;
                println!("\n{}", serde_json::to_string(&report)?);
                return Ok(());
            }
            let cli = crate::Cli::parse_from(["rproj".to_owned()].into_iter().chain(args));
            crate::dispatch(cli)
        });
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
    stop_foreground(alternate, retry.parse().unwrap());
    assert!(TcpStream::connect(independent.local_addr().unwrap()).is_ok());
    drop(independent);
    failure(
        command(&args).env("FAIL_SERVE", "1"),
        "Fixture startup failure",
    );
    let session = f.start(&args, path);
    let other = Fixture::new();
    let status = success(
        command(&["serve", "status"]).current_dir(&other.root),
        "Foreground",
    );
    assert!(status.contains(CUSTOM) && status.contains(&format!("127.0.0.1:{selected}")));
    failure(&mut command(&["serve", "stop"]), "Ctrl+C");
    failure(&mut command(&["serve", "start"]), "Another rproj Serve");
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
    fs::write(f.root.join("wally.toml"), MANIFEST).unwrap();
    graph.package_workflow = crate::config::PackageWorkflow::Wally;
    crate::config::project_file::save_to(&graph, &f.root).unwrap();
    failure(&mut command(&["watch"]), "Ctrl+C");
    failure(&mut command(&["test", "--", "tests"]), "Ctrl+C");
    stop_foreground(session, selected);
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
        MANIFEST
    );
    fs::write(f.root.join(CUSTOM), doc.replace("\"lobby\"", "\"absent\"")).unwrap();
    failure(&mut command(&args), "absent");
}

#[test]
fn interrupted_starter_cannot_launch_after_stop() {
    let f = Fixture::new();
    let root = f.storage.join("serve");
    fs::create_dir_all(&root).unwrap();
    let id = random_token().unwrap();
    let gate = session::starting(&root).unwrap();
    let handoff = compatibility::handoff(&root, &id).unwrap();
    compatibility::verify_handoff(&root, &id).unwrap();
    // Simulate exit between CreateProcess and the worker taking owner.lock.
    drop((handoff, gate));
    let runtime = runtime().unwrap();
    runtime.block_on(session::show(&root, true)).unwrap();
    let options = ServeOptions {
        project: Some(f.root.join(PROJECT_FILE)),
        port: None,
    };
    let err = runtime
        .block_on(serve(&root, id, Mode::Background, options))
        .unwrap_err();
    assert!(err.to_string().contains("starter exited"), "{err:#}");
    assert!(!root.join("session.json").exists());
}

#[test]
fn background() {
    if outside("background") {
        return;
    }
    let f = Fixture::new();
    let shim = f._temp.path();
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "tests/fixtures/serve_rojo.rs", "-o"])
            .arg(shim.join("rojo.exe"))
            .status()
            .unwrap()
            .success()
    );
    let command = |args: &[&str]| {
        let mut cmd = f.command(args);
        cmd.env("PATH", shim);
        cmd
    };
    let selected = port();
    f.custom(selected);
    let start = ["serve", "start", "--project", CUSTOM];
    let status = ["serve", "status"];
    let logs = ["serve", "logs"];
    let stop = ["serve", "stop"];
    // Hold the real output reservation through the entire Stop. The owner
    // must keep servicing its pipe without depending on the lock's release.
    let storage = f.storage.join("serve");
    fs::create_dir_all(&storage).unwrap();
    let outputs = crate::background_watch::windows::open_lock(&storage, "outputs.lock").unwrap();
    outputs.try_lock().unwrap();
    let blocked = command(&start)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !storage.join("session.json").exists() {
        assert!(
            Instant::now() < deadline,
            "Serve did not publish its starting session"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    success(&mut command(&status), "Starting Serve");
    success(&mut command(&stop), "Stopped Serve");
    assert!(!blocked.wait_with_output().unwrap().status.success());
    drop(outputs);
    // Simulate an uninterruptible filesystem read. Stop must report the
    // unconfirmed cleanup and let this worker exit before a manual retry.
    let blocked = command(&[
        "serve",
        "start",
        "--project",
        CUSTOM,
        "--port",
        &selected.to_string(),
    ])
    .env("RPROJ_TEST_STALLED_READ", "1")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let reply = command(&status).output().unwrap();
        if String::from_utf8_lossy(&reply.stdout).contains("Starting Serve") {
            assert!(
                String::from_utf8_lossy(&reply.stdout).contains(&format!("127.0.0.1:{selected}"))
            );
            break;
        }
        assert!(Instant::now() < deadline, "{reply:?}");
        std::thread::sleep(Duration::from_millis(25));
    }
    failure(&mut command(&stop), "Cannot confirm cancellation");
    assert!(!blocked.wait_with_output().unwrap().status.success());
    assert!(Instant::now() < deadline);
    success(&mut command(&logs), "Cannot confirm cancellation");
    let starter = command(&start)
        .env("SLOW_SERVE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !f.root.join("preparing").exists() {
        assert!(Instant::now() < deadline, "The fixture never started");
        std::thread::sleep(Duration::from_millis(25));
    }
    success(&mut command(&status), "Starting Serve");
    success(&mut command(&stop), "Stopped Serve");
    let cancelled = starter.wait_with_output().unwrap();
    assert!(!cancelled.status.success(), "{cancelled:?}");
    failure(command(&start).env("FAIL_SERVE", "1"), "Rojo exited");
    success(&mut command(&logs), "Fixture startup failure");
    failure(command(&start).env("NESTED_SERVE", "1"), "nested launchers");
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    let launch = || {
        command(&start)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = launch();
    let second = launch();
    let a = first.wait_with_output().unwrap();
    let b = second.wait_with_output().unwrap();
    assert_ne!(a.status.success(), b.status.success(), "{a:?} {b:?}");
    let refused = if a.status.success() { b } else { a };
    assert!(String::from_utf8_lossy(&refused.stderr).contains("Another rproj Serve"));
    success(&mut command(&status), "Background");
    let recent = success(&mut command(&logs), "Fixture listener");
    assert!(recent.contains(CUSTOM) && !recent.contains("Fixture startup failure"));
    let desktop =
        |control: Control| command(&["serve-v1", &serde_json::to_string(&control).unwrap()]);
    let report = |control| {
        let output = desktop(control).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        // The subprocess is a test binary with its own stdout banner.
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .find_map(|line| serde_json::from_str::<Report>(line).ok())
            .unwrap()
    };
    let query = || {
        let Report::Status(Some(s)) = report(Control::Status) else {
            panic!("Missing session")
        };
        s
    };
    let live = query();
    assert_eq!(live.state, State::Serving);
    let owner = live.identity();
    let mut stale = owner.clone();
    stale.id.push('x');
    let stop_owner = |owner| Control::Stop {
        owner,
        switch_to: None,
    };
    failure(&mut desktop(stop_owner(stale.clone())), "changed sessions");
    failure(&mut desktop(Control::Logs(stale)), "changed sessions");
    let mut other_project = owner.clone();
    other_project.project = f.root.join(PROJECT_FILE);
    failure(&mut desktop(stop_owner(other_project)), "changed sessions");
    failure(
        &mut desktop(Control::Stop {
            owner: owner.clone(),
            switch_to: Some(Request {
                project: f.root.join("missing.project.json"),
                port: None,
            }),
        }),
        "Cannot switch Serve",
    );
    let Report::Logs {
        owner: logged,
        text,
    } = report(Control::Logs(owner.clone()))
    else {
        panic!("Missing logs")
    };
    assert_eq!(logged, owner);
    assert!(recent.trim_end().ends_with(text.trim_end()));
    assert_eq!(query(), live);
    fs::copy(shim.join("rojo.exe"), shim.join("lute.exe")).unwrap();
    fs::create_dir(f.root.join(".lute")).unwrap();
    fs::write(f.root.join(".lute/check.luau"), "").unwrap();
    success(&mut command(&["check"]), "Fixture check");
    let mut graph = crate::graph::ProjectGraph {
        package_workflow: crate::config::PackageWorkflow::None,
        ..Default::default()
    };
    graph.choose("test", Some("testez"));
    crate::config::project_file::save_to(&graph, &f.root).unwrap();
    success(&mut command(&["test", "--", "tests"]), "Fixture test");
    let manifest = f.root.join("wally.toml");
    fs::write(&manifest, MANIFEST).unwrap();
    graph.package_workflow = crate::config::PackageWorkflow::Wally;
    crate::config::project_file::save_to(&graph, &f.root).unwrap();
    failure(&mut command(&["watch"]), "rproj serve stop");
    failure(&mut command(&["watch", "start"]), "rproj serve stop");
    failure(&mut command(&["test", "--", "tests"]), "rproj serve stop");
    assert!(!f.root.join("wally.lock").exists());
    fs::remove_file(manifest).unwrap();
    failure(&mut command(&["serve"]), "Another rproj Serve");
    failure(&mut command(&start), "Another rproj Serve");
    failure(&mut command(&["upgrade", "--yes"]), "rproj serve stop");
    failure(&mut command(&["configure", "stylua"]), "rproj serve stop");
    failure(
        &mut command(&["build", "-o", "lobby/Game.rbxl"]),
        "synced path",
    );
    assert!(TcpStream::connect(("127.0.0.1", selected)).is_ok());
    // A corrupted endpoint or stale record must not authorize Stop, even
    // when the original control channel is still reachable.
    let record = f.storage.join("serve/session.json");
    let original = fs::read(&record).unwrap();
    let mut stale: serde_json::Value = serde_json::from_slice(&original).unwrap();
    stale["session"]["project"] = "elsewhere.project.json".into();
    fs::write(&record, stale.to_string()).unwrap();
    failure(&mut command(&stop), "unresponsive");
    failure(&mut command(&status), "unresponsive");
    failure(&mut command(&start), "Another rproj Serve");
    fs::write(&record, &original).unwrap();
    success(&mut command(&status), "Serving");
    // Block the Stopping write until the owned listener has been released.
    let barrier = fs::File::create(storage.join("delay-status")).unwrap();
    barrier.lock().unwrap();
    let mut stopping = command(&stop)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while TcpListener::bind(("127.0.0.1", selected)).is_err() {
        assert!(
            Instant::now() < deadline,
            "Shutdown waited on the status write"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(stopping.try_wait().unwrap().is_none());
    drop(barrier);
    let output = stopping.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Stopped Serve"));
    let replacement = TcpListener::bind(("127.0.0.1", selected)).unwrap();
    success(&mut command(&stop), "Stopped Serve");
    fs::write(&record, original).unwrap();
    failure(&mut command(&stop), "Restart Serve manually");
    success(&mut command(&status), "Serve failed");
    let abandoned = query();
    assert_eq!(abandoned.state, State::Failed);
    assert_eq!(abandoned.port().unwrap().get(), selected);
    failure(&mut command(&start), &retry_prefix(&f));
    let other = Fixture::new();
    success(command(&logs).current_dir(&other.root), &retry_prefix(&f));
    success(command(&status).current_dir(&other.root), &retry_prefix(&f));
    let default = quoted_project(&f, PROJECT_FILE);
    failure(
        &mut command(&["serve", "start", "--port", &selected.to_string()]),
        &format!("rproj serve start --project '{default}' --port "),
    );
    assert!(TcpStream::connect(replacement.local_addr().unwrap()).is_ok());
    drop(replacement);
    let failed = query();
    assert_eq!(failed.port().unwrap().get(), selected);
    assert!(failed.suggested_port.is_some());
    failure(
        &mut desktop(Control::Start {
            request: Request {
                project: f.root.join("missing.project.json"),
                port: None,
            },
            previous: Some(failed.identity()),
        }),
        "Choose a saved Rojo project file",
    );
    assert_eq!(query(), failed);
    success(&mut command(&logs), &format!("Port {selected} is busy"));
    let retry = |previous| Control::Start {
        request: Request {
            project: failed.project.clone(),
            port: failed.port(),
        },
        previous: Some(previous),
    };
    failure(&mut desktop(retry(owner)), "changed sessions");
    success(&mut desktop(retry(failed.identity())), "Serving");
    let replacement = query();
    assert_ne!(replacement.identity(), failed.identity());
    assert_eq!(replacement.address.unwrap().port(), selected);
    let explicit = session::read::<session::Record>(&storage, "session.json")
        .unwrap()
        .unwrap();
    runtime()
        .unwrap()
        .block_on(explicit.previous_client_status())
        .unwrap();
    failure(
        &mut desktop(stop_owner(failed.identity())),
        "changed sessions",
    );
    let independent = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let busy = independent.local_addr().unwrap();
    let switch = |port| Control::Stop {
        owner: replacement.identity(),
        switch_to: Some(Request {
            project: f.root.join(CUSTOM),
            port,
        }),
    };
    failure(
        desktop(switch(None)).env("RPROJ_TEST_SERVE_BUILD", f.root.join("lobby/Game.rbxl")),
        "Wait for Build",
    );
    assert_eq!(query(), replacement);
    failure(
        &mut desktop(Control::Stop {
            owner: replacement.identity(),
            switch_to: Some(Request {
                project: replacement.project.clone(),
                port: None,
            }),
        }),
        "already serving",
    );
    assert_eq!(query(), replacement);
    let Report::SwitchBusy {
        owner,
        request,
        port,
        suggested,
    } = report(switch(std::num::NonZeroU16::new(busy.port())))
    else {
        panic!("Expected a conflict before Stop")
    };
    assert_eq!(owner, replacement.identity());
    assert_eq!(request.project, f.root.join(CUSTOM));
    assert_eq!(port, busy.port());
    assert_ne!(suggested.get(), port);
    assert_eq!(query(), replacement);
    let Report::Status(Some(stopped)) = report(switch(None)) else {
        panic!("Expected a confirmed Stop")
    };
    assert_eq!(stopped.identity(), replacement.identity());
    assert_eq!(stopped.state, State::Stopped);
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    let Report::Status(Some(switched)) = report(Control::Start {
        request: Request {
            project: f.root.join(CUSTOM),
            port: None,
        },
        previous: Some(stopped.identity()),
    }) else {
        panic!("Expected a replacement server")
    };
    assert_ne!(switched.id, stopped.id);
    assert_eq!(switched.project, f.root.join(CUSTOM));
    assert_eq!(switched.state, State::Serving);
    assert_eq!(switched.address.unwrap().port(), selected);
    assert_eq!(query(), switched);
    assert!(TcpStream::connect(("127.0.0.1", selected)).is_ok());
    success(&mut desktop(stop_owner(switched.identity())), "Stopped");
    assert!(TcpStream::connect(busy).is_ok());
    drop(independent);
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    success(&mut command(&start), "Serving");
    fs::write(f.root.join("exit-listener"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    let failed = loop {
        let output = command(&status).output().unwrap();
        if String::from_utf8_lossy(&output.stdout).contains("Serve failed") {
            break String::from_utf8_lossy(&output.stdout).into_owned();
        }
        assert!(Instant::now() < deadline, "{output:?}");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        !failed.contains("Recent output may be incomplete"),
        "{failed}"
    );
    success(&mut command(&logs), "Fixture listener exited");
    failure(&mut command(&stop), "Serve failed");
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    fs::remove_file(f.root.join("exit-listener")).unwrap();
    success(&mut command(&start), "Serving");
    fs::write(f.root.join("close-listener"), "").unwrap();
    // Read the file directly. No control request may trigger this probe.
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let last = session::read::<session::Record>(&storage, "session.json")
            .unwrap()
            .unwrap();
        if last.session.state == State::Failed {
            assert!(last.session.message.contains("disappeared"));
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(100));
    }
    fs::remove_file(f.root.join("close-listener")).unwrap();
    fs::write(f.root.join("wally.toml"), MANIFEST).unwrap();
    failure(&mut command(&start), "Example");
    success(&mut command(&logs), "Example");
    assert!(!f.root.join("wally.lock").exists());
    fs::remove_file(f.root.join("wally.toml")).unwrap();
    fs::write(&record, "stale").unwrap();
    success(&mut command(&start), "Serving");
    // Deny replacement of the final log but allow status publication.
    use std::os::windows::fs::OpenOptionsExt;
    let logging = query().identity();
    let _log = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(storage.join("background.json"))
        .unwrap();
    let stopped = success(&mut command(&stop), "Stopped Serve");
    assert!(
        stopped.contains("Recent output may be incomplete"),
        "{stopped}"
    );
    success(&mut command(&status), "Cannot save Serve logs");
    success(&mut command(&logs), "Recent output may be incomplete");
    let Report::Logs { text, .. } = report(Control::Logs(logging)) else {
        panic!("Missing logs after Stop")
    };
    assert!(text.contains("Cannot save Serve logs"), "{text}");
    TcpListener::bind(("127.0.0.1", selected)).unwrap();
    failure(&mut command(&start), "Cannot save Serve logs");
    failure(&mut command(&logs), "Recent output is unavailable");
    drop(_log);
    let foreground = f.start(&["serve", "--project", CUSTOM], shim.to_str().unwrap());
    failure(&mut command(&logs), "Recent output is unavailable");
    stop_foreground(foreground, selected);
    failure(&mut command(&logs), "Recent output is unavailable");
}

fn quoted_project(f: &Fixture, name: &str) -> String {
    f.root
        .join(name)
        .to_string_lossy()
        .replace('\'', "''")
        .replace('’', "’’")
}

fn retry_prefix(f: &Fixture) -> String {
    let project = quoted_project(f, CUSTOM);
    format!("rproj serve start --project '{project}' --port ")
}

#[test]
fn large_diagnostics_fit_the_status_and_log_reader() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut record = session::Record::new(random_token().unwrap(), Mode::Background, root).unwrap();
    record.session.message = format!("Missing {}\nRetry.", "日本語\u{1}".repeat(150_000));
    let runtime = runtime().unwrap();
    let _runtime = runtime.enter();
    let mut owner = Owner {
        storage: root,
        deadline: Instant::now(),
        pipe: record.listen(true).unwrap(),
        record,
        output: output::Output::new(),
    };
    owner.publish(State::Failed).unwrap();
    let last = session::read::<session::Record>(root, "session.json")
        .unwrap()
        .unwrap();
    assert!(last.session.message.starts_with("Missing "));
    assert!(last.session.message.ends_with("Retry."));
    let log = session::read::<serde_json::Value>(root, "background.json")
        .unwrap()
        .unwrap();
    assert_eq!(log["session"]["message"], last.session.message);
}

// Like the Watch lifecycle test, run the launcher from a normal Windows job.
// The build runner itself can prohibit BREAKAWAY_FROM_JOB. Keep that failure
// visible in production. Only the test wrapper uses WMI.
fn outside(test: &str) -> bool {
    if std::env::var_os("RPROJ_TEST_SERVE_LAUNCHER").is_some() {
        return false;
    }
    let temp = tempfile::tempdir().unwrap();
    let script = temp.path().join("test.ps1");
    let quote = quote_powershell;
    let exe = std::env::current_exe().unwrap();
    fs::write(&script, format!(r#"{bom}
$env:RPROJ_TEST_SERVE_LAUNCHER = '1'
$env:PATH = '{path}'
$env:RUSTUP_TOOLCHAIN = '{toolchain}'
Set-Location -LiteralPath '{cwd}'
& '{exe}' --exact 'commands::serve::tests::{test}' --include-ignored --nocapture 2>&1 | Out-File "$PSScriptRoot\output" -Encoding utf8
[IO.File]::WriteAllText("$PSScriptRoot\pending", [string]$LASTEXITCODE)
[IO.File]::Move("$PSScriptRoot\pending", "$PSScriptRoot\done")
"#, bom = '\u{feff}', path = quote(&std::env::var("PATH").unwrap()),
        toolchain = quote(&std::env::var("RUSTUP_TOOLCHAIN").unwrap_or_default()),
        cwd = quote(std::env::current_dir().unwrap().to_str().unwrap()),
        exe = quote(exe.to_str().unwrap()))).unwrap();
    let command = format!(
        "powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
        script.display()
    );
    let output = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command",
        &format!("$result = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{CommandLine='{}'}}; exit $result.ReturnValue", quote(&command))]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let done = temp.path().join("done");
    let deadline = Instant::now() + Duration::from_secs(90);
    while !done.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    let text = fs::read_to_string(temp.path().join("output")).unwrap_or_default();
    assert!(
        fs::read_to_string(done).is_ok_and(|s| s == "0") && text.contains("1 passed"),
        "{text}"
    );
    true
}

#[test]
fn preparation_and_active_mounts_are_project_scoped() {
    use rproj_core::serve::Operation;
    let f = Fixture::new();
    let other = Fixture::new();
    let packages = paths::resolved(&f.root.join("Packages/Example")).unwrap();
    let mounts = [packages];
    crate::background_watch::with_unresponsive_fixture(&f.root, || {
        use crate::background_watch::windows::serve_guard;
        assert!(serve_guard(&f.root, &[]).is_err());
        assert!(serve_guard(&other.root, &[]).is_ok());
        assert!(serve_guard(&other.root, &mounts).is_err());
    });
    let access = Access::new(&f.root).unwrap();
    assert!(compatibility::Gate::start(&f.root).is_err());
    let publish_other = || {
        compatibility::Gate::start(&other.root)
            .unwrap()
            .publish(&other.root.join(PROJECT_FILE), &mounts)
    };
    assert!(publish_other().is_err());
    drop(access);
    let other_active = publish_other().unwrap();
    assert!(Access::new(&f.root).unwrap().serving());
    drop(other_active);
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
fn preparation_checks_saved_mount_edits_and_pins_nested_projects() {
    let game = Fixture::new();
    let other = Fixture::new();
    let project = game.root.join(PROJECT_FILE);
    let nested = game.root.join("nested.project.json");
    let _active = compatibility::Gate::start(&game.root)
        .unwrap()
        .publish(&project, &[])
        .unwrap();
    fs::write(
        &project,
        r#"{"tree":{"Nested":{"$path":"nested.project.json"}}}"#,
    )
    .unwrap();
    fs::write(&nested, r#"{"tree":{"Shared":{"$path":"src"}}}"#).unwrap();
    let access = Access::new(&other.root).unwrap();
    assert!(!access.serving());
    let edit =
        serde_json::json!({"tree":{"Shared":{"$path":other.root.join("Packages")}}}).to_string();
    assert!(fs::write(&nested, &edit).is_err());
    assert!(fs::write(&project, &edit).is_err());
    drop(access);
    fs::write(&nested, edit).unwrap();
    assert!(Access::new(&other.root).unwrap().serving());
    fs::write(&nested, "{").unwrap();
    assert!(Access::new(&other.root).unwrap().serving());
    let added = Fixture::new();
    let edited = serde_json::json!({"tree":{
        "Nested":{"$path":"nested.project.json"},
        "Added":{"$path":added.root.join("Packages")}
    }});
    fs::write(&project, edited.to_string()).unwrap();
    assert!(Access::new(&added.root).unwrap().serving());
    assert!(Access::new(&other.root).unwrap().serving());
    let unrelated = Fixture::new();
    let access = Access::new(&unrelated.root).unwrap();
    assert!(!access.serving());
    assert!(fs::write(&nested, r#"{"tree":{}}"#).is_err());
    drop(access);
    fs::write(&nested, r#"{"tree":{}}"#).unwrap();
    assert!(!Access::new(&other.root).unwrap().serving());
    fs::write(&project, "{").unwrap();
    let access = Access::new(&other.root).unwrap();
    assert!(!access.serving());
    assert!(fs::write(&project, r#"{"tree":{}}"#).is_err());
    drop(access);
    fs::write(&project, r#"{"tree":{}}"#).unwrap();
}

#[test]
fn configuration_guards_direct_file_mounts_in_both_orders() {
    use rproj_core::serve::Operation;
    let game = Fixture::new();
    let other = Fixture::new();
    let config = other.root.join("rproj.toml");
    fs::write(&config, "").unwrap();
    let mounts = [config.canonicalize().unwrap()];
    let publish = || {
        compatibility::Gate::start(&game.root)
            .unwrap()
            .publish(&game.root.join(PROJECT_FILE), &mounts)
    };
    let access = guard(&other.root, Operation::Configure).unwrap();
    assert!(publish().is_err());
    drop(access);
    let _active = publish().unwrap();
    assert!(guard(&other.root, Operation::Configure).is_err());
    assert!(!Access::new(&other.root).unwrap().serving());
}

#[test]
fn preparation_resolves_package_junctions() {
    let game = Fixture::new();
    let other = Fixture::new();
    let junction = other.root.join("Packages");
    let target = game.root.join("src");
    let made = Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&junction)
        .arg(&target)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let mounts = [target.canonicalize().unwrap()];
    let access = Access::new(&other.root).unwrap();
    let publish = || {
        compatibility::Gate::start(&game.root)
            .unwrap()
            .publish(&game.root.join(PROJECT_FILE), &mounts)
    };
    assert!(publish().is_err());
    drop(access);
    let _active = publish().unwrap();
    assert!(Access::new(&other.root).unwrap().serving());
    drop(_active);
    let config = Fixture::new();
    let link = config.root.join(".vscode");
    let made = Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    assert!(!link.join("settings.json").exists());
    let configure = || guard(&config.root, rproj_core::serve::Operation::Configure);
    let access = configure().unwrap();
    assert!(publish().is_err());
    drop(access);
    let _active = publish().unwrap();
    assert!(configure().is_err());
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
    verify_edit(&f.root.join("src/Hello.luau"), 34872, "original");
    stop_foreground(session, 34872);
    real_custom(&f, &path);
}

#[test]
#[ignore = "requires installed Rojo on PATH"]
fn real_remap() {
    let f = Fixture::new();
    fs::write(
        f.root.join(PROJECT_FILE),
        r#"{"name":"Build","tree":{"$className":"DataModel"}}"#,
    )
    .unwrap();
    let child = f.root.join("nested.project.json");
    let project = f.root.join(CUSTOM);
    fs::write(&project, r#"{"name":"Game","tree":{"$className":"DataModel","ReplicatedStorage":{"$path":"nested.project.json"}}}"#).unwrap();
    let change = |mount: &str| {
        fs::write(&child,serde_json::json!({"name":"ReplicatedStorage","tree":{"$className":"ReplicatedStorage","Scripts":{"$path":mount}}}).to_string()).unwrap()
    };
    change("src");
    let port = port();
    let path = std::env::var("PATH").unwrap();
    let foreground = f.start(
        &["serve", "--project", CUSTOM, "--port", &port.to_string()],
        &path,
    );
    // Neither edit invokes a guard. Hold the output lock through a
    // temporary removal, a valid remap and the next malformed save.
    let gate =
        crate::background_watch::windows::open_lock(&f.storage.join("serve"), "outputs.lock")
            .unwrap();
    gate.try_lock().unwrap();
    fs::remove_file(&child).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    change("lobby");
    std::thread::sleep(Duration::from_secs(2));
    fs::write(&child, "{").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(gate);
    for broken in [
        "{",
        "{}",
        r#"{"tree":null}"#,
        r#"{"tree":{"Scripts":{"$path":42}}}"#,
    ] {
        fs::write(&child, broken).unwrap();
        failure(
            &mut f.command(&["build", "-o", "lobby/blocked.rbxl"]),
            "synced path",
        );
        failure(
            &mut f.command(&["build", "-o", "src/blocked.rbxl"]),
            "synced path",
        );
        let unrelated = Fixture::new();
        success(
            f.command(&["build"]).current_dir(&unrelated.root),
            "Saved place",
        );
    }
    stop_foreground(foreground, port);
}

fn verify_edit(file: &Path, port: u16, original: &str) {
    let read = |endpoint: &str| {
        ureq::get(format!("http://127.0.0.1:{port}/api/{endpoint}"))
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
    assert!(contains(&format!("return '{original}'")));
    fs::write(file, "return 'changed'").unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while !contains("return 'changed'") {
        assert!(
            Instant::now() < deadline,
            "Rojo did not return the saved edit"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn real_custom(f: &Fixture, path: &str) {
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
    let session = f.start(&["serve", "--project", CUSTOM, "--port", retry], path);
    session.wait_for("Overriding");
    session.wait_for(&format!("127.0.0.1:{retry}"));
    failure(&mut f.command(&["serve"]), "Another rproj Serve");
    assert!(TcpStream::connect(addr).is_ok());
    let build = f.command(&["build"]).output().unwrap();
    assert!(build.status.success(), "{build:?}");
    assert!(f.root.join("build/Game.rbxl").is_file());
    stop_foreground(session, retry.parse().unwrap());
    assert!(TcpStream::connect(addr).is_ok());
    assert_eq!(fs::read_to_string(f.root.join(CUSTOM)).unwrap(), doc);
    drop(independent);
    let session = f.start(&["serve", "--project", CUSTOM], path);
    session.wait_for(&addr.to_string());
    stop_foreground(session, addr.port());
}

#[test]
#[ignore = "requires installed Rojo on PATH"]
fn real_background() {
    if outside("real_background") {
        return;
    }
    let f = Fixture::new();
    let start = ["serve", "start", "--project", CUSTOM];
    let status = ["serve", "status"];
    let stop_args = ["serve", "stop"];
    let independent = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = independent.local_addr().unwrap();
    let doc = f.custom(addr.port());
    let error = failure(&mut f.command(&start), "busy");
    let retry = error
        .split_once(&retry_prefix(&f))
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let endpoint = format!("127.0.0.1:{retry}");
    let other = Fixture::new();
    let project = f.root.join(CUSTOM);
    let started = success(
        f.command(&[
            "serve",
            "start",
            "--project",
            project.to_str().unwrap(),
            "--port",
            retry,
        ])
        .current_dir(&other.root),
        "Overriding",
    );
    assert!(started.contains(&endpoint));
    let live = success(f.command(&status).current_dir(&other.root), &endpoint);
    assert!(live.contains(CUSTOM));
    verify_edit(
        &f.root.join("lobby/Hello.luau"),
        retry.parse().unwrap(),
        "lobby",
    );
    success(&mut f.command(&["serve", "logs"]), CUSTOM);
    success(&mut f.command(&["build"]), "Saved place");
    success(
        f.command(&["build"]).current_dir(&other.root),
        "Saved place",
    );
    failure(
        &mut f.command(&["build", "-o", "lobby/blocked.rbxl"]),
        "synced path",
    );
    success(&mut f.command(&stop_args), "Stopped Serve");
    TcpListener::bind(endpoint).unwrap();
    assert!(TcpStream::connect(addr).is_ok());
    assert_eq!(fs::read_to_string(f.root.join(CUSTOM)).unwrap(), doc);
    drop(independent);

    let path = std::env::var("PATH").unwrap();
    let foreground = f.start(&["serve", "--project", CUSTOM], &path);
    success(&mut f.command(&status), "Foreground");
    failure(&mut f.command(&start), "Another rproj Serve");
    failure(&mut f.command(&stop_args), "Ctrl+C");
    stop_foreground(foreground, addr.port());
    success(&mut f.command(&start), &addr.to_string());
    failure(&mut f.command(&["serve"]), "Another rproj Serve");
    let watch = |expected: &str| {
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            let out = f.command(&["watch", "status"]).output().unwrap();
            if String::from_utf8_lossy(&out.stdout).contains(expected) {
                return;
            }
            assert!(Instant::now() < deadline, "{out:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    success(&mut f.command(&["watch", "start"]), "Watch");
    watch("Watching");
    success(&mut f.command(&stop_args), "Stopped Serve");
    watch("Watching");
    let selected = port();
    let endpoint = format!("127.0.0.1:{selected}");
    success(
        &mut f.command(&["serve", "start", "--port", &selected.to_string()]),
        &endpoint,
    );
    success(&mut f.command(&["watch", "stop"]), "Stopping");
    watch("Stopped");
    success(&mut f.command(&status), &endpoint);
    verify_edit(&f.root.join("src/Hello.luau"), selected, "original");
    success(&mut f.command(&stop_args), "Stopped Serve");
    TcpListener::bind(endpoint).unwrap();
}
