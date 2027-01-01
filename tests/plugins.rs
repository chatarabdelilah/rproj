use std::{fs, path::Path, process::Command};

use rproj_core::plugins::{Evidence, Folder, Inventory};

fn invoke(root: &Path, args: &[&str], success: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_rproj"))
        .current_dir(root)
        .env("LOCALAPPDATA", root)
        .env("APPDATA", root)
        .env("RPROJ_LOG_DIR", root.join("diagnostics"))
        .env_remove("RPROJ_NO_LOG")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    String::from_utf8(if success {
        output.stdout
    } else {
        output.stderr
    })
    .unwrap()
}

fn desktop(root: &Path) -> Inventory {
    serde_json::from_str(&invoke(root, &["--rproj-workbench", "plugins-v1"], true)).unwrap()
}

#[test]
fn offline_cli_and_desktop_agree_without_a_project_or_writes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let folder = root.join("Roblox").join("Plugins");
    let missing = desktop(root);
    assert_eq!(missing.folder, Folder::Missing);
    assert_eq!(missing.entries.len(), 7);
    assert!(invoke(root, &["plugins", "list"], true).contains(&missing.summary()));
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(desktop(root).folder, Folder::Scanned);
    fs::write(root.join("setup.toml"), "unchanged").unwrap();
    for name in ["RojoManagedPlugin.rbxm", "世界 Tools.LUAU", "ignore.txt"] {
        fs::write(folder.join(name), name).unwrap();
    }

    let inventory = desktop(root);
    assert!(!inventory.checked);
    assert_eq!(inventory.entries.len(), 8);
    let list = invoke(root, &["plugins", "list"], true);
    for entry in &inventory.entries {
        assert!(list.contains(&format!(
            "{} · {} · {}",
            entry.id,
            entry.name,
            entry.evidence.label()
        )));
    }
    let local = inventory
        .entries
        .iter()
        .find(|e| e.evidence == Evidence::Unidentified)
        .unwrap();
    assert_eq!(local.id, "file:世界 Tools.LUAU");
    let inspection = invoke(root, &["plugins", "inspect", &local.id], true);
    assert!(inspection.contains(local.evidence.explanation()));
    assert!(inspection.contains("Unmanaged"));
    assert!(invoke(root, &["plugins", "inspect", "rojo-plugin"], true).contains("Filename only"));
    assert!(
        invoke(root, &["plugins", "inspect", "../setup.toml"], false).contains("Unknown plugin ID")
    );
    invoke(root, &["plugins", "install"], false);
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    assert_eq!(
        fs::read_to_string(root.join("setup.toml")).unwrap(),
        "unchanged"
    );
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    for name in ["RojoManagedPlugin.rbxm", "世界 Tools.LUAU", "ignore.txt"] {
        assert_eq!(fs::read_to_string(folder.join(name)).unwrap(), name);
    }
}

#[test]
fn unreadable_directory_is_distinct_from_an_empty_scan() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("Roblox")).unwrap();
    fs::write(root.join("Roblox").join("Plugins"), "not a directory").unwrap();
    let report = desktop(root);
    assert_eq!(report.folder, Folder::Unreadable);
    assert!(invoke(root, &["plugins", "list"], true).contains(&report.summary()));
    assert_eq!(report.entries.len(), 7);
}
