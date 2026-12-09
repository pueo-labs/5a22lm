//! Repository policy checks. The scanner sees tracked files and untracked
//! files that git is not ignoring, so a failure shows up before the commit.

use std::path::Path;

use crate::audit::forbidden_tracked;

const TEXT_EXT: &[&str] = &[
    "md", "s", "inc", "cfg", "rs", "toml", "yml", "yaml", "txt", "json",
];
const TEXT_CAP: usize = 2 * 1024 * 1024;

pub fn run_hygiene(repo: &Path) -> Result<String, String> {
    let files = crate::audit::git_visible(repo)?;
    let mut errors = Vec::new();
    for rel in &files {
        let ext = crate::audit::extension_key(rel);
        if forbidden_tracked(rel) || ext == "py" {
            errors.push(format!("forbidden tracked file: {rel}"));
            continue;
        }
        if !TEXT_EXT.contains(&ext.as_str()) {
            continue;
        }
        let full = repo.join(rel);
        let bytes = match crate::sfc::read_capped(&full, TEXT_CAP) {
            Ok(bytes) => bytes,
            Err(err) if skip_unreadable(&err) => continue,
            Err(err) => return Err(format!("read {rel}: {err}")),
        };
        let text = match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(_) => {
                errors.push(format!("text file is not UTF-8: {rel}"));
                continue;
            }
        };
        errors.extend(policy_hits(rel, &text));
    }
    if !errors.is_empty() {
        return Err(format!("hygiene failed:\n  {}", errors.join("\n  ")));
    }
    Ok(format!("hygiene passed ({} files)", files.len()))
}

pub fn policy_hits(rel: &str, content: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if content.contains('\u{2014}') {
        errors.push(format!("em dash in {rel}"));
    }
    if content.contains('\u{2013}') {
        errors.push(format!("en dash in {rel}"));
    }
    if content.chars().any(is_emoji) {
        errors.push(format!("emoji in {rel}"));
    }
    if rel.starts_with(".github/workflows/") {
        if content.contains("cancel-in-progress: true") {
            errors.push(format!("cancel-in-progress in {rel}"));
        }
        if content.contains("self-hosted") {
            errors.push(format!("self-hosted runner in {rel}"));
        }
    }
    errors
}

fn skip_unreadable(err: &str) -> bool {
    err.contains("not a regular file")
        || err.contains("byte cap")
        || err.contains("No such file")
}

fn is_emoji(ch: char) -> bool {
    let cp = ch as u32;
    (0x1F300..=0x1FAFF).contains(&cp)
        || (0x2600..=0x27BF).contains(&cp)
        || (0xFE00..=0xFE0F).contains(&cp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_catches_the_writing_rules_and_the_runner_rules() {
        assert!(policy_hits("docs/a.md", "fine prose").is_empty());
        assert!(!policy_hits("docs/a.md", "a \u{2014} b").is_empty());
        assert!(!policy_hits("docs/a.md", "a \u{2013} b").is_empty());
        assert!(!policy_hits("README.md", "ship it \u{1F680}").is_empty());
        assert!(!policy_hits(".github/workflows/ci.yml", "cancel-in-progress: true").is_empty());
        assert!(!policy_hits(".github/workflows/ci.yml", "runs-on: self-hosted").is_empty());
        assert!(policy_hits("docs/a.md", "self-hosted is a word here").is_empty());
    }

    #[test]
    fn an_oversize_text_file_is_not_read_and_a_small_dash_still_fails() {
        let dir = std::env::temp_dir().join(format!("a22lm-hyg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let init = std::process::Command::new("git")
            .arg("init")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(init.status.success());
        let big = dir.join("big.md");
        {
            let mut file = std::fs::File::create(&big).unwrap();
            use std::io::Write;
            file.write_all("\u{2014}".as_bytes()).unwrap();
            file.set_len((TEXT_CAP as u64) + 1).unwrap();
        }
        let passed = run_hygiene(&dir).unwrap();
        assert!(passed.contains("passed"), "{passed}");
        std::fs::write(dir.join("note.md"), "a \u{2014} b").unwrap();
        let err = run_hygiene(&dir).unwrap_err();
        assert!(err.contains("em dash"), "{err}");
        std::fs::remove_file(dir.join("note.md")).unwrap();
        assert!(run_hygiene(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newline_in_the_name_cannot_hide_a_dash_or_a_weight() {
        let dir = std::env::temp_dir().join(format!("a22lm-hyg-nl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let init = std::process::Command::new("git")
            .arg("init")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(init.status.success());
        let dash_name = "part\nnote.md";
        std::fs::write(dir.join(dash_name), "a \u{2014} b").unwrap();
        let err = run_hygiene(&dir).unwrap_err();
        assert!(err.contains("em dash"), "{err}");
        std::fs::remove_file(dir.join(dash_name)).unwrap();
        // A newline after the suffix must still count as that suffix.
        let weight_name = "weights.bin\n";
        std::fs::write(dir.join(weight_name), [0_u8, 1, 2]).unwrap();
        let err = run_hygiene(&dir).unwrap_err();
        assert!(err.contains("forbidden"), "{err}");
        std::fs::remove_file(dir.join(weight_name)).unwrap();
        let py_name = "script.py\n";
        std::fs::write(dir.join(py_name), b"print(1)\n").unwrap();
        let err = run_hygiene(&dir).unwrap_err();
        assert!(err.contains("forbidden"), "{err}");
        std::fs::remove_file(dir.join(py_name)).unwrap();
        use std::os::unix::ffi::OsStrExt;
        let odd = std::ffi::OsStr::from_bytes(b"bad\xff.md");
        std::fs::write(dir.join(odd), b"x").unwrap();
        let err = run_hygiene(&dir).unwrap_err();
        assert!(err.contains("not UTF-8"), "{err}");
        std::fs::remove_file(dir.join(odd)).unwrap();
        assert!(run_hygiene(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
