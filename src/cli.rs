//! Command-line argument parsing.
//!
//! Deliberately hand-rolled instead of using `clap`: the original `spot.sh`
//! has a few quirky, specific positional-argument rules (a bare first
//! argument is the search directory only if it *contains a slash and is an
//! existing directory*; everything else - flags included - can be mixed in
//! afterwards) that are easiest to reproduce exactly by parsing by hand.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Options {
    pub dir: PathBuf,
    pub excludes: Vec<String>,
    pub sensitive: bool,
    /// `None` = decide from whether stdout is a terminal (the original's
    /// default); `Some(x)` = forced on/off via -C.
    pub colors_forced_off: bool,
    pub show_matches: bool,
    pub line_numbers: bool,
    pub pattern: String,
}

pub enum ParseOutcome {
    Run(Options),
    /// Already printed everything needed (help/version/update message);
    /// exit with this code.
    Exit(ExitCode),
}

const USAGE: &str = r#"
  Usage: spot [options] [directory] [term ...]

  Options:
    -e, --exclude [dir]     Exclude directory from search
    -s, --sensitive         Force case sensitive search.
    -i, --insensitive       Force case insensitive search.
    -C, --no-colors         Force avoid colors.
    -l, --filenames-only    Only list filenames with matches.
    -L, --no-linenums       Hide line numbers.
    -V, --version           Output version
    -h, --help              This message.
    --                      End of options
"#;

pub fn parse(args: Vec<String>) -> ParseOutcome {
    let mut sensitive_flag: Option<bool> = None;
    let mut excludes = Vec::new();
    let mut colors_forced_off = false;
    let mut show_matches = true;
    let mut line_numbers = true;
    let mut rest: Vec<String> = Vec::new();

    let mut it = args.into_iter().peekable();
    let mut end_of_options = false;

    while let Some(arg) = it.next() {
        if end_of_options {
            rest.push(arg);
            continue;
        }
        if arg == "--" {
            end_of_options = true;
            continue;
        }
        if !arg.starts_with('-') || arg == "-" {
            rest.push(arg);
            continue;
        }
        match arg.as_str() {
            "-V" | "--version" => {
                println!("{VERSION}");
                return ParseOutcome::Exit(ExitCode::SUCCESS);
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return ParseOutcome::Exit(ExitCode::SUCCESS);
            }
            "-e" | "--exclude" => match it.next() {
                Some(dir) => excludes.push(dir),
                None => {
                    eprintln!("spot: {arg} requires an argument");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "-s" | "--sensitive" => sensitive_flag = Some(true),
            "-i" | "--insensitive" => sensitive_flag = Some(false),
            "-C" | "--no-colors" => colors_forced_off = true,
            "-l" | "--filenames-only" => show_matches = false,
            "-L" | "--no-linenums" => line_numbers = false,
            "-U" | "--update" => {
                print_update_message();
                return ParseOutcome::Exit(ExitCode::SUCCESS);
            }
            unknown => {
                eprintln!("spot: unknown option '{unknown}' (spot -h for usage)");
                return ParseOutcome::Exit(ExitCode::FAILURE);
            }
        }
    }

    // Smart target: first remaining argument is the search directory only
    // if it contains a slash AND is an existing directory - exactly the
    // original's rule, so `foo/bar` that doesn't exist is treated as a
    // search term, not a (missing) directory.
    let mut dir = PathBuf::from(".");
    if let Some(first) = rest.first() {
        if first.contains('/') && Path::new(first).is_dir() {
            dir = PathBuf::from(first.trim_end_matches('/'));
            rest.remove(0);
        }
    }

    if rest.is_empty() {
        println!("(no search term. `spot -h` for usage)");
        return ParseOutcome::Exit(ExitCode::FAILURE);
    }

    let pattern = rest.join(" ");

    // Smart case: an explicit -s/-i is honored UNLESS the pattern itself
    // contains an uppercase letter, in which case the search is always
    // forced case-sensitive. This mirrors the original spot.sh exactly
    // (there, the auto-detect runs *after* flag parsing and unconditionally
    // sets sensitive=1 on any uppercase letter, so even `-i FOO` ends up
    // case-sensitive) - preserved here for behavioral parity rather than
    // treated as a bug to silently fix.
    let has_uppercase = pattern.chars().any(|c| c.is_ascii_uppercase());
    let sensitive = has_uppercase || sensitive_flag.unwrap_or(false);

    ParseOutcome::Run(Options {
        dir,
        excludes,
        sensitive,
        colors_forced_off,
        show_matches,
        line_numbers,
        pattern,
    })
}

fn print_update_message() {
    println!(
        "spot is a Rust rewrite; there's no self-updating `git clone && make install` step \
         here (the original script's -U also cloned an unrelated fork over the insecure \
         git:// protocol and auto-ran `make install` - not reproduced on purpose).\n\
         To update: reinstall from your package manager, or `cargo install --path .` \
         again from a fresh checkout."
    );
}
