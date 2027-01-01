//! Read-only Studio plugin evidence shared by Desktop and direct commands.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::tool_catalog::{PLUGINS, ToolEntry, ToolKind};

#[cfg(test)]
mod tests;

#[derive(Debug, Deserialize, Serialize)]
pub struct Inventory {
    pub checked: bool,
    pub folder: Folder,
    pub entries: Vec<Entry>,
}

impl Inventory {
    /// Keep the catalog and as many complete rows as fit. The direct CLI
    /// stays unbounded so the remaining files can still be inspected.
    pub fn limit_for_worker(&mut self) -> serde_json::Result<()> {
        // Reserve space for the fixed outer fields, separators and brackets.
        let mut remaining = crate::operations::QUERY_LIMIT - 256;
        let mut row = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            row.clear();
            serde_json::to_writer(&mut row, entry)?;
            let Some(left) = remaining.checked_sub(row.len() + 1) else {
                self.entries.truncate(index);
                self.folder = Folder::Truncated;
                break;
            };
            remaining = left;
        }
        Ok(())
    }

    pub fn summary(&self) -> String {
        let scan =
            if self.folder == Folder::Scanned && self.entries.iter().all(|e| e.file.is_none()) {
                "No local plugin files found."
            } else {
                self.folder.message()
            };
        let releases = if !self.checked {
            "Offline inventory."
        } else if self.entries.iter().any(|entry| entry.note.is_some()) {
            "Some release evidence is unavailable. See entry details."
        } else {
            "Checked recent releases."
        };
        format!("{scan} {releases}")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Folder {
    Scanned,
    Missing,
    Unreadable,
    Incomplete,
    Truncated,
    Nonlocal,
}

impl Folder {
    pub fn message(self) -> &'static str {
        match self {
            Self::Scanned => "Local scan complete.",
            Self::Missing => "The Studio Plugins folder does not exist.",
            Self::Unreadable => {
                "Cannot read the Studio Plugins folder. Check its location and permissions."
            }
            Self::Incomplete => {
                "Some entries could not be read. The local inventory is incomplete."
            }
            Self::Truncated => {
                "Desktop inventory truncated. Run \"rproj plugins list\" for the full scan."
            }
            Self::Nonlocal => {
                "Cannot scan a remote or linked Studio Plugins folder. Check the local folder location."
            }
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub file: Option<String>,
    pub evidence: Evidence,
    pub version: Option<String>,
    pub latest: Option<String>,
    pub note: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Evidence {
    Verified,
    Filename,
    Unverified,
    Unidentified,
    Ambiguous,
    Unreadable,
    Manual,
    Catalog,
}

impl Evidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified file",
            Self::Filename => "Filename only",
            Self::Unverified => "Unverified",
            Self::Unidentified => "Unidentified",
            Self::Ambiguous => "Ambiguous",
            Self::Unreadable => "Unreadable",
            Self::Manual => "Manual",
            Self::Catalog => "Catalog only",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Verified => {
                "The file matches a published release checksum. Studio loading is unconfirmed."
            }
            Self::Filename => {
                "The filename suggests a match. Check for updates to compare release checksums."
            }
            Self::Unverified => {
                "No published checksum confirmed this file. Its installed version is unknown."
            }
            Self::Unidentified => "Local file without a confirmed catalog match.",
            Self::Ambiguous => "Multiple files or releases could match. No version was assigned.",
            Self::Unreadable => "This file could not be checked safely.",
            Self::Manual => {
                "Check installation in Studio. Creator Store guidance cannot verify it."
            }
            Self::Catalog => {
                "No matching local file was identified. Check Studio for other installations."
            }
        }
    }
}

impl Entry {
    pub fn management(&self) -> &'static str {
        if self.file.is_some() {
            "Unmanaged"
        } else {
            "None"
        }
    }
}

/// Input observations never travel to a release provider.
pub struct LocalFile {
    pub name: String,
    pub sha256: Option<String>,
    pub unreadable: bool,
}

pub fn plugin_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        ["rbxm", "rbxmx", "lua", "luau"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    })
}

#[derive(Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<Asset>,
}

#[derive(Deserialize)]
pub struct Asset {
    pub name: String,
    pub digest: Option<String>,
}

