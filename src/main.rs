//! Writes a directory tree as text, with directories and files you can skip.

mod cli;
mod tree;

use std::env;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::process::ExitCode;

use cli::Config;

/// Tree text is written to the output file in blocks of this size.
const BUFFER_BYTES: usize = 64 * 1024;

fn main() -> ExitCode {
    let config = match cli::parse(env::args_os().skip(1)) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}\n{}", cli::USAGE);
            return ExitCode::FAILURE;
        }
    };
    match run(&config) {
        Ok(()) => {
            println!(
                "Directory structure has been written to '{}'",
                config.output_file.display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(config: &Config) -> Result<(), String> {
    if !config.input_dir.is_dir() {
        return Err(format!(
            "Error: '{}' is not a valid directory",
            config.input_dir.display()
        ));
    }
    let output = config.output_file.display();
    let file = File::create(&config.output_file)
        .map_err(|error| format!("Error creating output file '{output}': {error}"))?;
    let mut out = BufWriter::with_capacity(BUFFER_BYTES, file);
    tree::write_tree(&config.input_dir, &config.filter, config.threads, &mut out)
        .and_then(|()| out.flush())
        .map_err(|error| format!("Error writing output file '{output}': {error}"))
}
