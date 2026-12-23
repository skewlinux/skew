//! Command implementations. Each returns the text to print, so they can be tested.

use crate::archive;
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
/// With `expected_sha256`, refuses if the file is no longer the one that was
/// reviewed (a front end shows the services first and trusts later).
pub fn trust_project(
    dir: &Path,
    store_path: &Path,
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    let loaded = project::load(dir)?;
    if expected_sha256.is_some_and(|expected| expected != loaded.sha256) {
        return Err("project.toml changed since it was reviewed; review it again".to_string());
    }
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
        let name = services::container_name(&loaded.project.name, &loaded.root, &service.name);
        // Safe to repeat: a running container is left alone; a stopped one is
        // recreated so it picks up the current image, ports and env.
        match container_state(&podman, &loaded.project, &loaded.root, service)? {
            Some(state) if state == "running" => {
                let _ = writeln!(out, "{name} already running");
                continue;
            }
            Some(_) => run_podman(
                &podman,
                &services::podman_rm_args(&loaded.project, &loaded.root, service)?,
            )?,
            None => {}
        }
        let args = services::podman_run_args(&loaded.project, &loaded.root, service)?;
        run_podman(&podman, &args)?;
        let _ = writeln!(out, "started {name}");
    }
    Ok(out)
}

/// The container's state (`running`, `exited`, ...), or `None` if it does not exist.
pub(crate) fn container_state(
    podman: &Path,
    project: &Project,
    root: &Path,
    service: &Service,
) -> Result<Option<String>, String> {
    let args = services::podman_state_args(project, root, service)?;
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
/// `skew-<project>-<id>-<service>` (validated names) are removed.
pub fn services_down(dir: &Path, _store_path: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let podman = require_podman()?;
    if loaded.project.services.is_empty() {
        return Ok("no services defined\n".to_string());
    }
    let mut out = String::new();
    for service in &loaded.project.services {
        let name = services::container_name(&loaded.project.name, &loaded.root, &service.name);
        if container_state(&podman, &loaded.project, &loaded.root, service)?.is_none() {
            let _ = writeln!(out, "{name} not running");
            continue;
        }
        run_podman(
            &podman,
            &services::podman_rm_args(&loaded.project, &loaded.root, service)?,
        )?;
        let _ = writeln!(out, "removed {name}");
    }
    Ok(out)
}

pub(crate) fn require_podman() -> Result<std::path::PathBuf, String> {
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
        let state = container_state(&podman, &loaded.project, &loaded.root, service)?
            .unwrap_or_else(|| "not created".to_string());
        let _ = writeln!(
            out,
            "{}  {}  {}",
            service.name,
            services::container_name(&loaded.project.name, &loaded.root, &service.name),
            state
        );
    }
    Ok(out)
}

/// Toolchains of the project whose binary is not on PATH.
pub(crate) fn missing_toolchains(project: &Project) -> Vec<Toolchain> {
    let path = std::env::var_os("PATH");
    project
        .toolchains
        .iter()
        .copied()
        .filter(|t| services::find_in_path(t.binary(), path.as_ref()).is_none())
        .collect()
}

/// `skew toolchains list`: each toolchain, whether it is installed and which
/// Debian packages provide it.
pub fn toolchains_list(dir: &Path) -> Result<String, String> {
    let loaded = project::load(dir)?;
    if loaded.project.toolchains.is_empty() {
        return Ok("no toolchains in this project (skew init --toolchain ...)\n".to_string());
    }
    let missing = missing_toolchains(&loaded.project);
    let mut out = String::new();
    for toolchain in &loaded.project.toolchains {
        let state = if missing.contains(toolchain) {
            "missing"
        } else {
            "installed"
        };
        let _ = writeln!(
            out,
            "{:<7} {:<9} {} (packages: {})",
            toolchain.as_str(),
            state,
            toolchain.binary(),
            toolchain.debian_packages().join(" ")
        );
    }
    if !missing.is_empty() {
        let _ = writeln!(
            out,
            "install the missing ones with `skew toolchains install`"
        );
    }
    Ok(out)
}

/// `skew toolchains install`: installs the Debian packages of missing
/// toolchains through PackageKit (`pkcon install`), which asks for
/// confirmation and, through polkit, for the admin password. Needs no trust:
/// the packages come from Skew's fixed list, not from the project file. `yes`
/// skips pkcon's question, for front ends that have already asked.
pub fn toolchains_install(dir: &Path, yes: bool) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let missing = missing_toolchains(&loaded.project);
    if missing.is_empty() {
        return Ok("all toolchains of this project are installed\n".to_string());
    }
    let pkcon =
        services::find_in_path("pkcon", std::env::var_os("PATH").as_ref()).ok_or_else(|| {
            "pkcon is not installed; install the packagekit-tools package".to_string()
        })?;
    let args = services::pkcon_install_args(&missing, yes);
    let status = Command::new(&pkcon)
        .args(&args)
        .status()
        .map_err(|e| format!("cannot run {}: {e}", pkcon.display()))?;
    if !status.success() {
        return Err(format!("pkcon {} failed ({status})", args.join(" ")));
    }
    let still = missing_toolchains(&loaded.project);
    if still.is_empty() {
        Ok("toolchains installed\n".to_string())
    } else {
        let names: Vec<&str> = still.iter().map(|t| t.as_str()).collect();
        Err(format!("still missing after install: {}", names.join(", ")))
    }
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
        Err(format!(
            "podman {} failed ({status})",
            services::redact_env(args).join(" ")
        ))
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

