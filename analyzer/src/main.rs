use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use codebase_analysis::{
    analyzer::{analyze, AnalyzeConfig},
    api,
};
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "codebase-analysis")]
#[command(about = "Static analysis tool for extracting import relationships")]
struct Args {
    /// Path to the directory to analyze
    #[arg(short, long)]
    path: Option<PathBuf>,

    /// Output file path (default: <path>/architecture.json)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Extract and include symbols (functions, types, classes, etc.) in output
    #[arg(short, long, default_value = "false")]
    symbols: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Start the REST API server
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "3000")]
        port: u16,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Handle serve subcommand
    if let Some(Command::Serve { port }) = args.command {
        return api::serve(port).await;
    }

    // CLI mode - require path
    let path = args.path.ok_or_else(|| {
        anyhow::anyhow!("Path is required. Use --path <directory> or 'serve' subcommand for API mode.")
    })?;

    if !path.exists() {
        anyhow::bail!("Path does not exist: {}", path.display());
    }

    if !path.is_dir() {
        anyhow::bail!("Path is not a directory: {}", path.display());
    }

    // Canonicalize the root path for consistent path handling
    let root_path = path
        .canonicalize()
        .with_context(|| format!("Failed to canonicalize path: {}", path.display()))?;

    // Determine output path
    let output_path = args
        .output
        .unwrap_or_else(|| root_path.join("architecture.json"));

    // Run analysis using the analyzer module
    let config = AnalyzeConfig::new(path)
        .with_symbols(args.symbols)
        .with_cycles(true);

    let result = analyze(config)?;

    // Write JSON output
    fs::write(&output_path, &result.json_string)
        .with_context(|| format!("Failed to write output file: {}", output_path.display()))?;

    // Print summary
    println!("Scan complete.");
    println!("Files: {}", result.file_count);
    println!("Dependencies: {}", result.edge_count);
    println!("External packages: {}", result.external_count);
    if result.asset_count > 0 {
        println!("Assets: {}", result.asset_count);
    }
    if result.unresolved_count > 0 {
        println!("Unresolved imports: {}", result.unresolved_count);
    }

    // Display cycles if any
    if result.cycle_count > 0 {
        println!();
        println!("Circular dependencies detected: {}", result.cycle_count);
        for (i, cycle) in result.graph_json.cycles.iter().enumerate() {
            println!(
                "  Cycle {}: {} -> {}",
                i + 1,
                cycle.files.join(" -> "),
                cycle.files.first().unwrap_or(&String::new())
            );
        }
    }

    println!();
    println!("Output: {}", output_path.display());

    Ok(())
}