pub struct Releases {
    pub latest: Release,
    /// Keep a successful latest observation even when history is unavailable.
    pub recent: Result<Vec<Release>, String>,
}

struct Candidate {
    file: LocalFile,
    keys: Vec<&'static str>,
    tags: Vec<String>,
    conflict: bool,
}

fn name_matches(tool: &ToolEntry, file: &str) -> bool {
    let names: &[&str] = match tool.key {
        "rojo-plugin" => &["RojoManagedPlugin.rbxm", "Rojo.rbxm"],
        "jest-roblox-plugin" => &["JestRobloxRunner.rbxm"],
        "hoarcekat" => &["Hoarcekat.rbxm"],
        "luau-lsp-plugin" => &["Luau.rbxm"],
        "ui-labs" => &["Plugin.rbxm"],
        _ => &[],
    };
    names.iter().any(|name| file.eq_ignore_ascii_case(name))
}

fn display_name(tool: &ToolEntry) -> &'static str {
    match tool.key {
        "rojo-plugin" => "Rojo",
        "jest-roblox-plugin" => "Jest Roblox",
        "hoarcekat" => "Hoarcekat",
        "luau-lsp-plugin" => "Luau LSP",
        "ui-labs" => "UI Labs",
        "scribe-studio" => "Scribe Studio",
        "resurface" => "Resurface",
        key => key,
    }
}

fn valid_tag(tag: &str) -> bool {
    !tag.trim().is_empty() && tag.len() <= 128 && !tag.contains(char::is_control)
}

fn valid_digest(asset: &Asset) -> Option<&str> {
    let hex = asset.digest.as_deref()?.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

fn plugin_assets<'a>(tool: &ToolEntry, release: &'a Release) -> impl Iterator<Item = &'a Asset> {
    let suffix = match tool.kind {
        ToolKind::StudioPlugin { asset_suffix, .. } => asset_suffix,
        ToolKind::StudioPluginViaCli { .. } => ".rbxm",
        _ => unreachable!("only release-backed Studio plugins are checked"),
    };
    release.assets.iter().filter(move |asset| {
        asset
            .name
            .get(asset.name.len().saturating_sub(suffix.len())..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
    })
}

/// A release with multiple plugin assets does not tell us which is the
/// catalog plugin. Only unambiguous single-file releases can prove a version.
fn observe(
    tool: &'static ToolEntry,
    releases: &Releases,
    files: &mut [Candidate],
    entry: &mut Entry,
) {
    // The latest record usually occurs in both responses. Don't combine two
    // different assets if that release changed between the requests.
    let mut observations = BTreeMap::new();
    let mut changed = false;
    let mut multiple = false;
    let records = || std::iter::once(&releases.latest).chain(releases.recent.iter().flatten());
    for release in records() {
        let assets: Vec<_> = plugin_assets(tool, release)
            .map(|a| (a.name.as_str(), valid_digest(a)))
            .collect();
        let observation = (release.draft, release.prerelease, assets);
        changed |= observations
            .get(&release.tag_name)
            .is_some_and(|prev| prev != &observation);
        observations.insert(&release.tag_name, observation);
    }
    // Keep every plausible source even when this provider cannot prove a
    // version. Otherwise another provider could win a checksum collision.
    let valid_latest = !releases.latest.draft
        && !releases.latest.prerelease
        && valid_tag(&releases.latest.tag_name);
    let complete = valid_latest && !changed && releases.recent.is_ok();
    for release in records() {
        if release.draft {
            continue;
        }
        let ambiguous = plugin_assets(tool, release).nth(1).is_some();
        multiple |= ambiguous;
        // A public prerelease can contradict a stable match, but can never
        // establish a version on its own.
        let eligible =
            complete && !ambiguous && !release.prerelease && valid_tag(&release.tag_name);
        for asset in plugin_assets(tool, release) {
            let digest = valid_digest(asset);
            for candidate in &mut *files {
                let matched = digest
                    .zip(candidate.file.sha256.as_deref())
                    .is_some_and(|(digest, local)| digest.eq_ignore_ascii_case(local));
                if (matched
                    || (!release.prerelease
                        && candidate.file.name.eq_ignore_ascii_case(&asset.name)))
                    && !candidate.keys.contains(&tool.key)
                {
                    candidate.keys.push(tool.key);
                }
                if matched && !eligible {
                    candidate.conflict = true;
                } else if matched && !candidate.tags.contains(&release.tag_name) {
                    candidate.tags.push(release.tag_name.clone());
                }
            }
        }
    }
    if changed {
        entry.note = Some("Release metadata changed during the check. Check again.".into());
    } else if !valid_latest {
        entry.note = Some("Invalid latest release metadata.".into());
    } else {
        entry.latest = Some(releases.latest.tag_name.clone());
        if let Err(message) = &releases.recent {
            entry.note = Some(format!("Release history unavailable. {message}"));
        } else if !plugin_assets(tool, &releases.latest).any(|asset| valid_digest(asset).is_some())
        {
            entry.note = Some(
                "No usable plugin checksum for the latest release. Check the release manually."
                    .into(),
            );
        } else if multiple {
            entry.note = Some(
                "A release contains multiple plugin files. Check the release manually.".into(),
            );
        }
    }
}

