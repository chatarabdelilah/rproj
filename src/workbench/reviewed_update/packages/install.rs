use super::*;
use rproj_core::{
    catalog::wally_packages,
    creation::{CompositionDraft, PackageWorkflow, ProjectGraph, capability_owned},
};

const CI: &str = ".github/workflows/ci.yml";
const ROJO: &str = "default.project.json";

/// Preserve user comments, unknown keys and formatting outside the array.
fn project_record(input: &str) -> Result<ProjectGraph> {
    let project: ProjectGraph = toml::from_str(input)?;
    ensure!(
        project.package_workflow == PackageWorkflow::Wally
            && !project.dropped.iter().any(|key| key == "wally.toml"),
        "Choose an rproj project with a managed Wally manifest."
    );
    CompositionDraft::new(project.clone()).validate()?;
    Ok(project)
}

fn record(input: &str, name: &str) -> Result<(String, ProjectGraph)> {
    let mut project = project_record(input)?;
    let Some(spec) = wally_packages::PACKAGES.iter().find(|p| {
        p.source
            .split_once('@')
            .is_some_and(|(source, _)| source == name)
    }) else {
        return Ok((input.to_owned(), project));
    };
    ensure!(
        !capability_owned(spec.key),
        "Manage this package through Edit Packages & Capabilities."
    );
    if project.packages.iter().any(|key| key == spec.key) {
        return Ok((input.to_owned(), project));
    }
    #[derive(serde::Deserialize)]
    struct Record {
        packages: Option<toml::Spanned<Vec<String>>>,
    }
    let parsed: Record = toml::from_str(input)?;
    let mut output = input.to_owned();
    let value = toml::Value::String(spec.key.into()).to_string();
    if let Some(items) = parsed.packages {
        let start = items.span().start;
        ensure!(
            input[start..].starts_with('['),
            "Unsupported package list in rproj.toml."
        );
        let separator = if items.get_ref().is_empty() { "" } else { ", " };
        output.insert_str(start + 1, &format!("{value}{separator}"));
    } else {
        let newline = if input.contains("\r\n") { "\r\n" } else { "\n" };
        output.insert_str(0, &format!("packages = [{value}]{newline}"));
    }
    project.packages.insert(0, spec.key.into());
    ensure!(
        toml::from_str::<ProjectGraph>(&output)? == project,
        "Cannot preserve the project record."
    );
    CompositionDraft::new(project.clone()).validate()?;
    Ok((output, project))
}

// A valid JSON document has exactly one unquoted colon per object member.
// Deserializing into Value collapses duplicate keys, including escaped ones.
pub(super) fn project_document(input: &str) -> Result<Value> {
    let document: Value = serde_json::from_str(input)?;
    fn members(value: &Value) -> usize {
        match value {
            Value::Object(map) => map.len() + map.values().map(members).sum::<usize>(),
            Value::Array(values) => values.iter().map(members).sum(),
            _ => 0,
        }
    }
    let mut quoted = false;
    let mut bytes = input.bytes();
    let mut fields = 0;
    while let Some(byte) = bytes.next() {
        match byte {
            b'\\' if quoted => {
                bytes.next();
            }
            b'"' => quoted = !quoted,
            b':' if !quoted => fields += 1,
            _ => {}
        }
    }
    ensure!(
        fields == members(&document),
        "Duplicate Rojo project keys require manual review."
    );
    Ok(document)
}

pub(super) fn verify_server(dir: &Path, alias: &str) -> Result<()> {
    let map: Value = serde_json::from_str(&text(&dir.join("sourcemap.json"))?)?;
    let mut node = &map;
    ensure!(
        node["className"] == "DataModel",
        "Expected a Rojo DataModel."
    );
    for (name, class) in [
        ("ServerScriptService", "ServerScriptService"),
        ("serverPackages", "Folder"),
        (alias, "ModuleScript"),
    ] {
        let mut matches = node["children"]
            .as_array()
            .context("Missing server hierarchy")?
            .iter()
            .filter(|v| v["name"] == name);
        node = matches
            .next()
            .context("Missing server mount in Rojo sourcemap")?;
        ensure!(
            matches.next().is_none() && node["className"] == class,
            "Ambiguous or unsafe server placement for {name}."
        );
    }
    Ok(())
}

