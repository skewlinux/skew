//! `skew`: project files, trust and Podman services (M8 v0, D-024).
//!
//! ```text
//! Commands other than init find the project from DIR or any parent (like git).
//! skew init [DIR] [--name N] [--toolchain rust|go|node|python]... [--force]
//! skew status [DIR]
//! skew trust [DIR]          # review services, then approve this exact project.toml
//! skew untrust [DIR]
//! skew services list [DIR]
//! skew services up [DIR]    # trusted projects only; podman run -d per service
//! skew services down [DIR]  # podman rm -f per service (no trust needed)
//! skew services status [DIR] # container state per service (reads only)
//! ```
//!
//! Not yet implemented (designed in ROADMAP M8): `open`, `stop`, `export`, `restore`.

mod commands;
mod project;
mod services;
mod trust;

use clap::{Parser, Subcommand};
use project::Toolchain;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "skew",
    version,
    about = "Skew project tool: projects, trust and services"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create DIR/.skew/project.toml.
    Init {
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Project name (default: the directory name).
        #[arg(long)]
        name: Option<String>,
        /// Toolchain to declare; repeatable. Detected from manifests when omitted.
        #[arg(long = "toolchain", value_enum)]
        toolchains: Vec<Toolchain>,
        /// Overwrite an existing project.toml.
        #[arg(long)]
        force: bool,
    },
    /// Show the project file, toolchains, trust and podman.
    Status {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Trust the current project.toml (lists the services it approves).
    Trust {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Remove trust for a project.
    Untrust {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Manage the project's Podman services.
    Services {
        #[command(subcommand)]
        action: ServicesAction,
    },
}

#[derive(Subcommand)]
enum ServicesAction {
    /// List services (reads only).
    List {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Start services with podman (trusted projects only).
    Up {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Remove the project's service containers with podman (no trust needed).
    Down {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Show each service container's state (reads only).
    Status {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
}

fn run(cli: Cli) -> Result<String, String> {
    match cli.command {
        Command::Init {
            dir,
            name,
            toolchains,
            force,
        } => commands::init(&dir, name.as_deref(), &toolchains, force),
        Command::Status { dir } => commands::status(&dir, &trust::store_path()?),
        Command::Trust { dir } => commands::trust_project(&dir, &trust::store_path()?),
        Command::Untrust { dir } => commands::untrust_project(&dir, &trust::store_path()?),
        Command::Services { action } => match action {
            ServicesAction::List { dir } => commands::services_list(&dir, &trust::store_path()?),
            ServicesAction::Up { dir } => commands::services_up(&dir, &trust::store_path()?),
            ServicesAction::Down { dir } => commands::services_down(&dir, &trust::store_path()?),
            ServicesAction::Status { dir } => commands::services_status(&dir),
        },
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("skew: {message}");
            ExitCode::FAILURE
        }
    }
}
