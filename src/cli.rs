//! Command-line parsing.

use std::ffi::OsString;
use std::fmt;
use std::iter::Peekable;
use std::path::PathBuf;

use crate::tree::Filter;

pub const USAGE: &str = "\
Usage: fsgen [-i <input_directory>] [-s <skip_dir1> <skip_dir2> ...] [-f <skip_file1> <skip_file2> ...] [-o <output_file>] [--no-files]
  -i         Specify input directory (default: current directory)
  -s         Specify directories to skip (can be multiple)
  -f         Specify files to skip (can be multiple)
  -o         Specify output file (default: output.txt)
  --no-files Hide all files (only show directories)";

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub input_dir: PathBuf,
    pub output_file: PathBuf,
    pub filter: Filter,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UsageError {
    MissingValue(&'static str),
    Unknown(OsString),
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(flag) => write!(f, "Missing argument for {flag} flag"),
            Self::Unknown(arg) => write!(f, "Unknown argument: {}", arg.display()),
        }
    }
}

/// Parses the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Config, UsageError> {
    let mut args = args.into_iter().peekable();
    let mut config = Config {
        input_dir: PathBuf::from("."),
        output_file: PathBuf::from("output.txt"),
        filter: Filter::default(),
    };
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-s") => config.filter.skip_dirs.extend(names(&mut args)),
            Some("-f") => config.filter.skip_files.extend(names(&mut args)),
            Some("-i") => {
                config.input_dir = args.next().ok_or(UsageError::MissingValue("-i"))?.into();
            }
            Some("-o") => {
                config.output_file = args.next().ok_or(UsageError::MissingValue("-o"))?.into();
            }
            Some("--no-files") => config.filter.hide_files = true,
            _ => return Err(UsageError::Unknown(arg)),
        }
    }
    Ok(config)
}

/// Every argument up to the next flag, which stays in `args`.
fn names(args: &mut Peekable<impl Iterator<Item = OsString>>) -> impl Iterator<Item = OsString> {
    std::iter::from_fn(|| args.next_if(|arg| !arg.as_encoded_bytes().starts_with(b"-")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &str) -> Result<Config, UsageError> {
        parse(words.split_whitespace().map(OsString::from))
    }

    #[test]
    fn defaults_to_the_current_directory() {
        let config = parse_words("").unwrap();
        assert_eq!(config.input_dir, PathBuf::from("."));
        assert_eq!(config.output_file, PathBuf::from("output.txt"));
        assert_eq!(config.filter, Filter::default());
    }

    #[test]
    fn skip_lists_run_to_the_next_flag_and_add_up() {
        let config = parse_words("-s a b -i src -f c --no-files -s d -o out").unwrap();
        assert_eq!(config.filter.skip_dirs, ["a", "b", "d"]);
        assert_eq!(config.filter.skip_files, ["c"]);
        assert!(config.filter.hide_files);
        assert_eq!(config.input_dir, PathBuf::from("src"));
        assert_eq!(config.output_file, PathBuf::from("out"));
    }

    #[test]
    fn reports_bad_arguments() {
        assert_eq!(parse_words("-i"), Err(UsageError::MissingValue("-i")));
        assert_eq!(parse_words("-o"), Err(UsageError::MissingValue("-o")));
        let error = parse_words("stray").unwrap_err();
        assert_eq!(error.to_string(), "Unknown argument: stray");
    }
}
