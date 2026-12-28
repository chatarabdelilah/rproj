//! Test-only launcher with a listener in a separate process.
use std::{env, net::TcpListener, process::Command, thread, time::Duration};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args[0] == "sourcemap" {
        assert_eq!(args[1], "--watch");
        return;
    }
    if args[0] == "test" {
        assert_eq!(args[1], "tests");
        return;
    }
    if args[0] == "listen" {
        let _listener = TcpListener::bind(("127.0.0.1", args[1].parse::<u16>().unwrap())).unwrap();
        for _ in 0..450 {
            if std::path::Path::new("exit-listener").exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        return;
    }
    assert_eq!(&args[..4], ["serve", "--address", "127.0.0.1", "--port"]);
    assert!(std::path::Path::new(&args[5]).is_file());
    if env::var_os("FAIL_SERVE").is_some() {
        eprintln!("Fixture startup failure");
        std::process::exit(2);
    }
    // Exit before the listener. The parent job must still own the child.
    let _child = Command::new(env::current_exe().unwrap())
        .args(["listen", &args[4]])
        .spawn()
        .unwrap();
    if std::path::Path::new("hold-launcher").exists() {
        thread::sleep(Duration::from_secs(45));
    }
}
