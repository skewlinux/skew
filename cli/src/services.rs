//! Podman services declared in `project.toml` (`[[services]]`).
//!
//! Every string is validated before it can reach Podman. Podman is started with an
//! argv array (`std::process::Command`), never through a shell, so validation only
//! has to keep values well-formed for Podman's own parser.

use crate::project::{self, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::net::Ipv4Addr;
use std::path::PathBuf;

const MAX_IMAGE_LEN: usize = 255;
const MAX_ENV_KEY_LEN: usize = 128;
const MAX_ENV_VALUE_LEN: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    /// Service name, unique within the project (`[a-z0-9][a-z0-9-]{0,31}`).
    pub name: String,
    /// OCI image reference, e.g. `docker.io/library/postgres:16`.
    pub image: String,
    /// Published ports: `HOST:CONTAINER`, optionally `IPV4:HOST:CONTAINER`, optionally
    /// suffixed `/tcp` or `/udp`. Without an address Podman publishes on all interfaces.
    #[serde(default)]
    pub ports: Vec<String>,
    /// Environment variables passed with `-e KEY=VALUE`.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// Image references: `[A-Za-z0-9][A-Za-z0-9._/:@-]*`, up to 255 bytes. No whitespace,
/// no leading `-` (so it can never be read as a Podman option).
pub fn validate_image(image: &str) -> Result<(), String> {
    let first_ok = image
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    let rest_ok = image
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | ':' | '@' | '-'));
    if image.is_empty() || image.len() > MAX_IMAGE_LEN || !first_ok || !rest_ok {
        return Err(format!("invalid image reference {image:?}"));
    }
    Ok(())
}

fn parse_port_number(text: &str, what: &str, port: &str) -> Result<u16, String> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid port {port:?}: {what} must be a number"));
    }
    match text.parse::<u16>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("invalid port {port:?}: {what} must be 1-65535")),
    }
}

/// Validates one `ports` entry. Returns nothing; callers rebuild the argv from the
/// original string, which is already known to be well-formed.
pub fn validate_port(port: &str) -> Result<(), String> {
    let (spec, proto) = match port.split_once('/') {
        Some((spec, proto)) => (spec, Some(proto)),
        None => (port, None),
    };
    if let Some(proto) = proto {
        if proto != "tcp" && proto != "udp" {
            return Err(format!(
                "invalid port {port:?}: protocol must be tcp or udp"
            ));
        }
    }
    let parts: Vec<&str> = spec.split(':').collect();
    match parts.as_slice() {
        [host, container] => {
            parse_port_number(host, "host port", port)?;
            parse_port_number(container, "container port", port)?;
        }
        [address, host, container] => {
            address
                .parse::<Ipv4Addr>()
                .map_err(|_| format!("invalid port {port:?}: bind address must be IPv4"))?;
            parse_port_number(host, "host port", port)?;
            parse_port_number(container, "container port", port)?;
        }
        _ => return Err(format!("invalid port {port:?}: expected HOST:CONTAINER")),
    }
    Ok(())
}

/// Environment keys: `[A-Za-z_][A-Za-z0-9_]*`.
pub fn validate_env_key(key: &str) -> Result<(), String> {
    let mut chars = key.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if key.is_empty() || key.len() > MAX_ENV_KEY_LEN || !first_ok || !rest_ok {
        return Err(format!("invalid environment variable name {key:?}"));
    }
    Ok(())
}

/// Environment values: printable text, no control characters (newlines included).
pub fn validate_env_value(key: &str, value: &str) -> Result<(), String> {
    if value.len() > MAX_ENV_VALUE_LEN || value.chars().any(|c| c.is_control()) {
        return Err(format!(
            "invalid value for {key}: must be at most {MAX_ENV_VALUE_LEN} bytes with no control characters"
        ));
    }
    Ok(())
}

/// Validates every field of a service.
pub fn validate_service(service: &Service) -> Result<(), String> {
    project::validate_slug("service name", &service.name, 32)?;
    validate_image(&service.image).map_err(|e| format!("service {}: {e}", service.name))?;
    for port in &service.ports {
        validate_port(port).map_err(|e| format!("service {}: {e}", service.name))?;
    }
    for (key, value) in &service.env {
        validate_env_key(key).map_err(|e| format!("service {}: {e}", service.name))?;
        validate_env_value(key, value).map_err(|e| format!("service {}: {e}", service.name))?;
    }
    Ok(())
}

/// Podman container name for a service: `skew-<project>-<id>-<service>`,
/// where `<id>` is the first 8 hex digits of the SHA-256 of the canonical
/// project directory. Without it, two copies of a project (a restored copy
/// next to its original) would share containers, and `skew stop` in one
/// would stop the other's.
pub fn container_name(project: &str, root: &std::path::Path, service: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(root.as_os_str().as_encoded_bytes());
    let id: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("skew-{project}-{id}-{service}")
}

