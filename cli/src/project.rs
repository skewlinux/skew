//! The project file `DIR/.skew/project.toml` (D-024).
//!
//! The file is the source of truth. It is plain data: loading it runs nothing.
//! Anything it asks to run (services) is gated by `trust.rs`.

use crate::services::{self, Service};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Directory inside a project that holds `project.toml`.
pub const PROJECT_DIR: &str = ".skew";
/// File name of the project description inside `PROJECT_DIR`.
pub const PROJECT_FILE: &str = "project.toml";

/// Toolchains a project can declare. Each one maps to the binary `status` checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Toolchain {
    Rust,
    Go,
    Node,
    Python,
}

impl Toolchain {
    /// The executable that must be on PATH for this toolchain.
    pub fn binary(self) -> &'static str {
        match self {
            Toolchain::Rust => "cargo",
            Toolchain::Go => "go",
            Toolchain::Node => "node",
            Toolchain::Python => "python3",
        }
    }

    /// Debian 13 packages that provide this toolchain (installed by
    /// `skew toolchains install`). A fixed list: a project only picks
    /// toolchains, never package names.
    pub fn debian_packages(self) -> &'static [&'static str] {
        match self {
            Toolchain::Rust => &["cargo", "rustc"],
            Toolchain::Go => &["golang-go"],
            Toolchain::Node => &["nodejs", "npm"],
            Toolchain::Python => &["python3", "python3-venv", "python3-pip"],
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Toolchain::Rust => "rust",
            Toolchain::Go => "go",
            Toolchain::Node => "node",
            Toolchain::Python => "python",
        }
    }
}

/// Contents of `project.toml`. Unknown keys are rejected so typos do not pass silently.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    #[serde(default)]
    pub toolchains: Vec<Toolchain>,
    #[serde(default)]
    pub services: Vec<Service>,
    /// Creation date, `YYYY-MM-DD` (UTC).
    pub created: String,
}

/// A project read from disk: the parsed file, its canonical root and the hash of its bytes.
#[derive(Debug)]
pub struct Loaded {
    pub project: Project,
    /// Canonical absolute path of the project directory (the one containing `.skew/`).
    pub root: PathBuf,
    /// Lowercase hex SHA-256 of the exact bytes of `project.toml`.
    pub sha256: String,
}

/// `DIR/.skew/project.toml`, without checking that it exists.
pub fn project_file_path(root: &Path) -> PathBuf {
    root.join(PROJECT_DIR).join(PROJECT_FILE)
}

/// Accepts `[a-z0-9][a-z0-9-]{0,max-1}`. Used for project and service names, which
/// also become part of Podman container names.
pub fn validate_slug(kind: &str, value: &str, max_len: usize) -> Result<(), String> {
    let bytes = value.as_bytes();
    let first_ok = bytes
        .first()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let rest_ok = bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-');
    if value.is_empty() || value.len() > max_len || !first_ok || !rest_ok {
        return Err(format!(
            "invalid {kind} {value:?}: use 1-{max_len} lowercase letters, digits or '-', starting with a letter or digit"
        ));
    }
    Ok(())
}

/// Project names: `[a-z0-9][a-z0-9-]{0,39}`.
pub fn validate_project_name(name: &str) -> Result<(), String> {
    validate_slug("project name", name, 40)
}

/// Checks `YYYY-MM-DD` shape (not calendar validity beyond digit positions).
pub fn validate_date(value: &str) -> Result<(), String> {
    let b = value.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if shape_ok {
        Ok(())
    } else {
        Err(format!(
            "invalid created date {value:?}: expected YYYY-MM-DD"
        ))
    }
}

