use super::*;
use rproj_core::catalog::wally_packages;
use rproj_core::creation::{CompositionDraft, ProjectGraph, capability_owned};

pub(super) fn check_required(s: &Selection, project: &ProjectGraph) -> Result<()> {
    let Local::Package {
        package: Some(name),
        alias,
        ..
    } = &s.local
    else {
        return Ok(());
    };
    if s.intent == Intent::Restore {
        return Ok(());
    }
    let derived = project.derived();
    for spec in wally_packages::PACKAGES {
        if capability_owned(spec.key)
            && (derived.packages.iter().any(|k| k == spec.key)
                || project.packages.iter().any(|k| k == spec.key))
        {
            ensure!(
                !spec.alias().eq_ignore_ascii_case(alias)
                    && !spec
                        .source
                        .split_once('@')
                        .is_some_and(|(source, _)| source == name),
                "An enabled feature requires {}. Manage it through Edit packages & capabilities.",
                spec.key
            );
        }
    }
    Ok(())
}

pub(super) fn protect_update(s: &Selection, files: &mut BTreeMap<String, FileState>) -> Result<()> {
    let path = s.project.join("rproj.toml");
    let state = file_state(&path, false)?;
    if state.id.is_some() {
        let current = text(&path)?;
        ensure!(
            state.content == Some(blake3::hash(current.as_bytes()).to_string()),
            "rproj.toml changed during review."
        );
        let project = toml::from_str(&current)?;
        check_required(s, &project)?;
        if project.test_runner() == Some(crate::graph::TestRunner::JestRoblox) {
            let name = "jest.project.json";
            files.insert(name.into(), file_state(&s.project.join(name), false)?);
        }
    }
    files.insert("rproj.toml".into(), state);
    Ok(())
}

pub(super) fn forget(
    input: &str,
    name: &str,
    manifest: &toml::Value,
    mut project: ProjectGraph,
) -> Result<(String, ProjectGraph)> {
    let Some(spec) = wally_packages::PACKAGES.iter().find(|p| {
        p.source
            .split_once('@')
            .is_some_and(|(source, _)| source == name)
    }) else {
        return Ok((input.into(), project));
    };
    let Some(index) = project.packages.iter().position(|k| k == spec.key) else {
        return Ok((input.into(), project));
    };
    for realm in ["dependencies", "server-dependencies", "dev-dependencies"] {
        if let Some(table) = manifest.get(realm).and_then(toml::Value::as_table)
            && table.values().any(|value| {
                value
                    .as_str()
                    .and_then(|v| v.split_once('@'))
                    .is_some_and(|(id, _)| id == name)
            })
        {
            return Ok((input.into(), project));
        }
    }
    #[derive(serde::Deserialize)]
    struct Saved {
        packages: Vec<toml::Spanned<String>>,
    }
    let saved: Saved = toml::from_str(input)?;
    let span = saved
        .packages
        .get(index)
        .context("Missing recorded selection.")?
        .span();
    let mut output = input.to_owned();
    // Drop a following comma, leaving whitespace and comments intact.
    // With no following comma the preceding comma becomes a legal trailing one.
    let mut comment = false;
    for (offset, ch) in input[span.end..].char_indices() {
        match ch {
            '\n' => comment = false,
            '#' => comment = true,
            _ if comment || ch.is_whitespace() => {}
            ',' => {
                output.remove(span.end + offset);
                break;
            }
            _ => break,
        }
    }
    output.replace_range(span, "");
    project.packages.remove(index);
    ensure!(
        !project.packages.iter().any(|k| k == spec.key)
            && toml::from_str::<ProjectGraph>(&output)? == project,
        "Cannot safely remove this saved choice."
    );
    CompositionDraft::new(project.clone()).validate()?;
    Ok((output, project))
}

