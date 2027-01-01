use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "rproj",
    version,
    about = "Guided bootstrap-to-game-dev CLI for Roblox projects"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Show every command rproj runs and all of its output. Without this,
    /// sub-process output is only shown when something fails.
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Inspect local Roblox Studio plugins and the catalog without changing files
    Plugins {
        #[command(subcommand)]
        action: PluginCommand,
    },
    /// Check public releases for this project's Wally dependencies and Rokit pins
    Updates {
        /// Project directory. Defaults to the current directory.
        path: Option<std::path::PathBuf>,
        /// Emit the versioned update report for automation
        #[arg(long)]
        json: bool,
    },
    /// Open the desktop workbench, optionally at a project directory
    App {
        /// Project directory to open in the desktop
        path: Option<std::path::PathBuf>,
    },
    /// Inspect this project's actual configuration without changing files or running tools
    Inspect {
        /// Project directory. Defaults to the current directory.
        path: Option<std::path::PathBuf>,
        /// Emit a versioned JSON snapshot for automation
        #[arg(long)]
        json: bool,
    },
    /// Install and configure every tool rproj knows about (Git, VS Code, Roblox Studio,
    /// Blender, Rojo, Wally, Selene, StyLua, Studio plugins, editor extensions...)
    ///
    /// With a tool name, sets that one tool up in the current project instead:
    /// pins it, writes its config, and explains the steps that need a human.
    Setup {
        /// A tool to set up in this project, e.g. `asphalt`. Omit for
        /// machine-wide setup.
        tool: Option<String>,
    },
    /// Scaffold a new Roblox project under your RobloxProjects folder
    New {
        /// Project name / folder name under RobloxProjects
        name: String,
        /// Re-ask the machine setup questions (system apps, CLI tools,
        /// plugins, extensions). Normally these are skipped once your
        /// machine is set up.
        #[arg(long)]
        reconfigure: bool,
        /// Reuse a saved package setup instead of picking packages
        /// (see --save-setup). `rproj info` lists what's saved.
        #[arg(long, value_name = "SETUP")]
        like: Option<String>,
        /// Save this project's package selection and workflow under a
        /// name, so a later `rproj new ... --like <name>` reuses it.
        #[arg(long, value_name = "NAME")]
        save_setup: Option<String>,
    },
    /// Configure a tool in the current project, or the global project template
    Configure {
        /// Tool key to configure (stylua, selene, luau-lsp...), or `project`
        /// for the tree future projects inherit. Omit to pick from a list.
        key: Option<String>,
    },
    /// Re-apply rproj's generated config to an existing project, so it
    /// picks up fixes made since it was scaffolded
    Upgrade {
        /// Apply without asking for confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Resume the dev loop in the current project: install anything missing,
    /// then start the Rojo sourcemap watcher
    Watch {
        #[command(subcommand)]
        action: Option<WatchCommand>,
    },
    /// Serve a saved Rojo project on 127.0.0.1 (Windows)
    ///
    /// Run one rproj session per Windows user, shared with Desktop. Foreground
    /// output streams here even without --verbose. Only Ctrl+C in this terminal
    /// stops foreground Serve. Use "rproj serve start" for a background session.
    ///
    /// Restore missing tools, sources and packages separately. Serve overrides
    /// serveAddress for this session and leaves the file unchanged. If the port
    /// is busy, use the suggested PowerShell command or choose another --port.
    /// Servers started by VS Code or Rojo stay under their original control.
    ///
    /// "Serving" means Windows netstat verified the local Rojo listener.
    /// Open the intended place in Studio, check the address and port in the
    /// Rojo plugin and select Connect. Confirm the connection in the plugin.
    #[command(
        help_template = "{about-with-newline}\n[Usage] {usage}\n\n{all-args}{after-help}",
        args_conflicts_with_subcommands = true,
        after_help = "Examples\n  rproj serve\n  rproj serve start --project \"Lobby Room.project.json\" --port 34873"
    )]
    Serve {
        #[command(flatten)]
        options: ServeOptions,
        #[command(subcommand)]
        action: Option<ServeCommand>,
    },
    /// Build a place from the current folder's default.project.json with Rojo on Windows
    ///
    /// The default is build/<project name>.rbxl. A missing or unsafe name uses
    /// the folder name. Restore missing tools and dependencies before retrying.
    /// Build never installs them.
    ///
    /// Desktop and the CLI recognize unchanged outputs for this project and path.
    /// Unfamiliar or modified places require --overwrite. A destination change
    /// during the build stops the save.
    ///
    /// Rojo streams output even without --verbose. Ctrl+C cancels through the
    /// final checks. Once saving begins, wait for the exit status and saved path.
    #[command(
        after_help = "Examples\n  rproj build\n  rproj build --format rbxlx\n  rproj build -o ../artifacts/Game.rbxl"
    )]
    Build {
        /// Save inside or outside the project. Relative paths start in the current folder.
        /// The extension selects .rbxl (binary) or .rbxlx (XML).
        #[arg(short, long, value_name = "PATH")]
        output: Option<std::path::PathBuf>,
        /// Choose rbxl or rbxlx. Must match the extension when using -o.
        #[arg(long)]
        format: Option<rproj_core::build::Format>,
        /// Replace an unfamiliar or modified place if it stays unchanged during this build.
        #[arg(long)]
        overwrite: bool,
    },
    /// Restore dependencies and run the project's selected test runner
    Test {
        /// Arguments passed unchanged to Lute or jest-roblox
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Copy every file under src/ (with relative-path headers) to the clipboard
    Copy,
    /// Show what a catalog entry does, or list the whole catalog
    Info {
        /// Package/tool key to look up. Omit to list everything.
        key: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum PluginCommand {
    /// List local files and catalog entries offline
    List,
    /// Show local evidence for a catalog or file ID from the list
    Inspect { id: String },
    /// Compare local files with public GitHub release checksums
    Check,
}

#[derive(clap::Args)]
pub struct ServeOptions {
    /// Saved project file. Defaults to default.project.json in the current folder.
    #[arg(long, value_name = "FILE")]
    pub project: Option<std::path::PathBuf>,
    /// Port for this session. Defaults to the project's servePort or 34872.
    #[arg(long)]
    pub port: Option<std::num::NonZeroU16>,
}

#[derive(Subcommand)]
pub enum ServeCommand {
    /// Start a background Rojo server on 127.0.0.1 until stopped or signed out
    ///
    /// Closing Desktop or this terminal leaves the server running. Check
    /// "rproj serve status" from any folder before connecting in Studio.
    /// After a failure, read "rproj serve logs", fix the cause and start again.
    /// Use "rproj serve stop" before switching projects from the CLI.
    #[command(help_template = "{about-with-newline}\n[Usage] {usage}\n\n{all-args}")]
    Start(ServeOptions),
    /// Show the current project, address and port from any folder
    Status,
    /// Print recent output from the latest background session
    Logs,
    /// Stop the current background session and confirm shutdown
    Stop,
}

#[derive(Subcommand)]
pub enum WatchCommand {
    /// Start one persistent background sourcemap Watch (Windows)
    Start,
    /// Show the background Watch state and project from any directory
    Status,
    /// Print the bounded background Watch logs
    Logs,
    /// Stop Watch after the current recovery command finishes
    Stop,
}