impl Project {
    /// Checks every field. `load` calls this, so an invalid file never reaches a command.
    pub fn validate(&self) -> Result<(), String> {
        validate_project_name(&self.name)?;
        validate_date(&self.created)?;
        let mut seen = Vec::new();
        for toolchain in &self.toolchains {
            if seen.contains(toolchain) {
                return Err(format!("toolchain {} listed twice", toolchain.as_str()));
            }
            seen.push(*toolchain);
        }
        let mut names: Vec<&str> = Vec::new();
        for service in &self.services {
            services::validate_service(service)?;
            if names.contains(&service.name.as_str()) {
                return Err(format!("service {:?} defined twice", service.name));
            }
            names.push(&service.name);
        }
        Ok(())
    }

    /// Serialises to the on-disk format.
    pub fn to_toml(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| format!("cannot serialise project: {e}"))
    }
}

/// Parses and validates `project.toml` contents.
pub fn parse(text: &str) -> Result<Project, String> {
    let project: Project =
        toml::from_str(text).map_err(|e| format!("invalid project.toml: {e}"))?;
    project.validate()?;
    Ok(project)
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Finds the project that contains `dir`: `dir` itself or the nearest parent
/// with `.skew/project.toml`, as git finds `.git`. Returns the canonical
/// project root, or `None` if no ancestor has a project file. Trust is still
/// checked against that root's exact file before anything runs.
pub fn find_root(dir: &Path) -> Result<Option<PathBuf>, String> {
    let start = fs::canonicalize(dir)
        .map_err(|e| format!("cannot open project directory {}: {e}", dir.display()))?;
    Ok(start
        .ancestors()
        .find(|candidate| project_file_path(candidate).is_file())
        .map(Path::to_path_buf))
}

/// Reads the project file of the project containing `dir` (see `find_root`),
/// validates it and hashes its bytes.
pub fn load(dir: &Path) -> Result<Loaded, String> {
    let Some(root) = find_root(dir)? else {
        return Err(format!(
            "no {PROJECT_DIR}/{PROJECT_FILE} in {} or any parent directory; run `skew init` first",
            dir.display()
        ));
    };
    let path = project_file_path(&root);
    let bytes = fs::read(&path).map_err(|e| {
        format!(
            "no project file at {} ({e}); run `skew init {}` first",
            path.display(),
            dir.display()
        )
    })?;
    let text =
        std::str::from_utf8(&bytes).map_err(|_| format!("{} is not UTF-8", path.display()))?;
    let project = parse(text)?;
    Ok(Loaded {
        project,
        root,
        sha256: sha256_hex(&bytes),
    })
}

/// Detects toolchains from the manifests present in `root`, in a fixed order.
pub fn detect_toolchains(root: &Path) -> Vec<Toolchain> {
    let markers = [
        ("Cargo.toml", Toolchain::Rust),
        ("go.mod", Toolchain::Go),
        ("package.json", Toolchain::Node),
        ("pyproject.toml", Toolchain::Python),
    ];
    markers
        .iter()
        .filter(|(file, _)| root.join(file).is_file())
        .map(|(_, toolchain)| *toolchain)
        .collect()
}

/// Today's UTC date as `YYYY-MM-DD`.
pub fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to (year, month, day) in the proleptic Gregorian calendar
/// (Howard Hinnant's `civil_from_days`).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::Service;
    use std::collections::BTreeMap;

    fn sample() -> Project {
        let mut env = BTreeMap::new();
        env.insert("POSTGRES_PASSWORD".to_string(), "dev".to_string());
        Project {
            name: "shop".into(),
            toolchains: vec![Toolchain::Rust, Toolchain::Node],
            services: vec![Service {
                name: "db".into(),
                image: "docker.io/library/postgres:16".into(),
                ports: vec!["5432:5432".into()],
                env,
            }],
            created: "2026-12-23".into(),
        }
    }

    #[test]
    fn project_file_round_trips() {
        let original = sample();
        let text = original.to_toml().unwrap();
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn empty_project_round_trips_with_empty_services() {
        let project = Project {
            name: "tool".into(),
            toolchains: vec![],
            services: vec![],
            created: "2026-01-01".into(),
        };
        let text = project.to_toml().unwrap();
        assert!(text.contains("services = []"), "{text}");
        assert_eq!(parse(&text).unwrap(), project);
    }

    #[test]
    fn unknown_keys_and_bad_values_are_rejected() {
        let unknown = "name = \"a\"\ncreated = \"2026-01-01\"\nsecret = 1\n";
        assert!(parse(unknown).unwrap_err().contains("secret"));

        let bad_toolchain = "name = \"a\"\ntoolchains = [\"ruby\"]\ncreated = \"2026-01-01\"\n";
        assert!(parse(bad_toolchain).is_err());

        let dup_toolchain =
            "name = \"a\"\ntoolchains = [\"go\", \"go\"]\ncreated = \"2026-01-01\"\n";
        assert!(parse(dup_toolchain).unwrap_err().contains("twice"));
    }

    #[test]
    fn name_and_date_validation() {
        assert!(validate_project_name("my-app2").is_ok());
        assert!(validate_project_name("").is_err());
        assert!(validate_project_name("-app").is_err());
        assert!(validate_project_name("My App").is_err());
        assert!(validate_project_name("a/b").is_err());
        assert!(validate_project_name(&"a".repeat(41)).is_err());
        assert!(validate_date("2026-12-23").is_ok());
        assert!(validate_date("2026/12/23").is_err());
        assert!(validate_date("2026-1-23").is_err());
    }

    #[test]
    fn find_root_walks_up_to_the_nearest_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let nested = root.join("src/deep");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(find_root(&nested).unwrap(), None);
        assert!(load(&nested).unwrap_err().contains("any parent directory"));

        std::fs::create_dir_all(root.join(PROJECT_DIR)).unwrap();
        std::fs::write(
            project_file_path(&root),
            "name = \"demo\"\ntoolchains = []\nservices = []\ncreated = \"2026-12-23\"\n",
        )
        .unwrap();
        assert_eq!(find_root(&nested).unwrap(), Some(root.clone()));
        assert_eq!(load(&nested).unwrap().root, root);

        // A nested project wins over its parent.
        let inner = root.join("src");
        std::fs::create_dir_all(inner.join(PROJECT_DIR)).unwrap();
        std::fs::write(
            project_file_path(&inner),
            "name = \"inner\"\ntoolchains = []\nservices = []\ncreated = \"2026-12-23\"\n",
        )
        .unwrap();
        assert_eq!(find_root(&nested).unwrap(), Some(inner));
    }

    #[test]
    fn toolchain_detection_uses_manifests() {
        let dir = tempfile::tempdir().unwrap();
        assert!(detect_toolchains(dir.path()).is_empty());
        fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        fs::write(dir.path().join("go.mod"), "module x").unwrap();
        assert_eq!(
            detect_toolchains(dir.path()),
            vec![
                Toolchain::Rust,
                Toolchain::Go,
                Toolchain::Node,
                Toolchain::Python
            ]
        );
    }

    #[test]
    fn toolchain_detection_ignores_directories_with_marker_names() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("go.mod")).unwrap();
        assert!(detect_toolchains(dir.path()).is_empty());
    }

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_017), (2000, 3, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
        assert_eq!(civil_from_days(20_810), (2026, 12, 23));
    }

    #[test]
    fn load_reports_missing_file_and_hashes_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let err = load(dir.path()).unwrap_err();
        assert!(err.contains("skew init"), "{err}");

        fs::create_dir(dir.path().join(PROJECT_DIR)).unwrap();
        let text = sample().to_toml().unwrap();
        fs::write(project_file_path(dir.path()), &text).unwrap();
        let loaded = load(dir.path()).unwrap();
        assert_eq!(loaded.project, sample());
        assert_eq!(loaded.sha256, sha256_hex(text.as_bytes()));
        assert_eq!(loaded.sha256.len(), 64);
    }
}
