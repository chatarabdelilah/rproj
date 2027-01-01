use super::*;

fn file(name: &str) -> LocalFile {
    LocalFile {
        name: name.into(),
        sha256: Some("a".repeat(64)),
        unreadable: false,
    }
}

fn release(tag: &str, digest: Option<&str>) -> Release {
    Release {
        tag_name: tag.into(),
        draft: false,
        prerelease: false,
        assets: vec![Asset {
            name: "Rojo.rbxm".into(),
            digest: digest.map(str::to_owned),
        }],
    }
}

fn checked(files: Vec<LocalFile>, latest: Release, recent: Vec<Release>) -> Inventory {
    let mut releases = Some(Releases {
        latest,
        recent: Ok(recent),
    });
    inventory(Folder::Scanned, files, true, |repo| match repo {
        "rojo-rbx/rojo" => Ok(releases.take().unwrap()),
        _ => Err("Offline.".into()),
    })
}

fn row<'a>(report: &'a Inventory, id: &str) -> &'a Entry {
    report.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn offline_inventory_keeps_guidance_and_files_separate() {
    let empty = inventory(Folder::Scanned, vec![], false, |_| panic!("network"));
    assert_eq!(empty.entries.len(), 7);
    assert!(empty.summary().contains("No local plugin files"));
    for id in ["scribe-studio", "resurface"] {
        assert_eq!(row(&empty, id).evidence, Evidence::Manual);
        assert_eq!(row(&empty, id).management(), "None");
    }
    let report = inventory(
        Folder::Scanned,
        vec![file("ROJOMANAGEDPLUGIN.RBXM"), file("発見.lua")],
        false,
        |_| panic!("network"),
    );
    assert_eq!(report.entries.len(), 8);
    assert_eq!(row(&report, "rojo-plugin").evidence, Evidence::Filename);
    assert_eq!(
        row(&report, "file:発見.lua").evidence,
        Evidence::Unidentified
    );
    assert!(report.entries.iter().all(|e| e.version.is_none()));
}

#[test]
fn digest_identifies_renamed_release_without_claiming_ownership() {
    let digest = format!("sha256:{}", "A".repeat(64));
    let report = checked(
        vec![file("名前.rbxm")],
        release("v2", Some(&format!("sha256:{}", "b".repeat(64)))),
        vec![release("v1", Some(&digest))],
    );
    let rojo = row(&report, "rojo-plugin");
    assert_eq!(rojo.evidence, Evidence::Verified);
    assert_eq!(rojo.version.as_deref(), Some("v1"));
    assert_eq!(rojo.latest.as_deref(), Some("v2"));
    assert_eq!(rojo.management(), "Unmanaged");
    assert_eq!(rojo.file.as_deref(), Some("名前.rbxm"));
    assert!(
        rojo.evidence
            .explanation()
            .contains("Studio loading is unconfirmed")
    );
}

#[test]
fn weak_or_unavailable_evidence_cannot_assign_a_version() {
    let other = format!("sha256:{}", "f".repeat(64));
    for digest in [None, Some("sha256:abc"), Some(other.as_str())] {
        let report = checked(
            vec![file("Rojo.rbxm"), file("Hoarcekat.rbxm")],
            release("v1", digest),
            vec![],
        );
        for id in ["rojo-plugin", "hoarcekat"] {
            let entry = row(&report, id);
            assert_eq!(entry.evidence, Evidence::Unverified);
            assert!(entry.version.is_none());
            assert_eq!(entry.management(), "Unmanaged");
        }
        assert_eq!(row(&report, "hoarcekat").note.as_deref(), Some("Offline."));
        assert!(report.summary().contains("unavailable"));
    }
}

#[test]
fn conflicting_tags_or_files_never_pick_a_winner() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let latest = || release("v2", Some(&digest));
    let conflict = checked(
        vec![file("Rojo.rbxm")],
        latest(),
        vec![{
            let mut older = release("v1", Some(&digest));
            older.assets[0].name = "Rojo.RBXM".into();
            older
        }],
    );
    let rojo = row(&conflict, "rojo-plugin");
    assert_eq!(rojo.evidence, Evidence::Ambiguous);
    assert!(rojo.version.is_none());

    let mut candidate = release("v2-rc", Some(&digest));
    candidate.prerelease = true;
    let report = checked(vec![file("Rojo.rbxm")], latest(), vec![candidate]);
    assert!(row(&report, "rojo-plugin").version.is_none());

    let changed = checked(vec![file("Rojo.rbxm")], latest(), vec![release("v2", None)]);
    let rojo = row(&changed, "rojo-plugin");
    assert!(rojo.version.is_none());
    assert!(rojo.note.as_ref().unwrap().contains("changed"));

    let duplicate = checked(
        vec![file("Rojo.rbxm"), file("copy.rbxm")],
        latest(),
        vec![latest()],
    );
    assert_eq!(duplicate.entries.len(), 9);
    for id in ["rojo-plugin", "file:Rojo.rbxm", "file:copy.rbxm"] {
        let entry = row(&duplicate, id);
        assert_eq!(entry.evidence, Evidence::Ambiguous);
        assert!(entry.version.is_none());
    }
}

