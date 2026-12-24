//! File reading, matching, and the "ack-style" output format:
//! a blank line, the (optionally colored) filename, then each matching
//! line - with very long lines broken into `...context...` windows around
//! each match instead of being printed in full.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use regex::Regex;

/// grep reads a small prefix (historically ~32-64KB in various versions;
/// GNU grep currently checks the first ~1KB-ish buffer for NUL bytes to
/// decide "binary") looking for a NUL byte to call a file binary. 8000
/// bytes is a safe, generous prefix for that same heuristic.
const BINARY_SNIFF_BYTES: usize = 8000;

/// Lines longer than this get broken into per-match context windows instead
/// of printed whole - same default as the original `mline=500`.
const MAX_LINE: usize = 500;

const CYAN: &str = "\x1b[96m";
const MATCH: &str = "\x1b[1;33;40m";
const RESET: &str = "\x1b[0m";
const FNAME_RESET: &str = "\x1b[39m";

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_SNIFF_BYTES).any(|&b| b == 0)
}

/// Build a context window around one match in an over-long line, in the
/// same spirit as the original's awk loop: roughly `MAX_LINE/2` characters
/// of context either side, with `...` markers, operating on `char`
/// boundaries (not bytes) so this never panics or splits a UTF-8 codepoint.
fn windowed_snippet(chars: &[char], match_start: usize, match_end: usize) -> String {
    let radius = MAX_LINE / 2;
    let start = match_start.saturating_sub(radius);
    let end = (match_end + radius).min(chars.len());

    let mut out = String::new();
    if start > 0 {
        out.push_str("...");
    }
    out.push_str(&chars[start..match_start].iter().collect::<String>());
    out.push_str(MATCH);
    out.push_str(&chars[match_start..match_end].iter().collect::<String>());
    out.push_str(RESET);
    out.push_str(&chars[match_end..end].iter().collect::<String>());
    if end < chars.len() {
        out.push_str("...");
    }
    out
}

/// Render one matching line's content (without the filename) for display.
fn render_line(line: &str, re: &Regex, use_colors: bool) -> String {
    let matches: Vec<_> = re.find_iter(line).collect();
    if matches.is_empty() {
        return line.to_string();
    }

    if line.chars().count() <= MAX_LINE {
        if !use_colors {
            return line.to_string();
        }
        let mut out = String::new();
        let mut last = 0;
        for m in &matches {
            out.push_str(&line[last..m.start()]);
            out.push_str(MATCH);
            out.push_str(m.as_str());
            out.push_str(RESET);
            last = m.end();
        }
        out.push_str(&line[last..]);
        return out;
    }

    // Long line: one windowed snippet per match, newline-joined - mirrors
    // the original awk loop that emits one truncated sub-line per match
    // occurrence instead of one giant line.
    let chars: Vec<char> = line.chars().collect();
    let byte_to_char: Vec<usize> = {
        // map byte offsets (from the regex, which works on &str/bytes) to
        // char offsets (for safe, UTF-8-aware slicing of `chars`)
        let mut v = Vec::with_capacity(line.len() + 1);
        let mut char_idx = 0;
        for (byte_idx, _) in line.char_indices() {
            while v.len() <= byte_idx {
                v.push(char_idx);
            }
            char_idx += 1;
        }
        while v.len() <= line.len() {
            v.push(char_idx);
        }
        v
    };

    matches
        .iter()
        .map(|m| {
            let cs = byte_to_char[m.start()];
            let ce = byte_to_char[m.end()];
            if use_colors {
                windowed_snippet(&chars, cs, ce)
            } else {
                let radius = MAX_LINE / 2;
                let start = cs.saturating_sub(radius);
                let end = (ce + radius).min(chars.len());
                let mut out = String::new();
                if start > 0 {
                    out.push_str("...");
                }
                out.push_str(&chars[start..end].iter().collect::<String>());
                if end < chars.len() {
                    out.push_str("...");
                }
                out
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct SearchOptions<'a> {
    pub pattern: &'a Regex,
    pub use_colors: bool,
    pub show_matches: bool,
    pub line_numbers: bool,
}

/// Search one file; returns true if it had at least one match. Writes
/// output directly to `out` (so callers can pass a buffered stdout) in the
/// same "blank line, filename, matching lines" shape as the original.
pub fn search_file(path: &Path, opts: &SearchOptions, out: &mut impl Write) -> io::Result<bool> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(_) => return Ok(false), // unreadable (permissions, race, ...) - skip quietly
    };
    if is_binary(&bytes) {
        return Ok(false);
    }
    let text = String::from_utf8_lossy(&bytes);

    let mut any_match = false;
    let mut printed_header = false;
    let display_path = path.to_string_lossy();

    for (idx, line) in text.lines().enumerate() {
        if !opts.pattern.is_match(line) {
            continue;
        }
        any_match = true;

        if !opts.show_matches {
            break; // -l / --filenames-only: one hit is enough, print filename once below
        }

        if !printed_header {
            writeln!(out)?;
            if opts.use_colors {
                writeln!(out, "{CYAN}{display_path}{FNAME_RESET}")?;
            } else {
                writeln!(out, "{display_path}")?;
            }
            printed_header = true;
        }

        let rendered = render_line(line, opts.pattern, opts.use_colors);
        if opts.line_numbers {
            writeln!(out, "{}:{}", idx + 1, rendered)?;
        } else {
            writeln!(out, "{rendered}")?;
        }
    }

    if any_match && !opts.show_matches {
        writeln!(out)?;
        if opts.use_colors {
            writeln!(out, "{CYAN}{display_path}{FNAME_RESET}")?;
        } else {
            writeln!(out, "{display_path}")?;
        }
    }

    Ok(any_match)
}