fn require_tool(program: &str, package: &str) -> Result<std::path::PathBuf, String> {
    services::find_in_path(program, std::env::var_os("PATH").as_ref())
        .ok_or_else(|| format!("{program} is not installed; install the {package} package"))
}

fn run_capture(program: &Path, args: &[String]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} {} failed: {}",
            program.display(),
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `skew export`: the project as `<name>-<date>.tar.gz` (or `output`), without
/// build output and dependency caches. Refuses to overwrite an existing file.
pub fn export(dir: &Path, output: Option<&Path>) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let tar = require_tool("tar", "tar")?;
    let parent = loaded
        .root
        .parent()
        .ok_or_else(|| "cannot export the filesystem root".to_string())?;
    let name = loaded
        .root
        .file_name()
        .ok_or_else(|| "project directory has no name".to_string())?
        .to_string_lossy()
        .into_owned();
    let archive = match output {
        Some(path) => path.to_path_buf(),
        None => std::env::current_dir()
            .map_err(|e| format!("cannot read the current directory: {e}"))?
            .join(format!(
                "{}-{}.tar.gz",
                loaded.project.name,
                project::today_utc()
            )),
    };
    if archive.exists() {
        return Err(format!("{} already exists", archive.display()));
    }
    if archive.starts_with(&loaded.root) {
        return Err("write the archive outside the project directory".to_string());
    }
    run_capture(&tar, &archive::export_args(parent, &name, &archive))?;
    Ok(format!(
        "exported {} to {}\nleft out: {}\n",
        loaded.root.display(),
        archive.display(),
        archive::EXCLUDED_DIRS.join(", ")
    ))
}

/// `skew restore`: unpacks an export into `dest` (default: `./<top-level
/// directory>`), which must not exist. The restored project is not trusted.
pub fn restore(archive_path: &Path, dest: Option<&Path>) -> Result<String, String> {
    let tar = require_tool("tar", "tar")?;
    let listing = run_capture(&tar, &archive::list_args(archive_path))?;
    let members: Vec<String> = listing.lines().map(str::to_string).collect();
    let top = archive::check_members(&members)?;
    let dest = match dest {
        Some(path) => path.to_path_buf(),
        None => std::env::current_dir()
            .map_err(|e| format!("cannot read the current directory: {e}"))?
            .join(&top),
    };
    if dest.exists() {
        return Err(format!(
            "{} already exists; choose another destination",
            dest.display()
        ));
    }
    let dest_parent = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    // Extract into a fresh directory next to the destination, then move the
    // project into place, so a failed extraction leaves nothing half-restored.
    let staging = dest_parent.join(format!(".skew-restore-{}", std::process::id()));
    fs::create_dir(&staging).map_err(|e| format!("cannot create {}: {e}", staging.display()))?;
    let result = run_capture(&tar, &archive::extract_args(archive_path, &staging)).and_then(|_| {
        fs::rename(staging.join(&top), &dest)
            .map_err(|e| format!("cannot move the project to {}: {e}", dest.display()))
    });
    let _ = fs::remove_dir_all(&staging);
    result?;
    let loaded = project::load(&dest)?;
    Ok(format!(
        "restored {} to {}\nnot trusted: review .skew/project.toml, then run `skew trust {}`\n",
        loaded.project.name,
        loaded.root.display(),
        loaded.root.display()
    ))
}

/// The terminal `skew open` starts: $TERMINAL, then foot (Skew's default),
/// then Debian's x-terminal-emulator alternative.
fn find_terminal() -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH");
    std::env::var("TERMINAL")
        .ok()
        .filter(|t| !t.is_empty() && !t.contains('/') && !t.contains(' '))
        .and_then(|t| services::find_in_path(&t, path.as_ref()))
        .or_else(|| services::find_in_path("foot", path.as_ref()))
        .or_else(|| services::find_in_path("x-terminal-emulator", path.as_ref()))
}

/// `skew open`: starts the project's services if it is trusted (otherwise
/// says why not), reports missing toolchains, and opens a terminal in the
/// project directory unless `no_terminal`.
pub fn open(dir: &Path, store_path: &Path, no_terminal: bool) -> Result<String, String> {
    let loaded = project::load(dir)?;
    let mut out = format!(
        "project {} ({})\n",
        loaded.project.name,
        loaded.root.display()
    );
    let missing = missing_toolchains(&loaded.project);
    if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|t| t.as_str()).collect();
        let _ = writeln!(
            out,
            "missing toolchains: {} (run `skew toolchains install`)",
            names.join(", ")
        );
    }
    if !loaded.project.services.is_empty() {
        match trust::require_trusted(store_path, &loaded) {
            Ok(()) => out.push_str(&services_up(&loaded.root, store_path)?),
            Err(why) => {
                let _ = writeln!(out, "services not started: {why}");
            }
        }
    }
    if !no_terminal {
        let terminal = find_terminal()
            .ok_or_else(|| format!("{out}no terminal found (set TERMINAL or install foot)"))?;
        Command::new(&terminal)
            .current_dir(&loaded.root)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", terminal.display()))?;
        let _ = writeln!(
            out,
            "opened {} in {}",
            terminal.display(),
            loaded.root.display()
        );
    }
    Ok(out)
}

/// `skew stop`: stops the project's services (same as `skew services down`).
pub fn stop(dir: &Path, store_path: &Path) -> Result<String, String> {
    services_down(dir, store_path)
}
