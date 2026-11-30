use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Parser;
use heic_converter::{
    ConvertOptions, OutputFormat, convert_file, default_output_path, is_heic_path,
};

/// Convert HEIC/HEIF photos to common image formats.
#[derive(Parser, Debug)]
#[command(name = "heic", version, about)]
struct Cli {
    /// HEIC/HEIF files or directories to convert. Directories are scanned
    /// (non-recursively) for .heic/.heif files.
    #[arg(required = true, value_name = "INPUT")]
    inputs: Vec<PathBuf>,

    /// Output format. Defaults to the extension of --output when that is a
    /// file, otherwise png.
    #[arg(short, long, value_enum)]
    format: Option<OutputFormat>,

    /// Output file or directory. Treated as a directory when it already is
    /// one, when there are several inputs, or when it lacks an image
    /// extension. Defaults to writing next to each input.
    #[arg(short, long, value_name = "PATH")]
    output: Option<PathBuf>,

    /// JPEG quality, 1-100.
    #[arg(short, long, default_value_t = 90, value_parser = clap::value_parser!(u8).range(1..=100))]
    quality: u8,

    /// Replace output files that already exist.
    #[arg(long)]
    overwrite: bool,

    /// Only print errors.
    #[arg(long)]
    quiet: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

/// Returns the number of files that failed to convert.
fn run(cli: Cli) -> Result<usize> {
    let inputs = collect_inputs(&cli.inputs)?;

    let out_is_dir = cli
        .output
        .as_deref()
        .is_some_and(|p| p.is_dir() || inputs.len() > 1 || !has_image_extension(p));
    let out_file = if out_is_dir {
        None
    } else {
        cli.output.as_deref()
    };
    let out_dir = if out_is_dir {
        cli.output.as_deref()
    } else {
        None
    };

    let format = match (cli.format, out_file) {
        (Some(f), _) => f,
        (None, Some(path)) => path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(OutputFormat::from_extension)
            .with_context(|| {
                format!("cannot infer format from {}; pass --format", path.display())
            })?,
        (None, None) => OutputFormat::Png,
    };

    if let Some(dir) = out_dir {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }

    let opts = ConvertOptions {
        quality: cli.quality,
    };
    let mut failures = 0;
    for input in &inputs {
        let output = match out_file {
            Some(p) => p.to_path_buf(),
            None => default_output_path(input, format, out_dir),
        };
        match convert_one(input, &output, format, &opts, cli.overwrite) {
            Ok(()) => {
                if !cli.quiet {
                    println!("{} -> {}", input.display(), output.display());
                }
            }
            Err(err) => {
                failures += 1;
                eprintln!("error: {}: {err:#}", input.display());
            }
        }
    }
    Ok(failures)
}

fn convert_one(
    input: &Path,
    output: &Path,
    format: OutputFormat,
    opts: &ConvertOptions,
    overwrite: bool,
) -> Result<()> {
    if output.exists() {
        if !overwrite {
            bail!("{} already exists (use --overwrite)", output.display());
        }
        if input.canonicalize().ok() == output.canonicalize().ok() {
            bail!("output would overwrite the input");
        }
    }
    convert_file(input, output, format, opts)
}

fn has_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(OutputFormat::from_extension)
        .is_some()
}

/// Expand directories into their HEIC files and validate that files exist.
fn collect_inputs(args: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for arg in args {
        if arg.is_dir() {
            let mut found: Vec<PathBuf> = fs::read_dir(arg)
                .with_context(|| format!("cannot read directory {}", arg.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && is_heic_path(p))
                .collect();
            if found.is_empty() {
                eprintln!("warning: no .heic/.heif files in {}", arg.display());
            }
            found.sort();
            files.append(&mut found);
        } else if arg.is_file() {
            files.push(arg.clone());
        } else {
            bail!("{} does not exist", arg.display());
        }
    }
    if files.is_empty() {
        bail!("nothing to convert");
    }
    Ok(files)
}
