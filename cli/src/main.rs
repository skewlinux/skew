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
//! skew open [DIR] [--no-terminal] # services (if trusted) + terminal in the project
//! skew stop [DIR]               # services down
//! skew export [DIR] [-o FILE]   # .tar.gz without build output and caches
//! skew restore ARCHIVE [DEST]   # unpack into a new directory; never trusted
//! skew toolchains list [DIR]   # installed or missing, with Debian packages
//! skew toolchains install [DIR] # pkcon install of the missing ones (PackageKit + polkit)
//! ```
//!
//! Not yet implemented (designed in ROADMAP M8): `open`, `stop`, `export`, `restore`.

mod archive;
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
    /// Start the project: services (if trusted) and a terminal in its directory.
    Open {
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Do not open a terminal.
        #[arg(long)]
        no_terminal: bool,
    },
    /// Stop the project's services.
    Stop {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Pack the project into a .tar.gz without build output and caches.
    Export {
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Archive path (default: ./<name>-<date>.tar.gz).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Unpack an exported project into a new directory (not trusted).
    Restore {
        archive: PathBuf,
        /// Destination (default: ./<project directory name>); must not exist.
        dest: Option<PathBuf>,
    },
    /// Check and install the project's toolchains (Debian packages via PackageKit).
    Toolchains {
        #[command(subcommand)]
        action: ToolchainsAction,
    },
}

#[derive(Subcommand)]
enum ToolchainsAction {
    /// Show each toolchain, whether it is installed and its Debian packages.
    List {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Install missing toolchains with pkcon (asks for confirmation and the admin password).
    Install {
        #[arg(default_value = ".")]
        dir: PathBuf,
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
        Command::Open { dir, no_terminal } => {
            commands::open(&dir, &trust::store_path()?, no_terminal)
        }
        Command::Stop { dir } => commands::stop(&dir, &trust::store_path()?),
        Command::Export { dir, output } => commands::export(&dir, output.as_deref()),
        Command::Restore { archive, dest } => commands::restore(&archive, dest.as_deref()),
        Command::Toolchains { action } => match action {
            ToolchainsAction::List { dir } => commands::toolchains_list(&dir),
            ToolchainsAction::Install { dir } => commands::toolchains_install(&dir),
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