pub(super) fn verify_packages(s: &Selection, entries: &[Local]) -> Result<()> {
    let mut matched = false;
    for entry in entries {
        if let Local::Package {
            alias,
            realm,
            presence,
            resolution,
            locked,
            package,
            ..
        } = entry
        {
            ensure!(
                *presence == rproj_core::PresenceState::Present
                    && *resolution == rproj_core::ResolutionState::Resolved,
                "Cannot verify the lock and installed files for {alias}."
            );
            if let Local::Package {
                alias: key,
                realm: section,
                package: name,
                ..
            } = &s.local
                && key == alias
                && section == realm
            {
                ensure!(
                    locked.as_ref() == Some(&s.version) && package == name,
                    "Unexpected installed version or package."
                );
                matched = true;
            }
        }
    }
    ensure!(
        matched != (s.intent == Intent::Remove),
        "Unexpected installed alias after review."
    );
    Ok(())
}

/// Keep the IPC preview short even for a fresh checkout. The input and
/// output digests still cover every path in the installed and staged trees.
pub(super) fn missing_paths(old: &Tree, installed: &Tree, restoring: bool) -> Vec<String> {
    let mut preview = Vec::new();
    let action = if restoring {
        "Restore"
    } else {
        "Restore files first. Missing"
    };
    for dir in DIRS {
        let mut missing = old.keys().filter(|path| {
            path.starts_with(dir)
                // An empty mount alone has no generated code to restore.
                && (restoring || path.components().count() > 1)
                && !installed.contains_key(*path)
        });
        for path in missing.by_ref().take(3) {
            preview.push(format!("{action} {}", path.display()));
        }
        let more = missing.count();
        if more > 0 {
            preview.push(format!("{action} {more} more paths under {dir}/."));
        }
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_restore_has_a_bounded_preview_for_each_realm() {
        let state = FileState {
            id: None,
            content: None,
        };
        let mut old = Tree::new();
        for i in 0..20_000 {
            old.insert(
                Path::new("Packages").join(format!("module{i}.lua")),
                state.clone(),
            );
        }
        old.insert("DevPackages/Test.lua".into(), state);
        for restoring in [false, true] {
            let preview = missing_paths(&old, &Tree::new(), restoring);
            assert_eq!(preview.len(), 5);
            assert!(preview[3].contains("19997 more paths under Packages/"));
            assert!(preview[4].contains("Test.lua"));
        }
    }

    #[test]
    fn enabled_runners_protect_custom_aliases_but_allow_repair() {
        for (runner, package) in [
            ("jest-roblox", "roblox/jest"),
            ("jest-roblox", "roblox/jest-globals"),
            ("testez", "roblox/testez"),
        ] {
            let graph: ProjectGraph = toml::from_str(&format!(
                "mode='expert'\npackage_workflow='wally'\n[capabilities]\ntest='{runner}'"
            ))
            .unwrap();
            let mut s = Selection::install(
                "Example".into(),
                "example/custom",
                "1.0.0",
                "Custom",
                rproj_core::Realm::Dev,
            )
            .unwrap();
            if let Local::Package {
                package: source, ..
            } = &mut s.local
            {
                *source = Some(package.into());
            }
            for intent in [Intent::Remove, Intent::Pin, Intent::Update] {
                s.intent = intent;
                assert!(check_required(&s, &graph).is_err(), "{package}");
            }
            s.intent = Intent::Restore;
            check_required(&s, &graph).unwrap();
        }
    }

    #[test]
    fn last_alias_removes_only_the_related_selection() {
        let input =
            "mode = 'expert'\npackages = [\n 'promise', # preserve, this\n 'vide'\n]\nextra = 10\n";
        let other: toml::Value =
            toml::from_str("[server-dependencies]\nOther = 'evaera/promise@=4.0.0'").unwrap();
        let remove = |manifest| {
            forget(
                input,
                "evaera/promise",
                manifest,
                toml::from_str(input).unwrap(),
            )
            .unwrap()
        };
        assert_eq!(remove(&other).0, input);
        let (after, graph) = remove(&toml::from_str("").unwrap());
        assert_eq!(graph.packages, ["vide"]);
        assert_eq!(after, input.replace("'promise',", ""));
    }
}