fn mount(input: &str, realm: &str, alias: &str) -> Result<String> {
    let mut document = project_document(input)?;
    let (parent, key, folder) = match realm {
        "dependencies" => ("ReplicatedStorage", "packages", "Packages"),
        "server-dependencies" => ("ServerScriptService", "serverPackages", "ServerPackages"),
        "dev-dependencies" => ("ReplicatedStorage", "devPackages", "DevPackages"),
        _ => anyhow::bail!("Unknown Wally realm."),
    };
    let tree = document
        .get_mut("tree")
        .and_then(Value::as_object_mut)
        .context("Expected a Rojo tree.")?;
    ensure!(
        realm != "server-dependencies"
            || tree.get("$className").and_then(Value::as_str) == Some("DataModel"),
        "Server packages require a Rojo DataModel."
    );
    let service = tree
        .entry(parent)
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .context("Unsupported Rojo service.")?;
    ensure!(
        service
            .get("$className")
            .is_none_or(|value| value.as_str() == Some(parent)),
        "Unexpected Rojo class for {parent}."
    );
    let existing = service.contains_key(key);
    if let Some(node) = service.get_mut(key) {
        let children = node.as_object().context("Expected a Rojo mount.")?;
        ensure!(
            !children.keys().any(|name| name.eq_ignore_ascii_case(alias) || name.eq_ignore_ascii_case("_Index")),
            "The {key} mount already defines a child that conflicts with {alias} or _Index."
        );
        ensure!(
            node.get("$path").and_then(mount_path) == Some(folder),
            "The existing {key} mount conflicts with {folder}."
        );
        // Exclude only the verified path, so nested or duplicate mounts
        // still participate in the safety check before returning the original.
        node.as_object_mut()
            .context("Expected a Rojo mount.")?
            .remove("$path");
    }
    let mut paths = BTreeSet::new();
    mounts(&document, &mut paths)?;
    ensure!(
        !paths
            .iter()
            .filter_map(|path| path.components().next())
            .any(|part| part
                .as_os_str()
                .to_string_lossy()
                .trim_end_matches([' ', '.'])
                .eq_ignore_ascii_case(folder)),
        "An existing custom mount already refers to {folder}. Review the Rojo layout."
    );
    if existing {
        return Ok(input.into());
    }
    ensure!(
        realm != "dev-dependencies",
        "Development packages require an existing compatible DevPackages mount."
    );
    document["tree"][parent][key] = serde_json::json!({"$path":folder});
    Ok(format!("{}\n", serde_json::to_string_pretty(&document)?))
}

pub(super) fn input_state(project: &Path, key: &str) -> Result<FileState> {
    if key == CI {
        for parent in [".github", ".github/workflows"] {
            if identity(&project.join(parent), true)?.is_none() {
                return Ok(FileState {
                    id: None,
                    content: None,
                });
            }
        }
    }
    file_state(&project.join(key), false)
}

fn validate_restore(input: &str, manifest: &toml::Value, separate_tests: bool) -> Result<()> {
    for realm in ["dependencies", "dev-dependencies", "server-dependencies"] {
        if realm == "dev-dependencies" && separate_tests {
            // A production tree may omit the test packages entirely. A
            // nonstandard mount still needs manual review.
            let mut paths = BTreeSet::new();
            mounts(&project_document(input)?, &mut paths)?;
            if !paths
                .iter()
                .filter_map(|path| path.components().next())
                .any(|part| {
                    part.as_os_str()
                        .to_string_lossy()
                        .trim_end_matches([' ', '.'])
                        .eq_ignore_ascii_case("DevPackages")
                })
            {
                continue;
            }
        }
        if let Some(table) = manifest.get(realm) {
            for alias in table
                .as_table()
                .context("Expected dependency table")?
                .keys()
            {
                ensure!(
                    mount(input, realm, alias)? == input,
                    "Missing Rojo mount for {realm}. Resolve it before restoring files."
                );
            }
        }
    }
    Ok(())
}

