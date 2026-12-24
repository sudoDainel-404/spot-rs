//! Directory walker.
//!
//! Reproduces `find "$dir" -type f ! -path '*/.git*' ! -path '*/.hg*' ! -path '*/.svn*' ...`:
//!   - only regular files, never directories, symlinks, devices, sockets, etc.
//!     (symlinks are skipped entirely rather than followed, matching `find`
//!     without `-L`)
//!   - any path containing `.git`, `.hg`, or `.svn` as a substring is
//!     skipped, same as the original's `-path '*/.git*'` (which, for better
//!     or worse, also skips files like `.gitignore` - kept for parity)
//!   - same substring-anywhere-in-path semantics for user-supplied
//!     `--exclude` directories

use std::fs;
use std::path::{Path, PathBuf};

const BUILTIN_EXCLUDES: [&str; 3] = [".git", ".hg", ".svn"];

pub struct Walker {
    excludes: Vec<String>,
}

impl Walker {
    pub fn new(user_excludes: &[String]) -> Self {
        let mut excludes: Vec<String> = BUILTIN_EXCLUDES.iter().map(|s| s.to_string()).collect();
        excludes.extend(user_excludes.iter().cloned());
        Walker { excludes }
    }

    fn is_excluded(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        self.excludes
            .iter()
            .any(|ex| path_str.contains(ex.as_str()))
    }

    /// Walk `root`, returning every regular file not excluded, in a stable
    /// (sorted per directory) order.
    pub fn walk(&self, root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        self.walk_into(root, &mut out);
        out
    }

    fn walk_into(&self, dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = match fs::read_dir(dir) {
            Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
            Err(_) => return, // unreadable directory (permissions, race) - skip quietly
        };
        entries.sort();

        for path in entries {
            if self.is_excluded(&path) {
                continue;
            }
            // symlink_metadata does NOT follow the link - this is how we
            // detect (and skip) symlinks instead of traversing/reading them,
            // matching `find -type f` without `-L`.
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                self.walk_into(&path, out);
            } else if meta.is_file() {
                out.push(path);
            }
            // anything else (socket, fifo, device, ...) is silently skipped,
            // matching the original's `--devices=skip`.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_dot_git_paths() {
        let w = Walker::new(&[]);
        assert!(w.is_excluded(Path::new("/project/.git/config")));
        assert!(w.is_excluded(Path::new("/project/.gitignore"))); // documented quirk, kept for parity
        assert!(w.is_excluded(Path::new("/project/.hg/store")));
        assert!(w.is_excluded(Path::new("/project/.svn/entries")));
        assert!(!w.is_excluded(Path::new("/project/src/main.rs")));
    }

    #[test]
    fn excludes_user_supplied_dir() {
        let w = Walker::new(&["node_modules".to_string()]);
        assert!(w.is_excluded(Path::new("/project/node_modules/foo.js")));
        assert!(!w.is_excluded(Path::new("/project/src/foo.js")));
    }
}
