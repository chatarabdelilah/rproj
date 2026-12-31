//! Private contracts used by the matching desktop worker.
use super::{Entry, Local, Status};
use anyhow::{Context, Result, ensure};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROTOCOL: u32 = 3;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Intent {
    #[default]
    Update,
    Install,
    Pin,
    Remove,
    Restore,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    #[serde(default)]
    pub intent: Intent,
    pub project: PathBuf,
    pub local: Local,
    pub version: String,
}

impl Selection {
    pub fn downgrade(&self) -> bool {
        let Local::Package {
            locked: Some(old), ..
        } = &self.local
        else {
            return false;
        };
        self.intent == Intent::Pin
            && matches!((Version::parse(&self.version), Version::parse(old)), (Ok(to), Ok(from)) if to.cmp_precedence(&from).is_lt())
    }

    /// An install proposes an absent alias. The worker must check the actual
    /// registry, manifest, mounts and package graph before accepting this proposal.
    pub fn install(
        project: PathBuf,
        name: &str,
        version: &str,
        alias: &str,
        realm: crate::Realm,
    ) -> Result<Self> {
        let selection = Self {
            intent: Intent::Install,
            project,
            local: Local::Package {
                alias: alias.into(),
                realm: realm.section().into(),
                package: Some(name.into()),
                declaration: String::new(),
                registry: Some(super::OFFICIAL_REGISTRY.into()),
                requirement: Some(format!("={version}")),
                locked: None,
                resolution: crate::ResolutionState::Unlocked,
                presence: crate::PresenceState::Missing,
            },
            version: version.into(),
        };
        selection.declaration()?;
        Ok(selection)
    }

    /// The exact declaration to install. A compatible Wally range keeps its spelling.
    pub fn declaration(&self) -> Result<String> {
        self.local.source().map_err(anyhow::Error::msg)?;
        let target = Version::parse(&self.version)?;
        if !matches!(self.intent, Intent::Remove | Intent::Restore) {
            ensure!(target.pre.is_empty(), "Choose a stable release");
        }
        if self.intent == Intent::Install {
            let Local::Package {
                alias,
                realm,
                package: Some(name),
                locked: None,
                declaration,
                ..
            } = &self.local
            else {
                anyhow::bail!("Choose a new Wally package.");
            };
            ensure!(
                declaration.is_empty()
                    && matches!(
                        realm.as_str(),
                        "dependencies" | "server-dependencies" | "dev-dependencies"
                    ),
                "Choose a valid dependency realm."
            );
            crate::creation::validate_name(alias).map_err(anyhow::Error::msg)?;
            // Only new declarations reserve catalog aliases. Existing forks
            // retain their names through updates and grouped edits.
            for spec in crate::catalog::wally_packages::PACKAGES {
                let Some((source, _)) = spec.source.split_once('@') else {
                    continue;
                };
                ensure!(
                    !spec.alias().eq_ignore_ascii_case(alias) || name == source,
                    "{alias} is reserved for {source}. Choose another module alias."
                );
                ensure!(
                    name != source || !crate::creation::capability_owned(spec.key),
                    "Manage {name} through Edit packages & capabilities."
                );
            }
            ensure!(
                alias.len() <= 128
                    && !alias.eq_ignore_ascii_case("_Index")
                    && !alias.eq_ignore_ascii_case("init")
                    && !alias.starts_with('-')
                    && alias
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
                "Choose a module alias using letters, numbers, underscores or internal hyphens."
            );
            return Ok(format!("{name}@={target}"));
        }
        match &self.local {
            Local::Tool { declaration, .. } => {
                ensure!(self.intent == Intent::Update, "Choose a Wally dependency.");
                let (repo, pin) = declaration.split_once('@').context("Invalid tool pin")?;
                let old = Version::parse(pin.trim_start_matches('v'))?;
                ensure!(
                    target.cmp_precedence(&old).is_gt(),
                    "Choose a newer tool release"
                );
                Ok(format!("{repo}@{target}"))
            }
            Local::Package {
                package,
                requirement,
                declaration,
                locked,
                resolution,
                ..
            } => {
                ensure!(
                    *resolution == crate::ResolutionState::Resolved,
                    "Unknown locked version"
                );
                let old = Version::parse(locked.as_deref().context("Missing locked version")?)?;
                match self.intent {
                    Intent::Remove | Intent::Restore => {
                        ensure!(target == old, "The selected lock version changed.");
                        return Ok(declaration.clone());
                    }
                    Intent::Pin => {
                        let pin = format!(
                            "{}@={target}",
                            package.as_deref().context("Unknown package")?
                        );
                        ensure!(
                            &pin != declaration || old != target,
                            "Already pinned to this version."
                        );
                        return Ok(pin);
                    }
                    _ => {}
                }
                ensure!(
                    target.cmp_precedence(&old).is_gt(),
                    "Choose a newer package release"
                );
                let req = requirement.as_deref().context("Missing declaration")?;
                if VersionReq::parse(req)?.matches(&target) {
                    return Ok(declaration.clone());
                }
                let prefix = if req.starts_with('=') {
                    "="
                } else if req.starts_with('^') {
                    "^"
                } else {
                    ""
                };
                Version::parse(&req[prefix.len()..])
                    .context("This requirement needs a manual declaration edit")?;
                Ok(format!(
                    "{}@{prefix}{target}",
                    package.as_deref().context("Unknown package")?
                ))
            }
        }
    }
}

pub fn choices(project: &std::path::Path, entry: &Entry) -> Vec<Selection> {
    let mut result = Vec::new();
    if !entry.observed || entry.comparison.status != Status::NewerAvailable {
        return result;
    }
    for version in [
        &entry.comparison.within_requirement,
        &entry.comparison.latest_stable,
    ]
    .into_iter()
    .flatten()
    {
        let s = Selection {
            intent: Intent::Update,
            project: project.to_owned(),
            local: entry.local.clone(),
            version: version.clone(),
        };
        if s.declaration().is_ok() && !result.contains(&s) {
            result.push(s);
        }
    }
    result
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub selection: Selection,
    pub inputs: String,
    pub outputs: String,
    pub changes: Vec<String>,
    pub blockers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Action {
    Prepare(Selection),
    Apply(Plan),
}
impl Action {
    pub fn selection(&self) -> &Selection {
        match self {
            Self::Prepare(s) => s,
            Self::Apply(p) => &p.selection,
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub protocol: u32,
    pub id: String,
    pub action: Action,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub protocol: u32,
    pub id: String,
    pub selection: Selection,
    pub state: State,
}
#[derive(Debug, Serialize, Deserialize)]
pub enum State {
    Preparing,
    Prepared(Box<Plan>),
    Writing,
    Applied,
    Failed {
        possible_writes: bool,
        reason: String,
    },
    Uncertain(String),
}

impl Report {
    pub fn verify(&self, request: &Request, success: bool) -> Result<()> {
        ensure!(
            self.protocol == PROTOCOL
                && self.id == request.id
                && self.selection == *request.action.selection(),
            "Update report has a different owner"
        );
        let valid = match (&request.action, &self.state) {
            (Action::Prepare(_), State::Prepared(plan)) => {
                success && plan.selection == self.selection
            }
            (Action::Apply(_), State::Applied) => success,
            (
                _,
                State::Failed {
                    possible_writes,
                    reason,
                },
            ) => {
                !success
                    && !reason.is_empty()
                    && (!possible_writes || matches!(request.action, Action::Apply(_)))
            }
            _ => false,
        };
        ensure!(valid, "Update report and worker exit disagree");
        Ok(())
    }
}
