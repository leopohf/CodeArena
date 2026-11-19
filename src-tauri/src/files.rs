//! File helpers shared by the modules that write user data.

use std::fs;
use std::io;
use std::path::Path;

/// Writes `contents` to a sibling `.tmp` file and renames it over `path`, so
/// an interruption never leaves a truncated file behind.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut staging = path.as_os_str().to_owned();
    staging.push(".tmp");
    fs::write(&staging, contents)?;
    fs::rename(&staging, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn write_atomic_replaces_content_and_leaves_no_tmp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, "dós".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "dós");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
