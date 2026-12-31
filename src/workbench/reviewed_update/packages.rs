use super::*;
mod install;
mod manage;
use crate::steps::wally;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Component,
};
pub(super) const DIRS: [&str; 3] = ["Packages", "ServerPackages", "DevPackages"];

fn mount_path(mount: &Value) -> Option<&str> {
    mount
        .as_str()
        .or_else(|| mount.get("optional").and_then(Value::as_str))
}

fn mounts(value: &Value, dest: &mut BTreeSet<PathBuf>) -> Result<()> {
    if let Value::Object(fields) = value {
        if let Some(mount) = fields.get("$path") {
            let raw =
                mount_path(mount).context("Unsupported Rojo mount; review the project manually")?;
            let rel = Path::new(raw);
            ensure!(
                !rel.as_os_str().is_empty()
                    && rel.components().all(|c| matches!(c, Component::Normal(_))),
                "External or ambiguous Rojo mount: {raw}"
            );
            dest.insert(rel.to_owned());
        }
        for (key, child) in fields {
            if !key.starts_with('$') {
                mounts(child, dest)?;
            }
        }
    }
    Ok(())
}

pub(super) fn source_tree(project: &Path, with_jest: bool) -> Result<Tree> {
    let mut entries = Tree::new();
    let mut paths = BTreeSet::new();
    for name in ["default.project.json", "jest.project.json"]
        .into_iter()
        .take(if with_jest { 2 } else { 1 })
    {
        let config = text(&project.join(name))?;
        let json = install::project_document(&config)
            .context("Cannot safely stage this Rojo project description")?;
        mounts(json.get("tree").context("Missing Rojo tree")?, &mut paths)?;
    }
    for rel in paths {
        let normalized = rel.to_string_lossy().replace('\\', "/");
        ensure!(
            ![
                "wally.toml",
                "wally.lock",
                "sourcemap.json",
                "rproj.toml",
                ".github/workflows/ci.yml"
            ]
            .iter()
            .any(|name| normalized.eq_ignore_ascii_case(name)),
            "Rojo mounts {normalized} as source. Resolve this overlap before changing packages."
        );
        if rel.components().next().is_some_and(|part| {
            DIRS.iter().any(|name| {
                part.as_os_str()
                    .to_string_lossy()
                    .trim_end_matches([' ', '.'])
                    .eq_ignore_ascii_case(name)
            })
        }) {
            continue;
        }
        for ancestor in rel
            .ancestors()
            .skip(1)
            .filter(|p| !p.as_os_str().is_empty())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            identity(&project.join(ancestor), true)?;
        }
        for (p, e) in tree(project, &rel)? {
            ensure!(
                !p.to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(".project.json"),
                "Nested Rojo project {} needs manual review",
                p.display()
            );
            entries.insert(p, e);
        }
    }
    entries.insert(
        "default.project.json".into(),
        file_state(&project.join("default.project.json"), false)?,
    );
    if identity(&project.join("rokit.toml"), false)?.is_some() {
        entries.insert(
            "rokit.toml".into(),
            file_state(&project.join("rokit.toml"), false)?,
        );
    }
    Ok(entries)
}

fn packages(project: &Path) -> Result<Tree> {
    let mut result = Tree::new();
    for name in DIRS {
        result.extend(tree(project, Path::new(name))?);
    }
    Ok(result)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    registry: String,
    package: Vec<Node>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    checksum: Option<String>,
    name: String,
    version: String,
    #[serde(default)]
    dependencies: Vec<(String, String)>,
}

fn graph(lock: &str, root: &toml::Value) -> Result<(BTreeMap<String, String>, BTreeSet<String>)> {
    let package = root.get("package").context("Missing package table")?;
    let name = package
        .get("name")
        .and_then(toml::Value::as_str)
        .context("Missing package name")?;
    let version = package
        .get("version")
        .and_then(toml::Value::as_str)
        .context("Missing package version")?;
    let entries: Lock = toml::from_str(lock)?;
    let mut direct = None;
    let mut graph = BTreeSet::from([format!("registry = {}", entries.registry)]);
    for node in entries.package {
        let id = format!("{}@{}", node.name, node.version);
        graph.insert(id.clone());
        if let Some(sum) = node.checksum {
            graph.insert(format!("{id} checksum = {sum}"));
        }
        for (alias, dependency) in &node.dependencies {
            graph.insert(format!("{id} / {alias} → {dependency}"));
        }
        if node.name == name && node.version == version {
            ensure!(direct.is_none(), "Ambiguous root lock entry");
            let mut edges = BTreeMap::new();
            for (alias, dep) in node.dependencies {
                ensure!(
                    edges.insert(alias, dep).is_none(),
                    "Ambiguous direct alias in lock"
                );
            }
            direct = Some(edges);
        }
    }
    Ok((
        direct.context("Missing project entry in wally.lock")?,
        graph,
    ))
}

