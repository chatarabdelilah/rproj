use super::*;
use crate::updates::OFFICIAL_REGISTRY;
use crate::{PresenceState, ResolutionState};

#[test]
fn new_aliases_respect_catalog_identity_in_every_realm() {
    for realm in [
        crate::Realm::Shared,
        crate::Realm::Dev,
        crate::Realm::Server,
    ] {
        let install =
            |name, alias| Selection::install("Project".into(), name, "1.0.0", alias, realm);
        assert!(install("example/promise", "PrOmIsE").is_err());
        assert!(install("littensy/charm", "promise").is_err());
        assert!(install("evaera/promise", "Promise").is_ok());
        assert!(install("example/promise", "Async").is_ok());
        assert!(install("roblox/jest", "Custom").is_err());
    }
}

#[test]
fn install_requires_safe_module_names_and_exact_stable_versions() {
    let choose = |alias: &str, version: &str| {
        Selection::install(
            "Project".into(),
            "sample/signals",
            version,
            alias,
            crate::Realm::Shared,
        )
    };
    for alias in ["", "NUL", "_index", "IniT", "COM1", "../path", "alias.lua"] {
        assert!(choose(alias, "1.0.0").is_err());
    }
    assert!(choose("Signals", "1.2.0-beta.1").is_err());
    assert_eq!(
        choose("Signals", "1.2.0").unwrap().declaration().unwrap(),
        "sample/signals@=1.2.0"
    );
}

fn package(req: &str) -> Local {
    Local::Package {
        alias: "Signals".into(),
        realm: "dependencies".into(),
        package: Some("sample/signals".into()),
        declaration: format!("sample/signals@{req}"),
        registry: Some(OFFICIAL_REGISTRY.into()),
        requirement: Some(req.into()),
        locked: Some("1.2.0".into()),
        resolution: ResolutionState::Resolved,
        presence: PresenceState::Present,
    }
}

#[test]
fn offers_only_reproducible_newer_observed_targets() {
    for (req, expected) in [
        (
            "^1.2.0",
            vec!["sample/signals@^1.2.0", "sample/signals@^2.0.0"],
        ),
        ("=1.2.0", vec!["sample/signals@=2.0.0"]),
        (">=1.2.0, <2.0.0", vec!["sample/signals@>=1.2.0, <2.0.0"]),
    ] {
        let local = package(req);
        let comparison =
            local.compare(&["1.2.0", "1.3.0", "2.0.0"].map(|v| Version::parse(v).unwrap()));
        let mut entry = Entry {
            local,
            comparison,
            observed: true,
        };
        let project = std::path::Path::new("Skyline");
        assert_eq!(
            choices(project, &entry)
                .iter()
                .map(|s| s.declaration().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        entry.observed = false;
        assert!(choices(project, &entry).is_empty());
    }
}

#[test]
fn completion_requires_matching_owner_phase_and_exit() {
    let selection = Selection {
        intent: Intent::Update,
        project: "Skyline".into(),
        local: package("^1.2.0"),
        version: "1.3.0".into(),
    };
    let request = Request {
        protocol: PROTOCOL,
        id: "one".into(),
        action: Action::Prepare(selection.clone()),
    };
    let mut report = Report {
        protocol: PROTOCOL,
        id: "one".into(),
        selection,
        state: State::Writing,
    };
    assert!(report.verify(&request, true).is_err());
    report.state = State::Failed {
        possible_writes: true,
        reason: "failed".into(),
    };
    assert!(report.verify(&request, false).is_err());
    report.state = State::Failed {
        possible_writes: false,
        reason: "failed".into(),
    };
    assert!(report.verify(&request, false).is_ok());
    report.id = "another".into();
    assert!(report.verify(&request, false).is_err());
}
