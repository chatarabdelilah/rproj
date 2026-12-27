//! Test-only Rojo shim. The launcher can exit while the writer still owns the file.
use std::{env, fs, io::Write, process::Command, thread, time::Duration};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args[0] == "writer" {
        let gate = fs::File::open("launcher.lock").unwrap();
        gate.lock().unwrap();
        let mut file = fs::File::create(&args[1]).unwrap();
        file.write_all(b"partial").unwrap();
        println!("Writer ready");
        if env::var_os("HOLD_WRITER").is_some() {
            thread::sleep(Duration::from_secs(30));
        }
        file.write_all(b" complete").unwrap();
        return;
    }
    assert_eq!(&args[..3], ["build", "default.project.json", "-o"]);
    if env::var_os("FAIL_BUILD").is_some() {
        fs::write(&args[3], b"partial").unwrap();
        eprintln!("Fixture build failed");
        std::process::exit(2);
    }
    let gate = fs::File::create("launcher.lock").unwrap();
    gate.lock().unwrap();
    let _writer = Command::new(env::current_exe().unwrap())
        .args(["writer", &args[3]])
        .spawn()
        .unwrap();
    // Let Windows release the lock at process exit, before the writer starts.
    std::process::exit(0);
}