fn matching_newlines(current: &str, rendered: String) -> String {
    if current.contains("\r\n") {
        rendered.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        rendered
    }
}

pub(super) fn plan(
    s: &Selection,
    config: &toml::Value,
    updated_manifest: &str,
    files: &mut BTreeMap<String, FileState>,
    review: &mut Plan,
) -> Result<BTreeMap<String, String>> {
    let Local::Package {
        package: Some(name),
        realm,
        ..
    } = &s.local
    else {
        anyhow::bail!("Expected a Wally package.");
    };
    let registry = config
        .get("package")
        .and_then(|v| v.get("registry"))
        .and_then(toml::Value::as_str)
        .context("Missing Wally registry.")?
        .trim_end_matches('/');
    ensure!(
        registry
            .strip_suffix(".git")
            .unwrap_or(registry)
            .eq_ignore_ascii_case(rproj_core::updates::OFFICIAL_REGISTRY),
        "Choose a project using the public Wally registry."
    );
    let mut edits = BTreeMap::new();
    let mut read = |key: &str| -> Result<Option<String>> {
        let path = s.project.join(key);
        let state = input_state(&s.project, key)?;
        if state.id.is_none() {
            files.insert(key.to_owned(), state);
            return Ok(None);
        }
        let value = text(&path)?;
        ensure!(
            state.content == Some(blake3::hash(value.as_bytes()).to_string()),
            "{key} changed during review."
        );
        files.insert(key.to_owned(), state);
        Ok(Some(value))
    };
    let original = read("rproj.toml")?.context("Missing rproj.toml")?;
    let manifest = toml::from_str(updated_manifest)?;
    let saved = project_record(&original)?;
    manage::check_required(s, &saved)?;
    let (updated, project) = match s.intent {
        Intent::Install => record(&original, name)?,
        Intent::Remove => manage::forget(&original, name, &manifest, saved)?,
        _ => (original.clone(), saved),
    };
    if updated != original {
        review.changes.push(if s.intent == Intent::Remove {
            format!("Remove the saved {name} selection from rproj.toml.")
        } else {
            format!("Record {name} in rproj.toml.")
        });
        edits.insert("rproj.toml".into(), updated);
    }
    for key in [ROJO, "jest.project.json"] {
        if key != ROJO && project.test_runner() != Some(crate::graph::TestRunner::JestRoblox) {
            continue;
        }
        let Some(current) = read(key)? else {
            anyhow::bail!("Missing active Rojo project {key}.");
        };
        if s.intent == Intent::Remove {
            continue;
        }
        if matches!(s.intent, Intent::Restore | Intent::Pin) {
            let separate_tests =
                key == ROJO && project.test_runner() == Some(crate::graph::TestRunner::JestRoblox);
            validate_restore(&current, &manifest, separate_tests)
                .with_context(|| format!("Check package mounts in {key}"))?;
            continue;
        }
        let next = mount(&current, realm, s.local.alias())?;
        if next != current {
            ensure!(
                s.intent == Intent::Install,
                "Resolve the missing Rojo mount in {key} first."
            );
            ensure!(
                !project.dropped.iter().any(|v| v == key),
                "{key} is excluded from automatic changes."
            );
            review
                .changes
                .push(format!("Add the {realm} mount in {key}."));
            edits.insert(key.into(), matching_newlines(&current, next));
        }
    }
    if matches!(s.intent, Intent::Install | Intent::Remove)
        && !project.dropped.iter().any(|key| key == CI)
        && let Some(current) = read(CI)?
    {
        let render = |manifest| {
            crate::catalog::quality_checks::project_ci(&project, manifest)
                .map(|workflow| matching_newlines(&current, workflow))
        };
        let next = render(&manifest)?;
        let previous = crate::catalog::quality_checks::previous_project_ci(&project, config)?;
        if current != next
            && (current == render(config)? || current == matching_newlines(&current, previous))
        {
            review.changes.push(format!(
                "Update the package directories for type generation in {CI}."
            ));
            edits.insert(CI.into(), next);
        } else if current != next {
            review.changes.push(format!(
                "Preserve custom {CI}. Check package types manually."
            ));
        }
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_rewrite_rejects_duplicate_members_and_preserves_crlf() {
        assert!(project_document(r#"{"tree":{"x":{}, "\u0078":{}}}"#).is_err());
        assert!(project_document(r#"{"tree":{"a:b":[{"x":"x\":y"}]}}"#).is_ok());
        assert_eq!(matching_newlines("a\r\n", "a\nb\n".into()), "a\r\nb\r\n");
    }

    #[test]
    fn project_record_preserves_comments_and_registry_only_choices() {
        let input = "mode = 'expert'\npackages = [\n # keep\n 'vide',\n]\nextra = 10\n";
        let (after, graph) = record(input, "evaera/promise").unwrap();
        assert_eq!(graph.packages, ["promise", "vide"]);
        assert_eq!(after, input.replacen('[', "[\"promise\", ", 1));
        assert_eq!(record(input, "sample/unknown").unwrap().0, input);
        assert!(record("package_workflow='none'", "evaera/promise").is_err());
        assert!(record(input, "roblox/jest").is_err());
    }

    #[test]
    fn restore_checks_server_placement_even_from_a_shared_row() {
        let manifest = toml::from_str("[dependencies]\nShared = 'test/shared@1'\n[server-dependencies]\nPrivate = 'test/private@1'").unwrap();
        let unsafe_layout = r#"{"tree":{"$className":"DataModel","ReplicatedStorage":{"packages":{"$path":"Packages"},"other":{"$path":"ServerPackages"}}}}"#;
        assert!(validate_restore(unsafe_layout, &manifest, true).is_err());
        let safe = mount(
            &unsafe_layout.replace(r#","other":{"$path":"ServerPackages"}"#, ""),
            "server-dependencies",
            "Private",
        )
        .unwrap();
        validate_restore(&safe, &manifest, false).unwrap();
        let dev = toml::from_str("[dev-dependencies]\nTests='example/tests@1'").unwrap();
        validate_restore(&safe, &dev, true).unwrap();
        assert!(validate_restore(&safe, &dev, false).is_err());
        assert!(
            validate_restore(
                &unsafe_layout.replace("ServerPackages", "DevPackages"),
                &dev,
                true
            )
            .is_err()
        );
    }

    #[test]
    fn server_mount_is_additive_and_development_is_never_auto_mounted() {
        let optional = "{\r\n\"tree\":{\"ReplicatedStorage\":{\"devPackages\":{\"$path\":{\"optional\":\"DevPackages\"}}}}\n}";
        assert_eq!(
            mount(optional, "dev-dependencies", "Async").unwrap(),
            optional
        );
        let input = r#"{"tree":{"$className":"DataModel","ServerScriptService":{"custom":{}}}}"#;
        assert!(
            mount(
                &input.replace("DataModel", "Folder"),
                "server-dependencies",
                "Async"
            )
            .is_err()
        );
        assert!(mount(input, "dev-dependencies", "Async").is_err());
        let updated = mount(input, "server-dependencies", "Async").unwrap();
        let tree: Value = serde_json::from_str(&updated).unwrap();
        assert_eq!(
            tree["tree"]["ServerScriptService"]["serverPackages"]["$path"],
            "ServerPackages"
        );
        assert!(tree["tree"]["ServerScriptService"]["custom"].is_object());
        assert_eq!(
            mount(&updated, "server-dependencies", "Async").unwrap(),
            updated
        );
        let mut conflict = tree.clone();
        conflict["tree"]["ServerScriptService"]["serverPackages"]["async"] = serde_json::json!({});
        assert!(mount(&conflict.to_string(), "server-dependencies", "Async").is_err());
        let mut duplicate = tree.clone();
        duplicate["tree"]["ReplicatedStorage"] = serde_json::json!({
            "public": {"$path": {"optional": "serverPACKAGES/"}}
        });
        assert!(mount(&duplicate.to_string(), "server-dependencies", "Async").is_err());
        assert!(
            mount(
                &updated.replace("ServerPackages", "other"),
                "server-dependencies",
                "Async"
            )
            .is_err()
        );
    }
}