/// Argv for `podman run -d ...` (without the program name). Validates first.
/// Ports without an address are published on 127.0.0.1 only: Podman's own
/// default is every interface, which would put a dev database (and its
/// password) on the local network. An explicit address is kept as written.
pub fn publish_spec(port: &str) -> String {
    if port.matches(':').count() >= 2 {
        port.to_string()
    } else {
        format!("127.0.0.1:{port}")
    }
}

pub fn podman_run_args(
    project: &Project,
    root: &std::path::Path,
    service: &Service,
) -> Result<Vec<String>, String> {
    validate_service(service)?;
    let mut args = vec![
        "run".to_string(),
        "-d".to_string(),
        "--name".to_string(),
        container_name(&project.name, root, &service.name),
    ];
    for port in &service.ports {
        args.push("-p".to_string());
        args.push(publish_spec(port));
    }
    for (key, value) in &service.env {
        args.push("-e".to_string());
        args.push(format!("{key}={value}"));
    }
    args.push(service.image.clone());
    Ok(args)
}

/// Argv for `podman rm -f <container>` (without the program name).
pub fn podman_rm_args(
    project: &Project,
    root: &std::path::Path,
    service: &Service,
) -> Result<Vec<String>, String> {
    validate_service(service)?;
    Ok(vec![
        "rm".to_string(),
        "-f".to_string(),
        container_name(&project.name, root, &service.name),
    ])
}

/// `podman container inspect` argv printing only the container's state
/// (running, exited, ...). Podman exits non-zero when the container does not exist.
pub fn podman_state_args(
    project: &Project,
    root: &std::path::Path,
    service: &Service,
) -> Result<Vec<String>, String> {
    validate_service(service)?;
    Ok(vec![
        "container".to_string(),
        "inspect".to_string(),
        "--format".to_string(),
        "{{.State.Status}}".to_string(),
        container_name(&project.name, root, &service.name),
    ])
}

/// `pkcon install` argv for the given toolchains' Debian packages, deduplicated
/// and in order. pkcon (PackageKit) asks for confirmation and polkit asks for
/// the admin password; skew itself never runs as root. `yes` adds `-y`
/// (no confirmation question).
pub fn pkcon_install_args(toolchains: &[crate::project::Toolchain], yes: bool) -> Vec<String> {
    let mut args = Vec::new();
    if yes {
        args.push("-y".to_string());
    }
    args.push("install".to_string());
    for toolchain in toolchains {
        for package in toolchain.debian_packages() {
            if !args.iter().any(|a| a == package) {
                args.push((*package).to_string());
            }
        }
    }
    args
}

/// `args` with every `-e KEY=VALUE` value hidden, for error messages: they can
/// end up in logs or on screen.
pub fn redact_env(args: &[String]) -> Vec<String> {
    let mut previous_was_e = false;
    args.iter()
        .map(|arg| {
            let shown = match arg.split_once('=') {
                Some((key, _)) if previous_was_e => format!("{key}=***"),
                _ => arg.clone(),
            };
            previous_was_e = arg == "-e";
            shown
        })
        .collect()
}

