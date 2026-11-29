use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn root() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("rproj"))
}

pub fn active_bundle(root: &Path) -> io::Result<PathBuf> {
    let marker = root.join("active-bundle");
    if fs::metadata(&marker)?.len() != 32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid rproj bundle identifier",
        ));
    }
    let id = fs::read_to_string(marker)?;
    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid rproj bundle identifier",
        ));
    }
    Ok(root.join("versions").join(id))
}

pub fn desktop_launcher() -> Option<PathBuf> {
    let root = root()?;
    let launcher = root.join("bin").join("rproj-desktop.exe");
    let bundle = active_bundle(&root).ok()?;
    (launcher.is_file()
        && bundle.join("rproj-desktop.exe").is_file()
        && bundle.join("rproj.exe").is_file())
    .then_some(launcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_marker_accepts_only_a_single_identifier() {
        let root = tempfile::tempdir().unwrap();
        let marker = root.path().join("active-bundle");
        let id = "b2318d664a744763a956e3cd319a7f9a";
        fs::write(&marker, id).unwrap();
        assert_eq!(
            active_bundle(root.path()).unwrap(),
            root.path().join("versions").join(id)
        );
        for invalid in [
            "../",
            "b2318d664a744763a956e3cd319a7f9/",
            "b2318d664a744763a956e3cd319a7f9a\n",
        ] {
            fs::write(&marker, invalid).unwrap();
            assert_eq!(
                active_bundle(root.path()).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }
}
