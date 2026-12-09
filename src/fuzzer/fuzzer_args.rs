use std::path::PathBuf;

use clap::Parser;
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
pub struct FuzzerArgs {
    /// Seed used for reproducible runs
    #[arg(long)]
    pub seed: u64,
    /// Destination to write generated grammar into
    #[arg(long)]
    pub output_path: String,
    /// Specify a file with settings for the fuzzer
    #[arg(long)]
    pub settings_file: PathBuf,
    /// Specify the generation mode
    #[arg(long)]
    pub generation_method: GenerationMethodCli,
    // Optional arguments
    /// Option to print statistics about a single fuzzer run
    #[arg(long, default_value_t = false)]
    pub print_statistics: bool,
}

#[derive(Debug, Clone, Parser, clap::ValueEnum, Serialize)]
pub enum GenerationMethodCli {
    Random,
    FromSolution,
}
