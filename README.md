# spot-rs

Published at [github.com/sudoDaniel-404/spot-rs](https://github.com/sudoDaniel-404/spot-rs).

A from-scratch **Rust** rewrite of [rauchg/spot](https://github.com/rauchg/spot),
a tiny ack-style file search utility. The original is a ~200-line Bash
script that pipes `find` into `grep` into `sed` into `awk`. This rewrite
keeps the same CLI shape and the same ack-style output, but does its own
directory walking, binary-file detection, and regex matching/highlighting
natively in a single static-ish binary, with no external processes.

### Features (parity with the original)

* Searches most things by default, not a predefined list of extensions.
* Ignores `.git`, `.hg`, `.svn`, devices, and binary files.
* **Smart case** - the search is case-insensitive unless the pattern
  contains an uppercase letter.
* **Smart targets** - if the first argument contains a slash *and* is an
  existing directory, the search is constrained to it.
* Long lines are broken into `...context...` windows around each match
  instead of being dumped in full.

### Usage

```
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
```

### Installation

Requires a Rust toolchain (`cargo`).

```
cargo install --path .
```

or build locally:

```
cargo build --release
./target/release/spot some search term
```

## What changed vs. the original `spot.sh`

This is a rewrite, not a line-for-line transliteration - most of the
script's logic (the `find`/`grep`/`sed`/`awk` pipeline) genuinely can't be
"translated" 1:1 into Rust, because it isn't Rust-shaped: it's four
external processes glued together by text streams. Rewriting it meant
reimplementing what that pipeline *does*:

* **No subprocesses.** The original forks `find`, `xargs`, `grep`, `sed`,
  and `awk` for every run. This version walks the filesystem
  (`std::fs::read_dir`, recursively), detects binary files, and matches
  with the `regex` crate - all in-process.
- **Regex engine**: the original shells out to system `grep`'s POSIX BRE
  engine. This version uses Rust's `regex` crate (closer to PCRE/extended
  regex semantics - e.g. `(`, `)`, `+`, `?`, `|` are special by default,
  unlike POSIX BRE where they'd need a backslash). This is a deliberate,
  documented behavior change: BRE's escaping rules are a shell/grep-era
  wart, not something worth preserving in a Rust rewrite.
* **`-U`/`--update` was removed.** The original's update command did
  `git clone git://github.com/guille/spot.git` (note: a different
  fork/username than this repo, and over the plaintext, unauthenticated
  `git://` protocol) and then blindly ran `make install`. That's not
  something this rewrite reproduces; running `spot -U` instead prints a
  short explanation and points at `cargo install --path .` /  your package
  manager.
* **One faithfully-kept quirk, documented rather than silently fixed:** in
  the original, the "smart case" auto-detect runs *after* flag parsing and
  unconditionally forces case-sensitive search if the query has an
  uppercase letter - so even `spot -i FOO` ends up case-sensitive. This
  Rust version reproduces that exact behavior (see the comment in
  `src/cli.rs`) rather than quietly changing it, since the request was to
  rewrite the existing behavior, not redesign it. If you'd rather `-i`
  always win, that's a one-line change in `cli.rs`.
* **One faithfully-kept "bug":** `--path '*/.git*'` in the original
  excludes any path containing `.git` as a substring anywhere - which also
  silently excludes files like `.gitignore` and `.gitattributes`, not just
  the `.git/` directory. Reproduced as-is in `src/walk.rs` for behavioral
  parity (also covered by a unit test), with a comment flagging it.
* Directory traversal order is sorted (stable, reproducible output)
  rather than whatever order the OS's `find`/`readdir` happens to return.

### Project layout

```
src/
├── main.rs    - wiring: parse args, build the regex, walk, search, print
├── cli.rs     - argument parsing (hand-rolled, not clap - see comment)
├── walk.rs    - directory walker + exclusion rules (+ unit tests)
└── search.rs  - binary-file detection, line matching, highlighting,
                 long-line windowing
```

### License

BSD 3-Clause. The original `spot.sh` was MIT-licensed; see the note below.
