//! Project trust (D-010, D-024).
//!
//! A project's `project.toml` can ask for things to run (Podman services). Nothing
//! runs until the user trusts that exact file:
//!
//! - The trust store is per user: `$XDG_DATA_HOME/skew/trusted.toml`
//!   (default `~/.local/share/skew/trusted.toml`). Nothing inside a project can write it.
//! - An entry is `path` (canonical project directory) + `sha256` (of `project.toml`'s bytes).
//! - Editing `project.toml` changes the hash, so trust is revoked until the user runs
//!   `skew trust` again. Moving or renaming the project directory also revokes trust,
//!   because the path no longer matches.
//! - Commands that start or stop containers (`services up`, `services down`) call
//!   `require_trusted` first and refuse otherwise. `status` and `services list` only read.
//! - `skew trust` prints the services it is about to approve. Trust is never granted
//!   implicitly by `init`.

use crate::project::Loaded;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Relative location of the trust store under the data directory.
const STORE_RELATIVE: &str = "skew/trusted.toml";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustEntry {
    /// Canonical absolute path of the project directory.
    pub path: String,
    /// Lowercase hex SHA-256 of that project's `project.toml` when it was trusted.
    pub sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustStore {
    #[serde(default, rename = "trusted")]
    pub entries: Vec<TrustEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustStatus {
    /// Trusted, and `project.toml` is byte-identical to when it was trusted.
    Trusted,
    /// No entry for this directory.
    NotTrusted,
    /// An entry exists, but `project.toml` has changed since it was trusted.
    Changed,
}

impl TrustStatus {
    pub fn describe(self) -> &'static str {
        match self {
            TrustStatus::Trusted => "trusted",
            TrustStatus::NotTrusted => "not trusted (run `skew trust`)",
            TrustStatus::Changed => "changed since trusted (run `skew trust` to review)",
        }
    }
}

/// Pure decision: what `path` and `sha256` mean against the store.
pub fn evaluate(store: &TrustStore, canonical_root: &str, sha256: &str) -> TrustStatus {
    match store.entries.iter().find(|e| e.path == canonical_root) {
        None => TrustStatus::NotTrusted,
        Some(entry) if entry.sha256 == sha256 => TrustStatus::Trusted,
        Some(_) => TrustStatus::Changed,
    }
}

/// Store location from the environment values, without reading the environment.
pub fn store_path_from(
    xdg_data_home: Option<&OsStr>,
    home: Option<&OsStr>,
) -> Result<PathBuf, String> {
    if let Some(xdg) = xdg_data_home.filter(|v| !v.is_empty()) {
        let xdg = PathBuf::from(xdg);
        if xdg.is_absolute() {
            return Ok(xdg.join(STORE_RELATIVE));
        }
    }
    match home.filter(|v| !v.is_empty()) {
        Some(home) => Ok(PathBuf::from(home)
            .join(".local/share")
            .join(STORE_RELATIVE)),
        None => Err("cannot find the trust store: neither XDG_DATA_HOME nor HOME is set".into()),
    }
}

pub fn store_path() -> Result<PathBuf, String> {
    store_path_from(
        std::env::var_os("XDG_DATA_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

/// Reads the store. A missing file is an empty store; a corrupt one is an error,
/// never silently treated as empty (that would hide revoked trust).
pub fn load_store(path: &Path) -> Result<TrustStore, String> {
    match fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map_err(|e| format!("cannot parse trust store {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(TrustStore::default()),
        Err(e) => Err(format!("cannot read trust store {}: {e}", path.display())),
    }
}

/// Writes the store atomically (temp file + rename), mode 0600.
pub fn save_store(path: &Path, store: &TrustStore) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("trust store path has no parent: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    let text = toml::to_string(store).map_err(|e| format!("cannot serialise trust store: {e}"))?;
    let tmp = path.with_extension("toml.tmp");
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

/// Trust status of a loaded project against the store at `store_path`.
pub fn check(store_path: &Path, project: &Loaded) -> Result<TrustStatus, String> {
    let store = load_store(store_path)?;
    Ok(evaluate(&store, &root_key(&project.root)?, &project.sha256))
}

/// Records trust for the exact `project.toml` that was loaded.
pub fn trust(store_path: &Path, project: &Loaded) -> Result<(), String> {
    let mut store = load_store(store_path)?;
    let key = root_key(&project.root)?;
    let entry = TrustEntry {
        path: key.clone(),
        sha256: project.sha256.clone(),
    };
    match store.entries.iter_mut().find(|e| e.path == key) {
        Some(existing) => *existing = entry,
        None => store.entries.push(entry),
    }
    save_store(store_path, &store)
}

/// Removes trust for the project. Returns whether an entry existed.
pub fn untrust(store_path: &Path, root: &Path) -> Result<bool, String> {
    let mut store = load_store(store_path)?;
    let key = root_key(root)?;
    let before = store.entries.len();
    store.entries.retain(|e| e.path != key);
    let removed = store.entries.len() != before;
    if removed {
        save_store(store_path, &store)?;
    }
    Ok(removed)
}

/// Refuses unless the project is trusted as it currently is on disk.
pub fn require_trusted(store_path: &Path, project: &Loaded) -> Result<(), String> {
    match check(store_path, project)? {
        TrustStatus::Trusted => Ok(()),
        status => Err(format!(
            "project {} is {}; review project.toml and run `skew trust {}`",
            project.root.display(),
            status.describe(),
            project.root.display()
        )),
    }
}

fn root_key(root: &Path) -> Result<String, String> {
    let canonical =
        fs::canonicalize(root).map_err(|e| format!("cannot resolve {}: {e}", root.display()))?;
    canonical
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("project path is not UTF-8: {}", canonical.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{self, Project, PROJECT_DIR, PROJECT_FILE};
    use crate::services::Service;
    use std::collections::BTreeMap;

    fn write_project(root: &Path, services: Vec<Service>) {
        fs::create_dir_all(root.join(PROJECT_DIR)).unwrap();
        let project = Project {
            name: "shop".into(),
            toolchains: vec![],
            services,
            created: "2026-12-23".into(),
        };
        fs::write(
            root.join(PROJECT_DIR).join(PROJECT_FILE),
            project.to_toml().unwrap(),
        )
        .unwrap();
    }

    fn db() -> Service {
        Service {
            name: "db".into(),
            image: "postgres:16".into(),
            ports: vec!["5432:5432".into()],
            env: BTreeMap::new(),
        }
    }

    #[test]
    fn store_path_prefers_absolute_xdg_then_home() {
        let p = store_path_from(Some(OsStr::new("/data")), Some(OsStr::new("/home/u"))).unwrap();
        assert_eq!(p, PathBuf::from("/data/skew/trusted.toml"));
        let relative =
            store_path_from(Some(OsStr::new("rel")), Some(OsStr::new("/home/u"))).unwrap();
        assert_eq!(
            relative,
            PathBuf::from("/home/u/.local/share/skew/trusted.toml")
        );
        let home = store_path_from(None, Some(OsStr::new("/home/u"))).unwrap();
        assert_eq!(
            home,
            PathBuf::from("/home/u/.local/share/skew/trusted.toml")
        );
        assert!(store_path_from(None, None).is_err());
    }

    #[test]
    fn evaluate_distinguishes_untrusted_trusted_and_changed() {
        let store = TrustStore {
            entries: vec![TrustEntry {
                path: "/p".into(),
                sha256: "aa".into(),
            }],
        };
        assert_eq!(evaluate(&store, "/p", "aa"), TrustStatus::Trusted);
        assert_eq!(evaluate(&store, "/p", "bb"), TrustStatus::Changed);
        assert_eq!(evaluate(&store, "/other", "aa"), TrustStatus::NotTrusted);
        assert_eq!(
            evaluate(&TrustStore::default(), "/p", "aa"),
            TrustStatus::NotTrusted
        );
    }

    #[test]
    fn trust_untrust_and_changed_hash_round_trip() {
        let work = tempfile::tempdir().unwrap();
        let store_file = work.path().join("data/skew/trusted.toml");
        let root = work.path().join("shop");
        fs::create_dir(&root).unwrap();
        write_project(&root, vec![db()]);

        let loaded = project::load(&root).unwrap();
        assert_eq!(
            check(&store_file, &loaded).unwrap(),
            TrustStatus::NotTrusted
        );
        assert!(require_trusted(&store_file, &loaded).is_err());

        trust(&store_file, &loaded).unwrap();
        let loaded = project::load(&root).unwrap();
        assert_eq!(check(&store_file, &loaded).unwrap(), TrustStatus::Trusted);
        require_trusted(&store_file, &loaded).unwrap();

        // Any byte change to project.toml revokes trust.
        let file = root.join(PROJECT_DIR).join(PROJECT_FILE);
        let mut text = fs::read_to_string(&file).unwrap();
        text.push_str("\n# edited\n");
        fs::write(&file, text).unwrap();
        let changed = project::load(&root).unwrap();
        assert_eq!(check(&store_file, &changed).unwrap(), TrustStatus::Changed);
        let err = require_trusted(&store_file, &changed).unwrap_err();
        assert!(err.contains("changed since trusted"), "{err}");

        // Re-trusting the changed file replaces the entry rather than adding one.
        trust(&store_file, &changed).unwrap();
        assert_eq!(load_store(&store_file).unwrap().entries.len(), 1);
        assert_eq!(check(&store_file, &changed).unwrap(), TrustStatus::Trusted);

        assert!(untrust(&store_file, &root).unwrap());
        assert!(!untrust(&store_file, &root).unwrap());
        assert_eq!(
            check(&store_file, &changed).unwrap(),
            TrustStatus::NotTrusted
        );
    }

    #[test]
    fn missing_store_is_empty_and_corrupt_store_is_an_error() {
        let work = tempfile::tempdir().unwrap();
        let store_file = work.path().join("trusted.toml");
        assert_eq!(load_store(&store_file).unwrap(), TrustStore::default());
        fs::write(&store_file, "[[trusted]\npath = ").unwrap();
        assert!(load_store(&store_file).is_err());
    }

    #[test]
    fn saved_store_is_private_and_parseable() {
        use std::os::unix::fs::PermissionsExt;
        let work = tempfile::tempdir().unwrap();
        let store_file = work.path().join("skew/trusted.toml");
        let store = TrustStore {
            entries: vec![TrustEntry {
                path: "/a b".into(),
                sha256: "00".into(),
            }],
        };
        save_store(&store_file, &store).unwrap();
        let mode = fs::metadata(&store_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(load_store(&store_file).unwrap(), store);
    }
}
