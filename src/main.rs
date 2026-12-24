//! spot - tiny ack-style file search utility.
//!
//! This is a from-scratch Rust rewrite of the original `spot.sh` (a ~200
//! line Bash script that shells out to `find`, `grep`, `sed` and `awk`):
//! same CLI shape and output style, but doing its own directory walk,
//! binary-file detection, and regex matching/highlighting natively instead
//! of spawning external processes.

mod cli;
mod search;
mod walk;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use regex::RegexBuilder;

use cli::ParseOutcome;
use search::{search_file, SearchOptions};
use walk::Walker;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match cli::parse(args) {
        ParseOutcome::Exit(code) => return code,
        ParseOutcome::Run(opts) => opts,
    };

    let use_colors = !opts.colors_forced_off && io::stdout().is_terminal();

    let pattern = match RegexBuilder::new(&opts.pattern)
        .case_insensitive(!opts.sensitive)
        .build()
    {
        Ok(re) => re,
        Err(e) => {
            eprintln!("spot: invalid search pattern: {e}");
            return ExitCode::FAILURE;
        }
    };

    let walker = Walker::new(&opts.excludes);
    let files = walker.walk(&opts.dir);

    let search_opts = SearchOptions {
        pattern: &pattern,
        use_colors,
        show_matches: opts.show_matches,
        line_numbers: opts.line_numbers,
    };

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    let mut matched_any = false;
    for path in &files {
        match search_file(path, &search_opts, &mut out) {
            Ok(found) => matched_any |= found,
            Err(e) => {
                let _ = writeln!(io::stderr(), "spot: error reading {}: {e}", path.display());
            }
        }
    }

    let _ = writeln!(out);
    let _ = out.flush();

    if matched_any {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
