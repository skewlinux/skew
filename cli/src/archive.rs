//! `skew export` / `skew restore`: a project as a `.tar.gz` (D-024).
//!
//! Archives are made and unpacked by the system `tar` (GNU tar on Debian),
//! always with an argv array, never through a shell. An archive holds one
//! top-level directory: the project, including `.skew/project.toml`, minus
//! build output and dependency caches that can be recreated.
//!
//! Restore lists the archive first and refuses absolute paths, `..` and more
//! than one top-level entry, then extracts into a fresh directory. GNU tar
//! itself extracts symlinks that point outside the tree as placeholders until
//! the end, so a member cannot be written through a link planted earlier.
//!
//! Restoring never carries trust over: trust is pinned to a path and the
//! project file's hash in the per-user store, and a restored project lands at
//! a new path, so it must be reviewed and trusted again before services run.

use std::path::{Component, Path};

/// Directories left out of an export: build output and dependency caches.
/// Matched by name anywhere in the tree (GNU tar `--exclude` semantics).
pub const EXCLUDED_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    "dist",
    "build",
];

/// `tar` argv creating `archive` from the directory `name` inside `parent`.
pub fn export_args(parent: &Path, name: &str, archive: &Path) -> Vec<String> {
    let mut args = vec![
        "--create".to_string(),
        "--gzip".to_string(),
        "--file".to_string(),
        archive.display().to_string(),
        "--directory".to_string(),
        parent.display().to_string(),
    ];
    for dir in EXCLUDED_DIRS {
        args.push(format!("--exclude={dir}"));
    }
    // `--` so a project directory name can never be read as an option.
    args.push("--".to_string());
    args.push(name.to_string());
    args
}

/// `tar` argv listing the members of `archive`.
pub fn list_args(archive: &Path) -> Vec<String> {
    vec![
        "--list".to_string(),
        "--gzip".to_string(),
        "--file".to_string(),
        archive.display().to_string(),
    ]
}

/// `tar` argv extracting `archive` into `dest` (an empty directory). Files get
/// the restoring user as owner; permissions inside the archive are kept.
pub fn extract_args(archive: &Path, dest: &Path) -> Vec<String> {
    vec![
        "--extract".to_string(),
        "--gzip".to_string(),
        "--file".to_string(),
        archive.display().to_string(),
        "--directory".to_string(),
        dest.display().to_string(),
        "--no-same-owner".to_string(),
        "--no-overwrite-dir".to_string(),
    ]
}

/// Checks an archive's member list (from `tar --list`) before anything is
/// extracted: every member must be a relative path inside one top-level
/// directory, with no `..`, and the archive must contain that directory's
/// `.skew/project.toml`. Returns the top-level directory name.
pub fn check_members(members: &[String]) -> Result<String, String> {
    let mut top: Option<String> = None;
    let mut has_project_file = false;
    for member in members {
        let path = Path::new(member.as_str());
        let mut parts = Vec::new();
        for component in path.components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::CurDir => {}
                _ => return Err(format!("unsafe path in archive: {member:?}")),
            }
        }
        let Some(first) = parts.first() else {
            continue;
        };
        match &top {
            None => top = Some(first.clone()),
            Some(existing) if existing != first => {
                return Err(format!(
                    "archive has more than one top-level entry ({existing:?} and {first:?})"
                ));
            }
            Some(_) => {}
        }
        if parts.len() == 3
            && parts[1] == crate::project::PROJECT_DIR
            && parts[2] == crate::project::PROJECT_FILE
        {
            has_project_file = true;
        }
    }
    let top = top.ok_or_else(|| "archive is empty".to_string())?;
    if !has_project_file {
        return Err(format!(
            "archive is not a skew project (no {top}/{}/{})",
            crate::project::PROJECT_DIR,
            crate::project::PROJECT_FILE
        ));
    }
    Ok(top)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn export_argv_excludes_caches_and_ends_options() {
        let args = export_args(Path::new("/home/a"), "-shop", Path::new("/tmp/out.tar.gz"));
        assert_eq!(
            &args[..6],
            [
                "--create",
                "--gzip",
                "--file",
                "/tmp/out.tar.gz",
                "--directory",
                "/home/a"
            ]
        );
        assert!(args.contains(&"--exclude=target".to_string()));
        assert!(args.contains(&"--exclude=node_modules".to_string()));
        assert_eq!(&args[args.len() - 2..], ["--", "-shop"]);
    }

    #[test]
    fn extract_argv_does_not_keep_owners() {
        let args = extract_args(Path::new("a.tar.gz"), Path::new("/tmp/d"));
        assert!(args.contains(&"--no-same-owner".to_string()));
        assert_eq!(&args[4..6], ["--directory", "/tmp/d"]);
    }

    #[test]
    fn accepts_a_single_project_directory() {
        let list = members(&[
            "shop/",
            "shop/.skew/",
            "shop/.skew/project.toml",
            "shop/src/main.rs",
        ]);
        assert_eq!(check_members(&list).unwrap(), "shop");
        let dotted = members(&["./shop/.skew/project.toml", "./shop/a"]);
        assert_eq!(check_members(&dotted).unwrap(), "shop");
    }

    #[test]
    fn rejects_unsafe_or_foreign_archives() {
        assert!(
            check_members(&members(&["shop/.skew/project.toml", "shop/../../etc/x"]))
                .unwrap_err()
                .contains("unsafe")
        );
        assert!(check_members(&members(&["/etc/passwd"]))
            .unwrap_err()
            .contains("unsafe"));
        assert!(
            check_members(&members(&["shop/.skew/project.toml", "other/x"]))
                .unwrap_err()
                .contains("more than one")
        );
        assert!(check_members(&members(&["shop/README"]))
            .unwrap_err()
            .contains("not a skew project"));
        assert!(check_members(&[]).unwrap_err().contains("empty"));
    }
}
