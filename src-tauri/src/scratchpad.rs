//! Scratchpad (F11): one plain-text note at `<app data dir>/scratchpad.txt`.
//!
//! No sampling, no state: a read and a save. Saving trims trailing whitespace and refuses anything
//! over 1 MB, so a stray paste cannot turn the note into a disk problem. The file is private
//! (mode 0600) because a scratchpad often holds a token or a password while it is being shuffled.

use std::path::{Path, PathBuf};

/// The note's ceiling. Large enough for real notes, small enough to keep a save instant.
pub const MAX_BYTES: usize = 1_000_000;

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("scratchpad.txt")
}

/// The note's text; empty when there is none (or it cannot be read). Never an error: an empty
/// scratchpad is not a failure.
pub fn read(data_dir: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(path(data_dir)) else { return String::new() };
    if text.len() <= MAX_BYTES {
        return text;
    }
    // A file written by something else: hand back a valid prefix on a char boundary.
    let mut end = MAX_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// Saves `text`, trimmed of trailing whitespace. Returns the bytes written, or a clear error when
/// the note is over the cap or the disk refuses.
pub fn save(data_dir: &Path, text: &str) -> Result<usize, String> {
    let trimmed = text.trim_end();
    if trimmed.len() > MAX_BYTES {
        return Err(format!("the scratchpad is capped at 1 MB (this note is {} KB)", trimmed.len() / 1000));
    }
    let dest = path(data_dir);
    crate::history::replace_file(&dest.with_extension("txt.tmp"), &dest, trimmed.as_bytes())
        .map_err(|e| format!("could not save the scratchpad: {e}"))?;
    Ok(trimmed.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tf-scratch-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_missing_note_reads_as_empty() {
        assert_eq!(read(&dir("missing")), "");
    }

    #[test]
    fn save_then_read_round_trips_and_trims_trailing_space() {
        let d = dir("round");
        let n = save(&d, "hello\n\n  \n").unwrap();
        assert_eq!(n, 5, "trailing whitespace and newlines are not written");
        assert_eq!(read(&d), "hello");
        // A second save replaces the first.
        save(&d, "second note").unwrap();
        assert_eq!(read(&d), "second note");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_cap_is_a_clear_error_and_leaves_the_note_alone() {
        let d = dir("cap");
        save(&d, "keep me").unwrap();
        let big = "x".repeat(MAX_BYTES + 1);
        let err = save(&d, &big).unwrap_err();
        assert!(err.contains("1 MB") && err.contains("capped"), "{err}");
        assert_eq!(read(&d), "keep me", "the failed save did not touch the file");
        // Exactly at the cap is fine.
        let at = "y".repeat(MAX_BYTES);
        assert_eq!(save(&d, &at).unwrap(), MAX_BYTES);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn the_note_is_private() {
        use std::os::unix::fs::MetadataExt;
        let d = dir("mode");
        save(&d, "secret token").unwrap();
        assert_eq!(std::fs::metadata(path(&d)).unwrap().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&d);
    }
}
