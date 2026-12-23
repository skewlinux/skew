//! Command implementations. Each returns the text to print, so they can be tested.

use crate::project::{self, Project, Toolchain, PROJECT_DIR, PROJECT_FILE};
use crate::services::{self, Service};
use crate::trust;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

/// `skew init`: creates `DIR/.skew/project.toml`. Refuses to overwrite without `force`.
/// Toolchains are taken from `requested`, or detected from manifests when none are given.
pub fn init(
    dir: &Path,
    name: Option<&str>,
    requested: &[Toolchain],
    force: bool,
) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let root = fs::canonicalize(dir).map_err(|e| format!("cannot open {}: {e}", dir.display()))?;
    let file = root.join(PROJECT_DIR).join(PROJECT_FILE);
    if file.exists() && !force {
        return Err(format!(
            "{} already exists; use --force to overwrite it",
            file.display()
        ));
    }

    let name = match name {
        Some(name) => name.to_string(),
        None => root
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("cannot derive a project name from the directory; pass --name")?
            .to_string(),
    };

    let toolchains = if requested.is_empty() {
        project::detect_toolchains(&root)
    } else {
        let mut unique: Vec<Toolchain> = Vec::new();
        for toolchain in requested {
            if !unique.contains(toolchain) {
                unique.push(*toolchain);
            }
        }
        unique
    };

    let project = Project {
        name,
        toolchains: toolchains.clone(),
        services: Vec::new(),
        created: project::today_utc(),
    };
    project.validate()?;
    fs::create_dir_all(file.parent().expect("project file has a parent"))
        .map_err(|e| format!("cannot create {}: {e}", PROJECT_DIR))?;
    fs::write(&file, project.to_toml()?)
        .map_err(|e| format!("cannot write {}: {e}", file.display()))?;

    let mut out = String::new();
    let _ = writeln!(out, "created {}", file.display());
    let _ = writeln!(out, "name: {}", project.name);
    if toolchains.is_empty() {
        let _ = writeln!(
            out,
            "toolchains: none detected (pass --toolchain to set them)"
        );
    } else {
        let names: Vec<&str> = toolchains.iter().map(|t| t.as_str()).collect();
        let _ = writeln!(out, "toolchains: {}", names.join(", "));
    }
    Ok(out)
}

/// `skew status`: the project file, toolchain binaries on PATH, trust and podman.
pub fn status(dir: &Path, store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let text = fs::read_to_string(project::project_file_path(&loaded.root))
        .map_err(|e| format!("cannot read project file: {e}"))?;
    let path_var = std::env::var_os("PATH");
    let mut out = String::new();
    let _ = writeln!(out, "project: {}", loaded.root.display());
    let _ = writeln!(out, "--- {PROJECT_DIR}/{PROJECT_FILE} ---");
    out.push_str(&text);
    if !text.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "--- ---");
    let _ = writeln!(
        out,
        "trust: {}",
        trust::check(store_path, &loaded)?.describe()
    );
    if loaded.project.toolchains.is_empty() {
        let _ = writeln!(out, "toolchains: none");
    }
    for toolchain in &loaded.project.toolchains {
        let binary = toolchain.binary();
        let found = match services::find_in_path(binary, path_var.as_ref()) {
            Some(p) => format!("found at {}", p.display()),
            None => "NOT on PATH".to_string(),
        };
        let _ = writeln!(out, "toolchain {}: {binary} {found}", toolchain.as_str());
    }
    match services::find_in_path("podman", path_var.as_ref()) {
        Some(p) => {
            let _ = writeln!(out, "podman: found at {}", p.display());
        }
        None => {
            let _ = writeln!(out, "podman: NOT installed (services need it)");
        }
    }
    let _ = writeln!(out, "services: {}", loaded.project.services.len());
    Ok(out)
}

/// `skew trust`: records trust for the current `project.toml` and lists what it approves.
pub fn trust_project(dir: &Path, store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    trust::trust(store_path, &loaded)?;
    let mut out = String::new();
    let _ = writeln!(out, "trusted {}", loaded.root.display());
    let _ = writeln!(out, "sha256: {}", loaded.sha256);
    let _ = writeln!(
        out,
        "approved services ({}):",
        loaded.project.services.len()
    );
    out.push_str(&describe_services(&loaded.project.services));
    Ok(out)
}

