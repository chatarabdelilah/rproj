//! On-demand public Wally discovery. Search results are hints, never install proof.
use super::wally_packages;
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use std::{collections::BTreeSet, fmt::Write, time::Duration};

#[derive(Debug)]
pub struct Package {
    pub name: String,
    pub description: String,
    pub versions: Vec<Version>,
}

impl Package {
    pub fn guide(&self) -> Option<&'static wally_packages::PackageSpec> {
        wally_packages::PACKAGES.iter().find(|p| {
            p.source
                .split_once('@')
                .is_some_and(|(name, _)| name == self.name)
        })
    }
}

#[derive(Deserialize)]
struct Record {
    scope: String,
    name: String,
    description: Option<String>,
    versions: Vec<String>,
}

fn search_url(query: &str) -> Result<String> {
    let query = query.trim();
    ensure!(!query.is_empty(), "Enter a package name to search Wally.");
    ensure!(
        query.len() <= 256 && !query.contains(char::is_control),
        "Use a single search term of up to 256 bytes."
    );
    let mut url = String::from("https://api.wally.run/v1/package-search?query=");
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            url.push(char::from(byte));
        } else {
            write!(url, "%{byte:02X}")?;
        }
    }
    Ok(url)
}

fn parse(body: &str) -> Result<Vec<Package>> {
    let records: Vec<Record> =
        serde_json::from_str(body).context("Invalid Wally search response.")?;
    let mut seen = BTreeSet::new();
    let mut packages = records
        .into_iter()
        .map(|record| {
            let name = format!("{}/{}", record.scope, record.name);
            ensure!(
                name.len() <= 256 && crate::updates::pair(&name) && seen.insert(name.clone()),
                "Wally returned an invalid or duplicate package name."
            );
            let mut versions = record
                .versions
                .iter()
                .map(|s| {
                    ensure!(s.len() <= 128, "Wally returned an oversized version.");
                    Version::parse(s).context("Wally returned an invalid version.")
                })
                .collect::<Result<Vec<_>>>()?;
            versions.retain(|v| v.pre.is_empty());
            versions.sort_unstable_by(|a, b| b.cmp(a));
            versions.dedup();
            let description = record
                .description
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(500)
                .collect();
            Ok(Package {
                name,
                description,
                versions,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    // Keep Wally's relevance order for distinct names. Move each curated match
    // ahead of other results with the same unscoped name.
    for spec in wally_packages::PACKAGES {
        let Some((source, _)) = spec.source.split_once('@') else {
            continue;
        };
        let Some(index) = packages.iter().position(|p| p.name == source) else {
            continue;
        };
        let name = source.split_once('/').map(|(_, name)| name);
        let mut current = index;
        for earlier in (0..index).rev() {
            if packages[earlier].name.split_once('/').map(|(_, name)| name) == name {
                if packages[earlier].guide().is_some() {
                    break;
                }
                packages.swap(earlier, current);
                current = earlier;
            }
        }
    }
    Ok(packages)
}

/// The public index includes historical releases that may be absent from search.
pub fn release_url(name: &str) -> Result<String> {
    ensure!(
        name.len() <= 256 && crate::updates::pair(name),
        "Invalid Wally package identity."
    );
    Ok(format!(
        "https://raw.githubusercontent.com/UpliftGames/wally-index/main/{name}"
    ))
}

pub fn parse_releases(name: &str, body: &str) -> Result<Vec<Version>> {
    #[derive(Deserialize)]
    struct Release {
        package: Identity,
    }
    #[derive(Deserialize)]
    struct Identity {
        name: String,
        version: String,
    }
    let mut versions = Vec::new();
    for line in body.lines().filter(|line| !line.trim().is_empty()) {
        let record: Release = serde_json::from_str(line).context("Malformed Wally index record")?;
        ensure!(
            record.package.name == name,
            "Unexpected Wally package identity"
        );
        versions.push(
            Version::parse(&record.package.version).context("Invalid Wally release version")?,
        );
    }
    Ok(versions)
}

pub fn stable_releases(name: &str) -> Result<Vec<Version>> {
    let mut response = crate::release_http::get(&release_url(name)?, Duration::from_secs(8), 0)
        .context("Could not reach the public Wally index.")?;
    ensure!(
        response.status().is_success(),
        "Wally index returned {}. Try again later.",
        response.status()
    );
    let body = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .context("Incomplete or oversized Wally release list.")?;
    let mut versions = parse_releases(name, &body)?;
    versions.retain(|v| v.pre.is_empty());
    versions.sort_unstable_by(|a, b| b.cmp(a));
    versions.dedup();
    ensure!(
        !versions.is_empty(),
        "No stable releases found for this package."
    );
    Ok(versions)
}

pub fn search(query: &str) -> Result<Vec<Package>> {
    let mut response = crate::release_http::get(&search_url(query)?, Duration::from_secs(8), 0)
        .context("Could not reach Wally. Check your connection and try again.")?;
    ensure!(
        response.status().as_u16() != 429,
        "Wally is rate limiting searches. Try again later."
    );
    ensure!(
        response.status().is_success(),
        "Wally returned {}. Try again later.",
        response.status()
    );
    let body = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .context("Incomplete or oversized Wally search results.")?;
    parse(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historical_releases_must_belong_to_the_selected_package() {
        let record = r#"{"package":{"name":"sample/charm","version":"1.0.0"}}"#;
        assert!(release_url("../index").is_err());
        assert!(parse_releases("other/charm", record).is_err());
        assert_eq!(
            parse_releases("sample/charm", record).unwrap(),
            [Version::new(1, 0, 0)]
        );
    }

    #[test]
    fn search_sends_only_one_encoded_query() {
        assert!(search_url("  ").is_err());
        assert!(search_url(&"z".repeat(257)).is_err());
        assert!(
            search_url(" a/b &c=é ")
                .unwrap()
                .ends_with("?query=a%2Fb%20%26c%3D%C3%A9")
        );
    }

    #[test]
    fn curated_matches_require_full_identity_and_stable_versions_sort_numerically() {
        let results = parse(
            r#"[
            {"scope":"sample","name":"promise","versions":["2.0.0-beta.1"]},
            {"scope":"sample","name":"other","versions":[]},
            {"scope":"evaera","name":"promise","versions":["1.2.0","1.10.0","1.2.0"]}
        ]"#,
        )
        .unwrap();
        assert_eq!(results[1].name, "sample/other");
        assert!(results[2].guide().is_none());
        assert!(results[2].versions.is_empty());
        assert_eq!(results[0].guide().unwrap().key, "promise");
        assert_eq!(
            results[0].versions,
            [Version::new(1, 10, 0), Version::new(1, 2, 0)]
        );
        assert!(parse("[]").unwrap().is_empty());
        assert!(parse(r#"[{"scope":"..","name":"test","versions":[]}]"#).is_err());
        assert!(parse("bad data").is_err());
    }

    #[test]
    #[ignore = "queries the public Wally registry"]
    fn public_search() {
        let results = search("promise").unwrap();
        assert!(
            results
                .iter()
                .any(|p| p.name == "evaera/promise" && !p.versions.is_empty())
        );
    }
}