/// Finds an executable named `program` in the given PATH value.
pub fn find_in_path(program: &str, path_var: Option<&OsString>) -> Option<PathBuf> {
    let path_var = path_var?;
    std::env::split_paths(path_var)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str) -> Service {
        Service {
            name: name.into(),
            image: "docker.io/library/postgres:16".into(),
            ports: vec!["5432:5432".into()],
            env: BTreeMap::from([("POSTGRES_PASSWORD".to_string(), "dev".to_string())]),
        }
    }

    fn project(name: &str) -> Project {
        Project {
            name: name.into(),
            toolchains: vec![],
            services: vec![],
            created: "2026-12-23".into(),
        }
    }

    #[test]
    fn copies_of_a_project_get_their_own_containers() {
        let a = container_name("shop", std::path::Path::new("/home/a/shop"), "db");
        let b = container_name(
            "shop",
            std::path::Path::new("/home/a/shop-restored/shop"),
            "db",
        );
        assert_ne!(a, b);
        assert!(a.starts_with("skew-shop-") && a.ends_with("-db"));
    }

    #[test]
    fn image_validation() {
        assert!(validate_image("docker.io/library/postgres:16").is_ok());
        assert!(validate_image("ghcr.io/x/y@sha256:abc").is_ok());
        assert!(validate_image("").is_err());
        assert!(validate_image("-v/etc:/etc").is_err());
        assert!(validate_image("postgres 16").is_err());
        assert!(validate_image("postgres;rm").is_err());
        assert!(validate_image("$(id)").is_err());
        assert!(validate_image(&"a".repeat(256)).is_err());
    }

    #[test]
    fn port_validation() {
        assert!(validate_port("5432:5432").is_ok());
        assert!(validate_port("127.0.0.1:8080:80/tcp").is_ok());
        assert!(validate_port("53:53/udp").is_ok());
        assert!(validate_port("5432").is_err());
        assert!(validate_port("0:80").is_err());
        assert!(validate_port("70000:80").is_err());
        assert!(validate_port("+80:80").is_err());
        assert!(validate_port("80:80/sctp").is_err());
        assert!(validate_port("localhost:80:80").is_err());
        assert!(validate_port("1:2:3:4").is_err());
        assert!(validate_port("80:80 ").is_err());
    }

    #[test]
    fn env_validation() {
        assert!(validate_env_key("POSTGRES_PASSWORD").is_ok());
        assert!(validate_env_key("_X1").is_ok());
        assert!(validate_env_key("1X").is_err());
        assert!(validate_env_key("A=B").is_err());
        assert!(validate_env_key("A-B").is_err());
        assert!(validate_env_value("K", "plain value").is_ok());
        assert!(validate_env_value("K", "line\nbreak").is_err());
        assert!(validate_env_value("K", "nul\0").is_err());
    }

    #[test]
    fn service_validation_names_the_service() {
        let mut bad = service("db");
        bad.ports = vec!["nope".into()];
        let err = validate_service(&bad).unwrap_err();
        assert!(err.contains("service db"), "{err}");
        assert!(validate_service(&service("Bad Name")).is_err());
    }

    #[test]
    fn run_argv_is_exact_and_ordered() {
        let args = podman_run_args(
            &project("shop"),
            std::path::Path::new("/p/shop"),
            &service("db"),
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "run",
                "-d",
                "--name",
                "skew-shop-ec782dce-db",
                "-p",
                "127.0.0.1:5432:5432",
                "-e",
                "POSTGRES_PASSWORD=dev",
                "docker.io/library/postgres:16",
            ]
        );
    }

    #[test]
    fn ports_default_to_loopback_and_keep_explicit_addresses() {
        assert_eq!(publish_spec("8080:80"), "127.0.0.1:8080:80");
        assert_eq!(publish_spec("8080:80/udp"), "127.0.0.1:8080:80/udp");
        assert_eq!(publish_spec("0.0.0.0:8080:80"), "0.0.0.0:8080:80");
    }

    #[test]
    fn pkcon_argv_lists_packages_once_in_order() {
        use crate::project::Toolchain;
        assert_eq!(
            pkcon_install_args(
                &[Toolchain::Rust, Toolchain::Python, Toolchain::Rust],
                false
            ),
            vec![
                "install",
                "cargo",
                "rustc",
                "python3",
                "python3-venv",
                "python3-pip"
            ]
        );
        assert_eq!(pkcon_install_args(&[], false), vec!["install"]);
    }

    #[test]
    fn pkcon_yes_skips_the_question() {
        use crate::project::Toolchain;
        assert_eq!(
            pkcon_install_args(&[Toolchain::Go], true),
            vec!["-y", "install", "golang-go"]
        );
    }

    #[test]
    fn error_argv_hides_env_values() {
        let args = ["run", "-e", "PASSWORD=a b=c", "--name", "x=y"].map(String::from);
        assert_eq!(
            redact_env(&args),
            ["run", "-e", "PASSWORD=***", "--name", "x=y"]
        );
    }

    #[test]
    fn state_argv_is_exact() {
        assert_eq!(
            podman_state_args(
                &project("shop"),
                std::path::Path::new("/p/shop"),
                &service("db")
            )
            .unwrap(),
            vec![
                "container",
                "inspect",
                "--format",
                "{{.State.Status}}",
                "skew-shop-ec782dce-db"
            ]
        );
    }

    #[test]
    fn run_argv_keeps_hostile_values_as_single_arguments() {
        let mut svc = service("db");
        svc.env.insert("A".into(), "x; rm -rf /".into());
        let args =
            podman_run_args(&project("shop"), std::path::Path::new("/p/shop"), &svc).unwrap();
        assert!(args.contains(&"A=x; rm -rf /".to_string()));
        assert_eq!(args.iter().filter(|a| a.as_str() == "-e").count(), 2);
    }

    #[test]
    fn run_argv_refuses_invalid_service() {
        let mut svc = service("db");
        svc.image = "--privileged".into();
        assert!(podman_run_args(&project("shop"), std::path::Path::new("/p/shop"), &svc).is_err());
    }

    #[test]
    fn rm_argv() {
        assert_eq!(
            podman_rm_args(
                &project("shop"),
                std::path::Path::new("/p/shop"),
                &service("db")
            )
            .unwrap(),
            vec!["rm", "-f", "skew-shop-ec782dce-db"]
        );
    }

    #[test]
    fn path_lookup_finds_only_files() {
        let dir = tempfile::tempdir().unwrap();
        let path_var = std::env::join_paths([dir.path()]).unwrap();
        assert!(find_in_path("podman", Some(&path_var)).is_none());
        std::fs::create_dir(dir.path().join("podman")).unwrap();
        assert!(find_in_path("podman", Some(&path_var)).is_none());
        std::fs::remove_dir(dir.path().join("podman")).unwrap();
        std::fs::write(dir.path().join("podman"), "").unwrap();
        assert_eq!(
            find_in_path("podman", Some(&path_var)),
            Some(dir.path().join("podman"))
        );
        assert!(find_in_path("podman", None).is_none());
    }
}