pub(super) struct PackageStage {
    owner: String,
    folder: tempfile::TempDir,
    source: Tree,
    installed: Tree,
    files: BTreeMap<String, FileState>,
    edits: BTreeMap<String, String>,
}
impl PackageStage {
    pub(super) fn prepare(s: &Selection, pending: &mut Plan, programs: &Programs) -> Result<Self> {
        let project = &s.project;
        let Local::Package {
            realm,
            alias,
            package: Some(package),
            declaration,
            ..
        } = &s.local
        else {
            anyhow::bail!("Expected a resolved package");
        };
        let mut files = ["wally.toml", "wally.lock", "sourcemap.json"]
            .into_iter()
            .map(|n| Ok((n.to_string(), file_state(&project.join(n), false)?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        let installed = packages(project)?;
        let manifest = text(&project.join("wally.toml"))?;
        let config: toml::Value = toml::from_str(&manifest)?;
        let adding = s.intent == Intent::Install;
        let removing = s.intent == Intent::Remove;
        let restoring = s.intent == Intent::Restore;
        let empty = ["dependencies", "server-dependencies", "dev-dependencies"]
            .iter()
            .all(|section| {
                config
                    .get(*section)
                    .is_none_or(|v| v.as_table().is_some_and(toml::Table::is_empty))
            });
        let first_install = adding && empty && files["wally.lock"].id.is_none();
        let lock = if first_install {
            String::new()
        } else {
            let current = text(&project.join("wally.lock"))?;
            graph(&current, &config).context("Cannot verify the existing wally.lock")?;
            current
        };
        let folder = tempfile::tempdir()?;
        let exact = if restoring {
            manifest.clone()
        } else if removing {
            edit(&manifest, realm, alias, declaration, "")?
        } else if adding {
            wally::add_declaration(&manifest, realm, alias, &s.declaration()?)?
        } else {
            edit(
                &manifest,
                realm,
                alias,
                declaration,
                &format!("{package}@={}", s.version),
            )?
        };
        let reviewed = if s.intent != Intent::Update {
            exact.clone()
        } else {
            edit(&manifest, realm, alias, declaration, &s.declaration()?)?
        };
        let edits = if s.intent != Intent::Update {
            install::plan(s, &config, &reviewed, &mut files, pending)?
        } else {
            manage::protect_update(s, &mut files)?;
            BTreeMap::new()
        };
        let source = source_tree(project, files.contains_key("jest.project.json"))?;
        for (name, value) in edits
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .chain([("wally.toml", &reviewed)])
        {
            ensure!(
                value.len() as u64 <= rproj_core::creation::protocol::IPC_LIMIT,
                "The proposed {name} exceeds the review size limit."
            );
        }
        for path in source.keys() {
            let mounted = path.to_string_lossy().replace('\\', "/");
            for name in ["wally.toml", "wally.lock", "sourcemap.json"]
                .into_iter()
                .chain(edits.keys().map(String::as_str))
            {
                ensure!(
                    name == "default.project.json" || !mounted.eq_ignore_ascii_case(name),
                    "Rojo mounts {name} as source. Resolve this overlap before changing packages."
                );
            }
        }
        let install = |name: &str, decl: &str, lock: &str| -> Result<(PathBuf, Option<String>)> {
            let dir = folder.path().join(name);
            fs::create_dir(&dir)?;
            copy_tree(project, &dir, &source)?;
            fs::write(dir.join("wally.toml"), decl)?;
            if !lock.is_empty() {
                fs::write(dir.join("wally.lock"), lock)?;
            }
            if name != "old"
                && let Some(rojo) = edits.get("default.project.json")
            {
                fs::write(dir.join("default.project.json"), rojo)?;
            }
            programs.run("wally", &dir, &["install"])?;
            let verify_placement = || -> Result<()> {
                if adding && name != "old" && realm == "server-dependencies" {
                    install::verify_server(&dir, alias)?;
                }
                if restoring
                    && let Some(server) = config
                        .get("server-dependencies")
                        .and_then(toml::Value::as_table)
                {
                    for alias in server.keys() {
                        install::verify_server(&dir, alias)?;
                    }
                }
                Ok(())
            };
            wally::ensure_sync_mounts(&dir, "default.project.json")?;
            programs.run(
                "rojo",
                &dir,
                &[
                    "sourcemap",
                    "default.project.json",
                    "--output",
                    "sourcemap.json",
                ],
            )?;
            verify_placement()?;
            // Older reviews wrote the production map even for Jest projects.
            let production_map = file_state(&dir.join("sourcemap.json"), false)?.content;
            // As in Watch, retype against the active test tree. Production
            // need not expose the development packages to clients.
            let jest = "jest.project.json";
            if let Some(expected) = files.get(jest) {
                let original = text(&project.join(jest))?;
                ensure!(
                    expected.content == Some(blake3::hash(original.as_bytes()).to_string()),
                    "Jest project changed during staging"
                );
                let proposed = if name == "old" {
                    &original
                } else {
                    edits.get(jest).unwrap_or(&original)
                };
                fs::write(dir.join(jest), proposed)?;
                wally::ensure_sync_mounts(&dir, jest)?;
                programs
                    .run(
                        "rojo",
                        &dir,
                        &["sourcemap", jest, "--output", "sourcemap.json"],
                    )
                    .context("Rojo could not validate jest.project.json")?;
                verify_placement()?;
            }
            let mut args = vec!["-s", "sourcemap.json"];
            // Rojo requires even empty mounts. Only populated Wally trees
            // have generated links to retype.
            args.extend(
                DIRS.into_iter()
                    .filter(|d| dir.join(d).join("_Index").is_dir()),
            );
            if args.len() > 2 {
                programs.run("wally-package-types", &dir, &args)?;
            }
            Ok((dir, production_map))
        };
        let (baseline, production_map) = install("old", &manifest, &lock)?;
        let lock = if first_install {
            text(&baseline.join("wally.lock"))?
        } else {
            lock
        };
        ensure!(
            graph(&text(&baseline.join("wally.lock"))?, &config)? == graph(&lock, &config)?,
            "Current Wally lock cannot be reproduced"
        );
        let old = packages(&baseline)?;
        for p in old.keys() {
            if restoring && !installed.contains_key(p) {
                pending.changes.push(format!("Restore {}", p.display()));
                continue;
            }
            // An empty mount alone has no generated code to restore.
            if !installed.contains_key(p) && p.components().count() > 1 {
                pending.blockers.push(format!(
                    "Missing path in installed directory. Restore files first: {}",
                    p.display()
                ));
            }
        }
        for (p, e) in &installed {
            if old.get(p).is_none_or(|other| other.content != e.content) {
                pending
                    .blockers
                    .push(format!("Preserve local path {}", p.display()));
            }
        }
        if files["sourcemap.json"].id.is_some()
            && file_state(&baseline.join("sourcemap.json"), false)?.content
                != files["sourcemap.json"].content
        {
            if files.contains_key("jest.project.json")
                && production_map == files["sourcemap.json"].content
            {
                pending.changes.push("Refresh the generated production sourcemap.json using jest.project.json, as in Watch.".into());
            } else {
                pending.blockers.push("sourcemap.json differs from the generated baseline; preserve or resolve it before Apply".into());
            }
        }
        if restoring {
            if files["sourcemap.json"].id.is_none() {
                pending.changes.push("Restore sourcemap.json.".into());
            }
            ensure!(
                !pending.changes.is_empty() || !pending.blockers.is_empty(),
                "No generated files are missing."
            );
        }
        let (candidate, _) = install("selected", &exact, &lock)?;
        let new_lock = text(&candidate.join("wally.lock"))?;
        let (replay, _) = install("reviewed", &reviewed, &new_lock)?;
        let new = packages(&candidate)?;
        let replayed = packages(&replay)?;
        let proof = rproj_core::updates::inventory(&replay)?;
        manage::verify_packages(s, &proof.entries)?;
        ensure!(
            text(&replay.join("wally.lock"))? == new_lock && contents(&new) == contents(&replayed),
            "Cannot reproduce the selected lock and generated package files"
        );
        let (before, old_graph) = graph(&lock, &config)?;
        let (after, new_graph) = graph(&new_lock, &config)?;
        let mut realms = BTreeMap::new();
        for section in ["dependencies", "server-dependencies", "dev-dependencies"] {
            if let Some(table) = config.get(section) {
                for key in table
                    .as_table()
                    .context("Expected dependency table")?
                    .keys()
                {
                    ensure!(
                        realms.insert(key.clone(), section).is_none(),
                        "Ambiguous direct alias {key} across realms"
                    );
                }
            }
        }
        ensure!(
            realms.keys().eq(before.keys())
                && realms
                    .keys()
                    .filter(|key| !removing || *key != alias)
                    .eq(after.keys().filter(|key| !adding || *key != alias)),
            "Direct declarations do not match the lockfile root"
        );
        if removing {
            ensure!(
                !after.contains_key(alias),
                "Resolver retained the removed alias."
            );
        } else {
            ensure!(
                after.get(alias) == Some(&format!("{package}@{}", s.version)),
                "Resolver did not install the selected version"
            );
        }
        if restoring {
            ensure!(
                old_graph == new_graph && contents(&old) == contents(&new),
                "Restore would change the locked graph or generated baseline."
            );
            // Wally can normalize comments or ordering. Preserve the original lock bytes.
            fs::write(replay.join("wally.lock"), &lock)?;
        }
        for key in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
            if key != alias && before.get(key) != after.get(key) {
                pending.blockers.push(format!(
                    "Other direct alias {}.{key}: {:?} → {:?}",
                    realms[key],
                    before.get(key),
                    after.get(key)
                ));
            }
        }
        if s.downgrade() {
            pending.changes.insert(
                0,
                format!(
                    "Downgrade {alias} to {}. Check callers for incompatible changes.",
                    s.version
                ),
            );
        }
        let summary = if restoring {
            "Keep every declaration and the original wally.lock. Rebuild missing files across this project.".into()
        } else if removing {
            for entry in new_graph
                .iter()
                .filter(|v| v.starts_with(&format!("{package}@")) && !v.contains(' '))
            {
                pending.changes.push(format!(
                    "Keep {entry} because another dependency still requires it."
                ));
            }
            format!(
                "Remove [{realm}] {alias} = \"{declaration}\". Check source that requires this alias."
            )
        } else if adding {
            format!(
                "Add {alias} = \"{}\" to wally.toml [{realm}].",
                s.declaration()?
            )
        } else {
            format!(
                "wally.toml [{realm}] {alias}: {declaration} → {}",
                s.declaration()?
            )
        };
        pending.changes.push(summary);
        pending.changes.extend(
            old_graph
                .difference(&new_graph)
                .map(|v| format!("wally.lock − {v}")),
        );
        pending.changes.extend(
            new_graph
                .difference(&old_graph)
                .map(|v| format!("wally.lock + {v}")),
        );
        pending.changes.push("Rebuild installed package directories, typed links and sourcemap.json; preparation downloads public packages.".into());
        pending.inputs = digest(&(&pending.inputs, &source, &installed, &files))?;
        pending.outputs = digest(&(
            &edits,
            reviewed,
            if restoring { &lock } else { &new_lock },
            contents(&replayed),
            file_state(&replay.join("sourcemap.json"), false)?.content,
        ))?;
        Ok(Self {
            owner: identity(project, true)?.context("Missing project")?,
            folder,
            source,
            installed,
            files,
            edits,
        })
    }
    fn verify_inputs(&self, project: &Path, expected: &BTreeMap<String, FileState>) -> Result<()> {
        ensure!(
            identity(project, true)?.as_ref() == Some(&self.owner),
            "Project directory changed; prepare again"
        );
        let mut source = self.source.clone();
        if let Some(rojo) = expected.get("default.project.json") {
            source.insert("default.project.json".into(), rojo.clone());
        }
        ensure!(
            source_tree(project, expected.contains_key("jest.project.json"))? == source,
            "Local source changed; prepare again"
        );
        for (name, state) in expected {
            ensure!(
                install::input_state(project, name)? == *state,
                "{name} changed; check for updates again"
            );
        }
        Ok(())
    }

    pub(super) fn apply(&self, s: &Selection) -> Result<()> {
        let project = &s.project;
        let replay = self.folder.path().join("reviewed");
        self.verify_inputs(project, &self.files)?;
        let prepared = packages(&replay)?;
        let staging = tempfile::Builder::new()
            .prefix(".rproj-update-")
            .tempdir_in(project)?;
        copy_tree(&replay, staging.path(), &prepared)?;
        self.verify_inputs(project, &self.files)?;
        ensure!(
            packages(project)? == self.installed,
            "Local packages changed; prepare again"
        );
        let targets = ["wally.toml", "sourcemap.json", "wally.lock"]
            .into_iter()
            .chain(self.edits.keys().map(String::as_str))
            .collect::<Vec<_>>();
        #[cfg(windows)]
        let _guards = targets
            .iter()
            .copied()
            .filter(|name| self.files[*name].id.is_some())
            .map(|name| guard_original(&project.join(name), &self.files[name]))
            .collect::<Result<Vec<_>>>()?;
        // A crash leaves the operation directory and its original files together.
        // Retain which managed paths existed before the first replacement.
        write_atomic(&staging.path().join("originals.json"), &self.files)?;
        let applied = (|| -> Result<()> {
            let mut expected_files = self.files.clone();
            for name in DIRS {
                let path = project.join(name);
                let original = tree(project, Path::new(name))?;
                let expected: Tree = self
                    .installed
                    .iter()
                    .filter(|(p, _)| p.starts_with(name))
                    .map(|(p, s)| (p.clone(), s.clone()))
                    .collect();
                ensure!(
                    original == expected,
                    "{name} changed; inspect partial effects"
                );
                if !original.is_empty() {
                    let backup = staging.path().join(format!("previous-{name}"));
                    fs::rename(&path, &backup)?;
                    // Check the moved directory before it can be discarded. Keep it on any mismatch.
                    let verified = tree(&backup, Path::new("")).and_then(|items| {
                        let moved: Tree = items
                            .into_iter()
                            .map(|(p, s)| {
                                (
                                    if p.as_os_str().is_empty() {
                                        PathBuf::from(name)
                                    } else {
                                        Path::new(name).join(p)
                                    },
                                    s,
                                )
                            })
                            .collect();
                        ensure!(moved == original, "Directory changed during replacement");
                        Ok(())
                    });
                    verified?;
                }
                if staging.path().join(name).is_dir() {
                    move_exclusive(&staging.path().join(name), &path)?;
                }
            }
            for &name in &targets {
                let bytes = if let Some(edit) = self.edits.get(name) {
                    edit.as_bytes().to_vec()
                } else {
                    fs::read(replay.join(name))?
                };
                if self.files[name].content != Some(blake3::hash(&bytes).to_string()) {
                    ensure!(
                        install::input_state(project, name)? == self.files[name],
                        "{name} changed during Apply"
                    );
                    let backup = staging.path().join("previous-files").join(name);
                    replace_preserving(&project.join(name), &bytes, &self.files[name], &backup)?;
                    let written = install::input_state(project, name)?;
                    ensure!(
                        written.content == Some(blake3::hash(&bytes).to_string()),
                        "{name} changed after writing"
                    );
                    expected_files.insert(name.to_owned(), written);
                }
                ensure!(
                    fs::read(project.join(name))? == bytes,
                    "{name} did not match the review"
                );
            }
            ensure!(
                contents(&packages(project)?) == contents(&prepared),
                "Installed package tree differs from review"
            );
            self.verify_inputs(project, &expected_files)?;
            manage::verify_packages(s, &rproj_core::updates::inventory(project)?.entries)?;
            for &name in &targets {
                if self.files[name] != expected_files[name] {
                    let backup = staging.path().join("previous-files").join(name);
                    ensure!(
                        file_state(&backup, false)? == self.files[name],
                        "Displaced {name} changed. Inspect the recovery files."
                    );
                }
            }
            Ok(())
        })();
        if let Err(error) = applied {
            let recovery = staging.keep();
            #[cfg(windows)]
            for name in DIRS {
                let previous = recovery.join(format!("previous-{name}"));
                let original = project.join(name);
                if matches!(fs::symlink_metadata(&original),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                    && previous.is_dir()
                {
                    let _ = move_exclusive(&previous, &original);
                }
            }
            return Err(error).with_context(|| {
                format!(
                    "Partial update. Retained recovery files at {}",
                    recovery.display()
                )
            });
        }
        Ok(())
    }
}
