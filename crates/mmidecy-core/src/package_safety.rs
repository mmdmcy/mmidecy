use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageEcosystem {
    Cargo,
    Npm,
    PythonRequirements,
    Go,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyRecord {
    pub name: String,
    pub requirement: String,
    pub group: String,
    pub pinned: bool,
    pub hash_pinned: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestOverview {
    pub ecosystem: PackageEcosystem,
    pub path: String,
    pub content_sha256: String,
    pub dependencies: Vec<DependencyRecord>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSafetyPolicy {
    pub minimum_upgrade_age_days: u64,
    pub allow_auto_upgrade: bool,
}

impl Default for PackageSafetyPolicy {
    fn default() -> Self {
        Self {
            minimum_upgrade_age_days: 14,
            allow_auto_upgrade: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeGate {
    pub allowed: bool,
    pub age_days: u64,
    pub reason: String,
}

pub fn inspect_manifest(path: &Path, content: &str) -> Option<ManifestOverview> {
    let file_name = path.file_name()?.to_string_lossy();
    let ecosystem = match file_name.as_ref() {
        "Cargo.toml" => PackageEcosystem::Cargo,
        "package.json" => PackageEcosystem::Npm,
        "requirements.txt" => PackageEcosystem::PythonRequirements,
        "go.mod" => PackageEcosystem::Go,
        _ => PackageEcosystem::Unknown,
    };

    if ecosystem == PackageEcosystem::Unknown {
        return None;
    }

    let dependencies = match ecosystem {
        PackageEcosystem::Cargo => inspect_cargo(content),
        PackageEcosystem::Npm => inspect_npm(content),
        PackageEcosystem::PythonRequirements => inspect_python_requirements(content),
        PackageEcosystem::Go => inspect_go_mod(content),
        PackageEcosystem::Unknown => Vec::new(),
    };

    let mut warnings = Vec::new();
    if dependencies.iter().any(|dependency| !dependency.pinned) {
        warnings.push("One or more dependencies use floating or range requirements.".to_string());
    }
    if dependencies
        .iter()
        .any(|dependency| !dependency.hash_pinned)
        && matches!(ecosystem, PackageEcosystem::PythonRequirements)
    {
        warnings.push("Python requirements are safest with --hash pins.".to_string());
    }

    Some(ManifestOverview {
        ecosystem,
        path: path.display().to_string(),
        content_sha256: sha256_hex(content.as_bytes()),
        dependencies,
        warnings,
    })
}

pub fn evaluate_upgrade_gate(
    candidate_published_at: SystemTime,
    now: SystemTime,
    policy: PackageSafetyPolicy,
) -> UpgradeGate {
    if policy.allow_auto_upgrade {
        return UpgradeGate {
            allowed: true,
            age_days: 0,
            reason: "auto upgrades are explicitly allowed".to_string(),
        };
    }

    let age = now
        .duration_since(candidate_published_at)
        .unwrap_or(Duration::ZERO);
    let age_days = age.as_secs() / 86_400;
    let allowed = age_days >= policy.minimum_upgrade_age_days;
    let reason = if allowed {
        format!(
            "candidate is {age_days} days old, meeting the {} day gate",
            policy.minimum_upgrade_age_days
        )
    } else {
        format!(
            "candidate is {age_days} days old; wait until it is at least {} days old",
            policy.minimum_upgrade_age_days
        )
    };

    UpgradeGate {
        allowed,
        age_days,
        reason,
    }
}

fn inspect_cargo(content: &str) -> Vec<DependencyRecord> {
    let Ok(value) = content.parse::<toml::Value>() else {
        return Vec::new();
    };

    ["dependencies", "dev-dependencies", "build-dependencies"]
        .into_iter()
        .flat_map(|group| {
            value
                .get(group)
                .and_then(toml::Value::as_table)
                .into_iter()
                .flat_map(move |table| {
                    table.iter().map(move |(name, value)| {
                        let requirement = match value {
                            toml::Value::String(version) => version.clone(),
                            toml::Value::Table(table) => table
                                .get("version")
                                .and_then(toml::Value::as_str)
                                .unwrap_or("path/git dependency")
                                .to_string(),
                            _ => value.to_string(),
                        };
                        dependency_record(name, &requirement, group)
                    })
                })
        })
        .collect()
}

fn inspect_npm(content: &str) -> Vec<DependencyRecord> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(content) else {
        return Vec::new();
    };

    [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ]
    .into_iter()
    .flat_map(|group| {
        value
            .get(group)
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(move |table| {
                table.iter().map(move |(name, value)| {
                    dependency_record(name, value.as_str().unwrap_or(""), group)
                })
            })
    })
    .collect()
}

fn inspect_python_requirements(content: &str) -> Vec<DependencyRecord> {
    content
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
                return None;
            }

            let (name, requirement) = split_requirement_line(line);
            Some(dependency_record(name, requirement, "requirements"))
        })
        .collect()
}

fn inspect_go_mod(content: &str) -> Vec<DependencyRecord> {
    let mut dependencies = Vec::new();
    let mut in_require_block = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "require (" {
            in_require_block = true;
            continue;
        }
        if in_require_block && trimmed == ")" {
            in_require_block = false;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("require ") {
            let mut parts = rest.split_whitespace();
            if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
                dependencies.push(dependency_record(name, version, "require"));
            }
        } else if in_require_block {
            let mut parts = trimmed.split_whitespace();
            if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
                dependencies.push(dependency_record(name, version, "require"));
            }
        }
    }

    dependencies
}

