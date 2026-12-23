//! `--json` output: the stable interface for front ends such as Skew Studio
//! (D-027). Fields may be added; renaming or removing one, or changing its
//! meaning, needs a new `schema` number. Environment values are never included.

use crate::commands;
use crate::project::{self, Loaded};
use crate::services;
use crate::trust::{self, TrustStatus};
use serde::Serialize;
use std::path::Path;

/// Version of the JSON layout below.
const SCHEMA: u32 = 1;

#[derive(Serialize)]
struct Status<'a> {
    schema: u32,
    name: &'a str,
    root: String,
    created: &'a str,
    /// Hash of the `project.toml` this describes; pass it to `trust --sha256`.
    sha256: &'a str,
    trust: &'static str,
    podman: bool,
    toolchains: Vec<ToolchainState>,
    services: Vec<ServiceInfo<'a>>,
}

#[derive(Serialize)]
struct ToolchainState {
    name: &'static str,
    binary: &'static str,
    installed: bool,
    packages: &'static [&'static str],
}

#[derive(Serialize)]
struct ServiceInfo<'a> {
    name: &'a str,
    image: &'a str,
    /// As published: an entry without an address is on 127.0.0.1.
    ports: Vec<String>,
    env_keys: Vec<&'a str>,
}

#[derive(Serialize)]
struct ServiceStates<'a> {
    schema: u32,
    services: Vec<ServiceState<'a>>,
}

#[derive(Serialize)]
struct ServiceState<'a> {
    name: &'a str,
    container: String,
    /// Podman's state (`running`, `exited`, ...) or `not created`.
    state: String,
}

fn render(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value)
        .map(|json| json + "\n")
        .map_err(|e| format!("cannot encode JSON: {e}"))
}

fn trust_word(status: TrustStatus) -> &'static str {
    match status {
        TrustStatus::Trusted => "trusted",
        TrustStatus::NotTrusted => "untrusted",
        TrustStatus::Changed => "changed",
    }
}

fn describe<'a>(loaded: &'a Loaded, trust: TrustStatus, podman: bool) -> Status<'a> {
    let missing = commands::missing_toolchains(&loaded.project);
    Status {
        schema: SCHEMA,
        name: &loaded.project.name,
        root: loaded.root.to_string_lossy().into_owned(),
        created: &loaded.project.created,
        sha256: &loaded.sha256,
        trust: trust_word(trust),
        podman,
        toolchains: loaded
            .project
            .toolchains
            .iter()
            .map(|t| ToolchainState {
                name: t.as_str(),
                binary: t.binary(),
                installed: !missing.contains(t),
                packages: t.debian_packages(),
            })
            .collect(),
        services: loaded
            .project
            .services
            .iter()
            .map(|s| ServiceInfo {
                name: &s.name,
                image: &s.image,
                ports: s.ports.iter().map(|p| services::publish_spec(p)).collect(),
                env_keys: s.env.keys().map(String::as_str).collect(),
            })
            .collect(),
    }
}

/// `skew status --json`. Reads only.
pub fn status(dir: &Path, store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let trust = trust::check(store_path, &loaded)?;
    let podman = services::find_in_path("podman", std::env::var_os("PATH").as_ref()).is_some();
    render(&describe(&loaded, trust, podman))
}

/// `skew services status --json`. Reads only.
pub fn services_status(dir: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let mut states = Vec::new();
    if !loaded.project.services.is_empty() {
        let podman = commands::require_podman()?;
        for service in &loaded.project.services {
            states.push(ServiceState {
                name: &service.name,
                container: services::container_name(
                    &loaded.project.name,
                    &loaded.root,
                    &service.name,
                ),
                state: commands::container_state(&podman, &loaded.project, &loaded.root, service)?
                    .unwrap_or_else(|| "not created".to_string()),
            });
        }
    }
    render(&ServiceStates {
        schema: SCHEMA,
        services: states,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn project_dir(toml: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".skew")).unwrap();
        std::fs::write(dir.path().join(".skew/project.toml"), toml).unwrap();
        dir
    }

    const PROJECT: &str = r#"name = "shop"
toolchains = ["rust"]
created = "2026-01-02"

[[services]]
name = "db"
image = "docker.io/library/postgres:16"
ports = ["5432:5432"]

[services.env]
POSTGRES_PASSWORD = "hunter2"
"#;

    #[test]
    fn status_describes_the_project_without_env_values() {
        let dir = project_dir(PROJECT);
        let store = dir.path().join("trusted.toml");
        let out = status(dir.path(), &store).unwrap();
        assert!(!out.contains("hunter2"));
        let value: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["schema"], 1);
        assert_eq!(value["name"], "shop");
        assert_eq!(value["trust"], "untrusted");
        assert_eq!(value["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(value["toolchains"][0]["name"], "rust");
        assert_eq!(
            value["toolchains"][0]["packages"],
            json!(["cargo", "rustc"])
        );
        assert_eq!(
            value["services"],
            json!([{
                "name": "db",
                "image": "docker.io/library/postgres:16",
                "ports": ["127.0.0.1:5432:5432"],
                "env_keys": ["POSTGRES_PASSWORD"],
            }])
        );
    }

    #[test]
    fn status_reports_trust_and_change() {
        let dir = project_dir(PROJECT);
        let store = dir.path().join("trusted.toml");
        let trust_of = |store: &Path| {
            let out = status(dir.path(), store).unwrap();
            serde_json::from_str::<Value>(&out).unwrap()["trust"].clone()
        };
        commands::trust_project(dir.path(), &store, None).unwrap();
        assert_eq!(trust_of(&store), "trusted");
        std::fs::write(
            dir.path().join(".skew/project.toml"),
            PROJECT.replace("postgres:16", "postgres:17"),
        )
        .unwrap();
        assert_eq!(trust_of(&store), "changed");
    }

    #[test]
    fn trust_with_a_stale_hash_is_refused() {
        let dir = project_dir(PROJECT);
        let store = dir.path().join("trusted.toml");
        let stale = "0".repeat(64);
        let err = commands::trust_project(dir.path(), &store, Some(&stale)).unwrap_err();
        assert!(err.contains("changed since it was reviewed"), "{err}");
        assert!(!store.exists());
        let current = project::load(dir.path()).unwrap().sha256;
        commands::trust_project(dir.path(), &store, Some(&current)).unwrap();
        assert!(store.exists());
    }

    #[test]
    fn services_status_without_services_needs_no_podman() {
        let dir = project_dir("name = \"shop\"\ncreated = \"2026-01-02\"\n");
        assert_eq!(
            services_status(dir.path()).unwrap(),
            "{\"schema\":1,\"services\":[]}\n"
        );
    }
}