/// Only fixed catalog repositories are queried on explicit request.
pub fn inventory(
    folder: Folder,
    files: Vec<LocalFile>,
    checked: bool,
    mut lookup: impl FnMut(&'static str) -> Result<Releases, String>,
) -> Inventory {
    let mut files: Vec<_> = files
        .into_iter()
        .map(|file| {
            let keys = PLUGINS
                .iter()
                .filter(|tool| name_matches(tool, &file.name))
                .map(|tool| tool.key)
                .collect();
            Candidate {
                file,
                keys,
                tags: Vec::new(),
                conflict: false,
            }
        })
        .collect();
    files.sort_by_cached_key(|candidate| candidate.file.name.to_lowercase());
    let mut entries = Vec::new();
    for tool in PLUGINS {
        let manual = match tool.kind {
            ToolKind::StudioPluginManual { .. } => true,
            ToolKind::StudioPlugin { .. } | ToolKind::StudioPluginViaCli { .. } => false,
            _ => continue,
        };
        let mut entry = Entry {
            id: tool.key.into(),
            name: display_name(tool).into(),
            description: tool.description.into(),
            file: None,
            evidence: if manual {
                Evidence::Manual
            } else {
                Evidence::Catalog
            },
            version: None,
            latest: None,
            note: None,
        };
        if checked && !manual {
            match lookup(tool.kind.provider()) {
                Ok(releases) => observe(tool, &releases, &mut files, &mut entry),
                Err(message) => entry.note = Some(message),
            }
        }
        entries.push(entry);
    }

    // Keep every conflicting file addressable. Never let iteration order
    // decide which duplicate wins, even if one of them matches a checksum.
    let mut counts = BTreeMap::new();
    for candidate in &files {
        for &key in &candidate.keys {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let catalog_size = entries.len();
    for candidate in files {
        let Candidate {
            file,
            keys,
            mut tags,
            conflict,
        } = candidate;
        let ambiguous = keys.len() > 1 || keys.iter().any(|key| counts[key] > 1);
        if ambiguous {
            for entry in &mut entries[..catalog_size] {
                if keys.contains(&entry.id.as_str()) {
                    entry.evidence = Evidence::Ambiguous;
                }
            }
        }
        let evidence = if file.unreadable {
            Evidence::Unreadable
        } else if ambiguous || tags.len() > 1 {
            Evidence::Ambiguous
        } else if keys.is_empty() {
            Evidence::Unidentified
        } else if tags.len() == 1 && !conflict && folder == Folder::Scanned {
            Evidence::Verified
        } else if checked {
            Evidence::Unverified
        } else {
            Evidence::Filename
        };
        if !ambiguous && let Some(key) = keys.first() {
            let entry = entries[..catalog_size]
                .iter_mut()
                .find(|e| e.id == *key)
                .unwrap();
            entry.file = Some(file.name);
            entry.evidence = evidence;
            if evidence == Evidence::Verified {
                entry.version = tags.pop();
            }
        } else {
            entries.push(Entry {
                id: format!("file:{}", file.name),
                name: file.name.clone(),
                description: if ambiguous {
                    format!("Possible matches » {}", keys.join(", "))
                } else {
                    "Local Studio plugin file".into()
                },
                file: Some(file.name),
                evidence,
                version: None,
                latest: None,
                note: None,
            });
        }
    }
    Inventory {
        checked,
        folder,
        entries,
    }
}
