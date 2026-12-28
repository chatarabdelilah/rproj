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
        println!("Fixture test");
        return;
    }
    if args[0] == "run" {
        assert_eq!(args[1], "check");
        println!("Fixture check");
        return;
    }
    if args[0] == "listen" {
        if env::var_os("NESTED_SERVE").is_some() {
            while !std::path::Path::new("intermediate-exited").exists() {
                thread::sleep(Duration::from_millis(10));
            }
        }
        let listener = TcpListener::bind(("127.0.0.1", args[1].parse::<u16>().unwrap())).unwrap();
        println!("Fixture listener on {}", args[1]);
        for _ in 0..450 {
            if std::path::Path::new("close-listener").exists() {
                drop(listener);
                thread::sleep(Duration::from_secs(45));
                return;
            }
            if std::path::Path::new("exit-listener").exists() {
                eprintln!("Fixture listener exited");
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        return;
    }
    if args[0] == "intermediate" {
        let _child = Command::new(env::current_exe().unwrap())
            .args(["listen", &args[1]])
            .spawn()
            .unwrap();
        return;
    }
    assert_eq!(&args[..4], ["serve", "--address", "127.0.0.1", "--port"]);
    assert!(std::path::Path::new(&args[5]).is_file());
    if env::var_os("FAIL_SERVE").is_some() {
        eprintln!("Fixture startup failure");
        std::process::exit(2);
    }
    if env::var_os("SLOW_SERVE").is_some() {
        std::fs::write("preparing", "").unwrap();
        thread::sleep(Duration::from_secs(45));
    }
    if env::var_os("NESTED_SERVE").is_some() {
        assert!(
            Command::new(env::current_exe().unwrap())
                .args(["intermediate", &args[4]])
                .status()
                .unwrap()
                .success()
        );
        std::fs::write("intermediate-exited", "").unwrap();
        return;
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