#[test]
fn incomplete_scan_and_multiple_assets_fail_closed() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let mut multi = release("v1", Some(&digest));
    multi.assets.push(Asset {
        name: "Other.rbxm".into(),
        digest: None,
    });
    let report = checked(vec![file("Rojo.rbxm")], multi, vec![]);
    assert_eq!(row(&report, "rojo-plugin").evidence, Evidence::Unverified);
    let partial = inventory(Folder::Incomplete, vec![file("Rojo.rbxm")], true, |repo| {
        if repo == "rojo-rbx/rojo" {
            Ok(Releases {
                latest: release("v1", Some(&digest)),
                recent: Ok(vec![]),
            })
        } else {
            Err("Unavailable.".into())
        }
    });
    assert!(row(&partial, "rojo-plugin").version.is_none());
}

#[test]
fn stability_changes_and_conflicting_sources_block_verification() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let latest = || release("v1", Some(&digest));
    let mut withdrawn = latest();
    withdrawn.prerelease = true;
    let report = checked(vec![file("Rojo.rbxm")], latest(), vec![withdrawn]);
    let rojo = row(&report, "rojo-plugin");
    assert!(rojo.version.is_none() && rojo.latest.is_none());
    assert!(rojo.note.as_ref().unwrap().contains("changed"));

    let collision = inventory(Folder::Scanned, vec![file("copy.rbxm")], true, |repo| {
        let mut recent = Vec::new();
        match repo {
            "rojo-rbx/rojo" => (),
            "Kampfkarren/hoarcekat" => {
                let mut older = release("v0", None);
                older.assets.push(Asset {
                    name: "Other.rbxm".into(),
                    digest: None,
                });
                recent.push(older);
            }
            _ => return Err("Offline.".into()),
        }
        Ok(Releases {
            latest: latest(),
            recent: Ok(recent),
        })
    });
    let copy = row(&collision, "file:copy.rbxm");
    assert_eq!(copy.evidence, Evidence::Ambiguous);
    assert!(copy.version.is_none());
    assert!(copy.description.contains("rojo-plugin") && copy.description.contains("hoarcekat"));
}

#[test]
fn oversized_worker_inventory_keeps_the_catalog_and_reports_truncation() {
    let files = (0..4000)
        .map(|i| file(&format!("{i}-{}.lua", "界".repeat(80))))
        .collect();
    let mut report = inventory(Folder::Scanned, files, false, |_| panic!("network"));
    assert_eq!(report.entries.len(), 4007);
    report.limit_for_worker().unwrap();
    assert_eq!(report.folder, Folder::Truncated);
    assert!(report.summary().contains("rproj plugins list"));
    assert!(report.entries.len() > 7);
    assert_eq!(row(&report, "resurface").evidence, Evidence::Manual);
    assert!(serde_json::to_vec(&report).unwrap().len() < crate::operations::QUERY_LIMIT);
}

#[test]
fn incomplete_history_and_undisplayable_tags_still_count_as_conflicts() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let latest = || release("v1", Some(&digest));
    let report = inventory(Folder::Scanned, vec![file("copy.rbxm")], true, |repo| {
        let recent = match repo {
            "rojo-rbx/rojo" => Ok(Vec::new()),
            "Kampfkarren/hoarcekat" => Err("Timeout.".into()),
            _ => return Err("Offline.".into()),
        };
        Ok(Releases {
            latest: latest(),
            recent,
        })
    });
    assert_eq!(row(&report, "file:copy.rbxm").evidence, Evidence::Ambiguous);
    assert!(
        row(&report, "hoarcekat")
            .note
            .as_ref()
            .unwrap()
            .contains("Timeout")
    );
    let long = release(&"x".repeat(129), Some(&digest));
    let report = checked(vec![file("Rojo.rbxm")], latest(), vec![long]);
    let rojo = row(&report, "rojo-plugin");
    assert_eq!(rojo.evidence, Evidence::Unverified);
    assert!(rojo.version.is_none());
}
