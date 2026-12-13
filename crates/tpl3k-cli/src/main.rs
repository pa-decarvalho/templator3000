mod sync;
mod template;

use std::path::{Path, PathBuf};

use clap::{ColorChoice, Parser, Subcommand, ValueEnum};
use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};
use tpl3k_core::model::ManifestFile;
use tpl3k_core::{render, resolve};

/// Generate projects from one or more templates and keep them up to date.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Project manifest
    #[arg(long, global = true, default_value = "tpl3k.toml")]
    manifest: PathBuf,
    /// Use only the local cache, never the network
    #[arg(long, global = true)]
    offline: bool,
    /// Show what tpl3k does
    #[arg(long, short, global = true)]
    verbose: bool,
    #[arg(long, global = true, default_value = "auto")]
    color: ColorChoice,
    /// Output format of status, outdated and check
    #[arg(long, global = true, default_value = "text")]
    format: Format,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// Create tpl3k.toml; with a template, ask the missing answers, then sync
    Init {
        /// Template to use as the first layer
        src: Option<String>,
        /// Adopt an existing project: each different file becomes a conflict to resolve once
        #[arg(long)]
        adopt: bool,
    },
    /// Add a layer and record its answers
    Add {
        src: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Remove a layer: at the next sync, its unchanged files are deleted
    Remove { name: String },
    /// Change an answer: <layer>.<key>=<value> or vars.<key>=<value>
    Set { assignment: String },
    /// Bring the project in line with the manifest
    Sync {
        /// Show the plan, write nothing
        #[arg(long)]
        dry_run: bool,
        /// Never ask: a missing answer is an error
        #[arg(long)]
        no_input: bool,
        /// Only this layer
        #[arg(long)]
        layer: Option<String>,
        /// Recreate a generated file deleted locally
        #[arg(long)]
        restore: Option<PathBuf>,
    },
    /// List the layers that have a newer version
    Outdated,
    /// Raise the version of a layer (all by default) in the manifest, then sync
    Upgrade {
        name: Option<String>,
        /// Beyond the manifest's version range
        #[arg(long)]
        latest: bool,
    },
    /// Show what a sync would change
    Diff { path: Option<PathBuf> },
    /// Generated files: owner, changed locally, in conflict
    Status,
    /// Mark a conflict as resolved
    Resolve { path: PathBuf },
    /// Fail on drift or an open conflict (for CI)
    Check,
    /// Render a local template, without manifest or lock; never overwrites a file
    Render { src: PathBuf, dest: PathBuf },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Init { src, adopt } => {
            if adopt {
                bail!("init --adopt is not implemented yet (#11)");
            }
            init(&cli.manifest, src.as_deref())?;
            if src.is_some() {
                sync::sync(&cli.manifest, false, false)?;
            }
            Ok(())
        }
        Command::Render { src, dest } => render(&src, &dest),
        Command::Sync {
            dry_run,
            no_input,
            layer,
            restore,
        } => {
            if layer.is_some() {
                bail!("sync --layer is not implemented yet (#10)");
            }
            if restore.is_some() {
                bail!("sync --restore is not implemented yet (#8)");
            }
            sync::sync(&cli.manifest, dry_run, no_input)
        }
        Command::Diff { .. } | Command::Status | Command::Resolve { .. } | Command::Check => {
            todo_in(8)
        }
        Command::Outdated | Command::Upgrade { .. } => todo_in(9),
        Command::Add { .. } | Command::Remove { .. } | Command::Set { .. } => todo_in(10),
    }
}

fn render(src: &Path, dest: &Path) -> Result<()> {
    let (spec, files) = template::read(src)?;
    let empty = toml::Table::new();
    let answers = resolve::resolve_answers(&spec, &empty, &empty, template::ask)?;
    let tree = render::render(&spec, &files, &answers)?;
    template::write(dest, &tree)?;
    println!("Rendered {} files into {}", tree.len(), dest.display());
    Ok(())
}

fn init(path: &Path, src: Option<&str>) -> Result<()> {
    let manifest = ManifestFile::new(src);
    // create_new: never overwrite an existing manifest.
    std::fs::File::create_new(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, manifest.to_string().as_bytes()))
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot create {}", path.display()))?;
    println!("Created {}", path.display());
    Ok(())
}

fn todo_in(issue: u32) -> Result<()> {
    Err(miette!("not implemented yet (#{issue})"))
}