fn dependency_record(name: &str, requirement: &str, group: &str) -> DependencyRecord {
    let pinned = is_requirement_pinned(requirement);
    let hash_pinned = requirement.contains("--hash=")
        || requirement.contains("sha256-")
        || requirement.contains("checksum");
    let mut warnings = Vec::new();

    if !pinned {
        warnings.push("requirement is not exact".to_string());
    }
    if requirement.contains("git+") || requirement.contains("github.com") {
        warnings.push("git dependency should be reviewed before upgrades".to_string());
    }

    DependencyRecord {
        name: name.to_string(),
        requirement: requirement.to_string(),
        group: group.to_string(),
        pinned,
        hash_pinned,
        warnings,
    }
}

fn is_requirement_pinned(requirement: &str) -> bool {
    let req = requirement.trim();
    if req.is_empty()
        || req.contains('*')
        || req.starts_with('^')
        || req.starts_with('~')
        || req.starts_with('>')
        || req.starts_with('<')
        || req.contains(" || ")
        || req.contains(" - ")
        || req.contains("path")
        || req.contains("git")
    {
        return false;
    }

    let req = req.trim_start_matches('=').trim_start_matches('v');
    let core_version = req.split(['-', '+']).next().unwrap_or(req);
    let mut parts = core_version.split('.');
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(major), Some(minor), Some(patch))
            if major.chars().all(|ch| ch.is_ascii_digit())
                && minor.chars().all(|ch| ch.is_ascii_digit())
                && patch.chars().all(|ch| ch.is_ascii_digit())
    )
}

fn split_requirement_line(line: &str) -> (&str, &str) {
    for token in ["==", ">=", "<=", "~=", ">", "<"] {
        if let Some((name, rest)) = line.split_once(token) {
            return (name.trim(), rest.trim());
        }
    }
    (line, "")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!("{digest:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_manifest_flags_ranges() {
        let overview = inspect_manifest(
            Path::new("Cargo.toml"),
            r#"
            [dependencies]
            serde = "1"
            pinned = "=1.2.3"
            "#,
        )
        .unwrap();

        assert_eq!(overview.ecosystem, PackageEcosystem::Cargo);
        assert_eq!(overview.dependencies.len(), 2);
        assert!(
            overview
                .dependencies
                .iter()
                .any(|dependency| !dependency.pinned)
        );
    }

    #[test]
    fn upgrade_gate_requires_age_by_default() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(30 * 86_400);
        let young = SystemTime::UNIX_EPOCH + Duration::from_secs(20 * 86_400);
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(86_400);

        assert!(!evaluate_upgrade_gate(young, now, PackageSafetyPolicy::default()).allowed);
        assert!(evaluate_upgrade_gate(old, now, PackageSafetyPolicy::default()).allowed);
    }
}