/// `skew untrust`: removes the trust entry for the project.
pub fn untrust_project(dir: &Path, store_path: &Path) -> Result<String, String> {
    // The project file may be gone already; fall back to the directory itself.
    let root = match project::find_root(dir)? {
        Some(root) => root,
        None => fs::canonicalize(dir)
            .map_err(|e| format!("cannot open project directory {}: {e}", dir.display()))?,
    };
    if trust::untrust(store_path, &root)? {
        Ok(format!("untrusted {}\n", root.display()))
    } else {
        Ok(format!("{} was not trusted\n", root.display()))
    }
}

/// `skew services list`: reads only; runs nothing.
pub fn services_list(dir: &Path, store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "trust: {}",
        trust::check(store_path, &loaded)?.describe()
    );
    out.push_str(&describe_services(&loaded.project.services));
    Ok(out)
}

/// `skew services up`: starts every service with `podman run -d`. Requires trust.
pub fn services_up(dir: &Path, store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    trust::require_trusted(store_path, &loaded)?;
    let podman = require_podman()?;
    if loaded.project.services.is_empty() {
        return Ok("no services defined\n".to_string());
    }
    let mut out = String::new();
    for service in &loaded.project.services {
        let name = services::container_name(&loaded.project.name, &service.name);
        // Safe to repeat: a running container is left alone; a stopped one is
        // recreated so it picks up the current image, ports and env.
        match container_state(&podman, &loaded.project, service)? {
            Some(state) if state == "running" => {
                let _ = writeln!(out, "{name} already running");
                continue;
            }
            Some(_) => run_podman(
                &podman,
                &services::podman_rm_args(&loaded.project, service)?,
            )?,
            None => {}
        }
        let args = services::podman_run_args(&loaded.project, service)?;
        run_podman(&podman, &args)?;
        let _ = writeln!(out, "started {name}");
    }
    Ok(out)
}

/// The container's state (`running`, `exited`, ...), or `None` if it does not exist.
fn container_state(
    podman: &Path,
    project: &Project,
    service: &Service,
) -> Result<Option<String>, String> {
    let args = services::podman_state_args(project, service)?;
    let output = Command::new(podman)
        .args(&args)
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", podman.display()))?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string()))
}

/// `skew services down`: removes the project's service containers. Needs no
/// trust: stopping runs nothing from the project, and only containers named
/// `skew-<project>-<service>` (validated names) are removed.
pub fn services_down(dir: &Path, _store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let podman = require_podman()?;
    if loaded.project.services.is_empty() {
        return Ok("no services defined\n".to_string());
    }
    let mut out = String::new();
    for service in &loaded.project.services {
        let args = services::podman_rm_args(&loaded.project, service)?;
        run_podman(&podman, &args)?;
        let _ = writeln!(
            out,
            "removed {}",
            services::container_name(&loaded.project.name, &service.name)
        );
    }
    Ok(out)
}

fn require_podman() -> Result<std::path::PathBuf, String> {
    services::find_in_path("podman", std::env::var_os("PATH").as_ref()).ok_or_else(|| {
        "podman is not installed or not on PATH; install the podman package to run services"
            .to_string()
    })
}

/// `skew services status`: each service's container state. Reads only, so it
/// needs no trust.
pub fn services_status(dir: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    if loaded.project.services.is_empty() {
        return Ok("no services defined\n".to_string());
    }
    let podman = require_podman()?;
    let mut out = String::new();
    for service in &loaded.project.services {
        let state = container_state(&podman, &loaded.project, service)?
            .unwrap_or_else(|| "not created".to_string());
        let _ = writeln!(
            out,
            "{}  {}  {}",
            service.name,
            services::container_name(&loaded.project.name, &service.name),
            state
        );
    }
    Ok(out)
}

/// Runs podman with an argv array. No shell is involved.
fn run_podman(podman: &Path, args: &[String]) -> Result<(), String> {
    let status = Command::new(podman)
        .args(args)
        .status()
        .map_err(|e| format!("cannot run {}: {e}", podman.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("podman {} failed ({status})", args.join(" ")))
    }
}

fn describe_services(services: &[Service]) -> String {
    if services.is_empty() {
        return "no services defined\n".to_string();
    }
    let mut out = String::new();
    for service in services {
        let ports = if service.ports.is_empty() {
            "-".to_string()
        } else {
            service.ports.join(",")
        };
        let env_keys: Vec<&str> = service.env.keys().map(String::as_str).collect();
        let env = if env_keys.is_empty() {
            "-".to_string()
        } else {
            env_keys.join(",")
        };
        let _ = writeln!(
            out,
            "{}  image={}  ports={}  env-keys={}",
            service.name, service.image, ports, env
        );
    }
    out
}
