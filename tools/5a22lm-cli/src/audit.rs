//! Language rules for cartridge source.
//!
//! The same six rules are stated in `tools/audit/auditor.s`. This module is
//! what CI runs. The 65816 file is assembled here so it cannot rot, and a
//! headless emulator runs that binary in a later wave (decision D14).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE_READ_CAP: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub rule: &'static str,
    pub path: String,
    pub line: usize,
    pub detail: String,
}

pub fn audit_repo(repo: &Path) -> Result<String, String> {
    let mut violations = Vec::new();
    audit_tree(&repo.join("src"), &mut violations)?;
    audit_tree(&repo.join("tools/audit"), &mut violations)?;
    for rel in git_visible(repo)? {
        if forbidden_tracked(&rel) {
            violations.push(Violation {
                rule: "R5",
                path: rel,
                line: 0,
                detail: "tracked weight or ROM image".to_string(),
            });
        }
    }
    if !violations.is_empty() {
        return Err(format_violations(&violations));
    }
    assemble_auditor(repo)?;
    let planted = planted_self_test()?;
    Ok(format!(
        "audit passed ({}), {planted}",
        count_sources(repo)?
    ))
}

pub fn audit_tree(dir: &Path, out: &mut Vec<Violation>) -> Result<(), String> {
    if !dir.exists() {
        return Err(format!("missing source directory {}", dir.display()));
    }
    let mut files = Vec::new();
    walk(dir, &mut files, 0)?;
    files.sort();
    for path in files {
        scan_file(&path, out)?;
    }
    Ok(())
}

fn scan_file(path: &Path, out: &mut Vec<Violation>) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("metadata {}: {e}", path.display()))?;
    if meta.file_type().is_symlink() {
        out.push(Violation {
            rule: "R1",
            path: path.display().to_string(),
            line: 0,
            detail: "cartridge source is a symlink".to_string(),
        });
        return Ok(());
    }
    // A fifo or device would block or hang if it were opened.
    if !meta.file_type().is_file() {
        out.push(Violation {
            rule: "R1",
            path: path.display().to_string(),
            line: 0,
            detail: "cartridge source is not a regular file".to_string(),
        });
        return Ok(());
    }
    let ext = ext_of(path);
    let rel = path.display().to_string();
    if ext != "s" && ext != "inc" {
        out.push(Violation {
            rule: "R1",
            path: rel,
            line: 0,
            detail: format!("cartridge source ended in .{ext}"),
        });
        return Ok(());
    }
    let bytes = crate::sfc::read_capped(path, SOURCE_READ_CAP)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| format!("read {}: source is not UTF-8", path.display()))?;
    if ext == "s" && !selects_65816(&text) {
        out.push(Violation {
            rule: "R6",
            path: rel.clone(),
            line: 0,
            detail: "cart .s file does not select the 65816".to_string(),
        });
    }
    for (idx, line) in text.lines().enumerate() {
        let code = code_portion(line);
        let lower = code.to_ascii_lowercase();
        if let Some(detail) = runtime_directive(&lower) {
            out.push(Violation {
                rule: "R2",
                path: rel.clone(),
                line: idx + 1,
                detail: detail.to_string(),
            });
        }
        // A backslash is an escape once `.feature string_escapes` is on, so
        // `\x2e\x2e` is `..`. An unquoted argument can be a `.define` that
        // expands to a path outside the tree. ca65 accepts both forms.
        match directive_path(&code, ".incbin") {
            Some(PathArg::Quoted(inc))
                if (inc.starts_with("tables/") || inc.contains("/tables/"))
                    && !inc.contains("..")
                    && !inc.contains('\\') => {}
            Some(PathArg::Quoted(inc)) => {
                out.push(Violation {
                    rule: "R3",
                    path: rel.clone(),
                    line: idx + 1,
                    detail: format!(".incbin \"{inc}\" is outside tables/"),
                });
            }
            Some(PathArg::Unquoted) => {
                out.push(Violation {
                    rule: "R3",
                    path: rel.clone(),
                    line: idx + 1,
                    detail: ".incbin argument is not a string".to_string(),
                });
            }
            None => {}
        }
        // ca65 joins an include name onto the source directory. "../" leaves
        // that directory. A leading "/" is rejected so an empty include-path
        // entry cannot open an absolute file.
        match directive_path(&code, ".include") {
            Some(PathArg::Quoted(inc))
                if inc.contains("..") || inc.starts_with('/') || inc.contains('\\') =>
            {
                out.push(Violation {
                    rule: "R3",
                    path: rel.clone(),
                    line: idx + 1,
                    detail: format!(".include \"{inc}\" leaves the source tree"),
                });
            }
            Some(PathArg::Unquoted) => {
                out.push(Violation {
                    rule: "R3",
                    path: rel.clone(),
                    line: idx + 1,
                    detail: ".include argument is not a string".to_string(),
                });
            }
            _ => {}
        }
        if coprocessor_operand(&lower) {
            out.push(Violation {
                rule: "R4",
                path: rel.clone(),
                line: idx + 1,
                detail: "SA-1 or Super FX register operand".to_string(),
            });
        }
    }
    Ok(())
}

fn selects_65816(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains(".p816")
        || lower.contains(".setcpu \"65816\"")
        || lower.contains(".setcpu '65816'")
}

/// cc65 runtime imports and macro packages. `.import` does not match
/// `.importzp` once the character after the word is checked, so both are listed.
fn runtime_directive(lower_code: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str)] = &[
        (".autoimport", "cc65 .autoimport"),
        (".forceimport", "cc65 .forceimport"),
        (".importzp", "cc65 runtime import"),
        (".import", "cc65 runtime import"),
        (".macpack", "cc65 .macpack"),
    ];
    WORDS
        .iter()
        .find(|(word, _)| directive_word(lower_code, word))
        .map(|(_, detail)| *detail)
}

fn directive_word(lower_code: &str, directive: &str) -> bool {
    let bytes = lower_code.as_bytes();
    let needle = directive.as_bytes();
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after = i + needle.len();
            let after_ok = after == bytes.len() || !bytes[after].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

enum PathArg {
    Quoted(String),
    Unquoted,
}

fn directive_path(code: &str, directive: &str) -> Option<PathArg> {
    let lower = code.to_ascii_lowercase();
    let idx = lower.find(directive)?;
    let after = idx + directive.len();
    if after < lower.len() && lower.as_bytes()[after].is_ascii_alphanumeric() {
        return None;
    }
    let rest = code[after..].trim();
    let Some(quote) = rest.chars().next() else {
        return Some(PathArg::Unquoted);
    };
    if quote != '"' && quote != '<' {
        return Some(PathArg::Unquoted);
    }
    let end = if quote == '"' { '"' } else { '>' };
    let body = &rest[1..];
    let Some(stop) = body.find(end) else {
        return Some(PathArg::Unquoted);
    };
    Some(PathArg::Quoted(body[..stop].to_string()))
}

/// A bank-0 address in the SA-1 or Super FX window. Leading zeros still count,
/// and underscores are ignored, because ca65 accepts `$03000`, `$00003000`,
/// and `$30_00` (with underline_in_numbers) as `lda $3000`. A longer value
/// such as `$7E3000` is a different bank and is not this window.
fn coprocessor_operand(lower_code: &str) -> bool {
    let b = lower_code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'$' {
            let rest = &lower_code[i + 1..];
            let digits: String = rest
                .chars()
                .take_while(|c| c.is_ascii_hexdigit() || *c == '_')
                .filter(|c| *c != '_')
                .collect();
            if let Some(addr) = bank0_addr(&digits)
                && ((0x2200..=0x23FF).contains(&addr) || (0x3000..=0x34FF).contains(&addr))
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn bank0_addr(digits: &str) -> Option<u16> {
    if digits.is_empty() {
        return None;
    }
    let significant = digits.trim_start_matches('0');
    if significant.len() > 4 {
        return None;
    }
    let significant = if significant.is_empty() { "0" } else { significant };
    u16::from_str_radix(significant, 16).ok()
}

fn code_portion(line: &str) -> String {
    let mut out = String::new();
    let mut in_string = false;
    for ch in line.chars() {
        if ch == '"' {
            in_string = !in_string;
            out.push(ch);
            continue;
        }
        if ch == ';' && !in_string {
            break;
        }
        out.push(ch);
    }
    out
}

/// Suffix after the last dot, in lower case. A control character does not
/// start a new suffix: `weights.bin` followed by a newline is still `bin`.
/// Trailing spaces and dots are removed first, so `weights.bin ` and
/// `weights.bin.` are still `bin`.
pub(crate) fn extension_key(rel: &str) -> String {
    let name = Path::new(rel)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(rel);
    let name = name.trim_end_matches(|c: char| c.is_whitespace() || c == '.');
    let ext = name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    let head = ext.split(|c: char| c.is_control()).next().unwrap_or("");
    head.to_ascii_lowercase()
}

pub fn forbidden_tracked(rel: &str) -> bool {
    let ext = extension_key(rel);
    matches!(
        ext.as_str(),
        "bin"
            | "pt"
            | "gguf"
            | "safetensors"
            | "nes"
            | "fds"
            | "rom"
            | "unf"
            | "dsk"
            | "sav"
            | "sfc"
            | "smc"
            | "gb"
            | "gbc"
            | "ppm"
    )
}

fn format_violations(items: &[Violation]) -> String {
    let shown: Vec<String> = items
        .iter()
        .take(50)
        .map(|v| format!("{}:{} {} {}", v.path, v.line, v.rule, v.detail))
        .collect();
    format!(
        "audit failed with {} violation(s):\n  {}",
        items.len(),
        shown.join("\n  ")
    )
}

fn count_sources(repo: &Path) -> Result<usize, String> {
    let mut n = 0;
    for dir in [repo.join("src"), repo.join("tools/audit")] {
        let mut files = Vec::new();
        walk(&dir, &mut files, 0)?;
        n += files.len();
    }
    Ok(n)
}

fn assemble_auditor(repo: &Path) -> Result<(), String> {
    let ca65 = find_tool("ca65")?;
    let src = repo.join("tools/audit/auditor.s");
    let dir = std::env::temp_dir().join(format!("a22lm-audit-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("temp dir: {e}"))?;
    let obj = dir.join("auditor.o");
    let out = Command::new(&ca65)
        .arg("--cpu")
        .arg("65816")
        .arg("-o")
        .arg(&obj)
        .arg(&src)
        .output()
        .map_err(|e| format!("spawn ca65: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("auditor.s failed to assemble:\n{err}"));
    }
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

pub fn find_tool(name: &str) -> Result<PathBuf, String> {
    let env_key = name.to_ascii_uppercase();
    if let Ok(explicit) = std::env::var(&env_key) {
        let p = PathBuf::from(&explicit);
        if p.is_file() {
            return Ok(p);
        }
        return Err(format!("{env_key}={explicit} is not a file"));
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let candidate = PathBuf::from(home).join(".local/cc65/bin").join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "cannot find {name}. Install cc65 V2.19, or set {env_key}, or put it on PATH"
    ))
}

fn planted_self_test() -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("a22lm-planted-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    fs::write(dir.join("src/bad.c"), "int main(void){return 0;}\n").map_err(|e| e.to_string())?;
    fs::write(dir.join("src/import.s"), ".p816\n.import _printf\n").map_err(|e| e.to_string())?;
    fs::write(dir.join("src/incbin.s"), ".p816\n.incbin \"weights.bin\"\n")
        .map_err(|e| e.to_string())?;
    fs::write(dir.join("src/gsu.s"), ".p816\nlda $3000\n").map_err(|e| e.to_string())?;
    fs::write(
        dir.join("src/comment.s"),
        ".p816\nlda $2134 ; $3000 is mentioned only here\n",
    )
    .map_err(|e| e.to_string())?;
    fs::write(dir.join("src/plain.s"), "lda $2134\n").map_err(|e| e.to_string())?;

    let mut found = Vec::new();
    audit_tree(&dir.join("src"), &mut found)?;
    let _ = fs::remove_dir_all(&dir);

    let rules: Vec<&str> = found.iter().map(|v| v.rule).collect();
    for (rule, name) in [
        ("R1", "non-assembly source"),
        ("R2", "runtime import"),
        ("R3", "incbin outside tables"),
        ("R4", "coprocessor operand"),
        ("R6", "missing .p816"),
    ] {
        if !rules.contains(&rule) {
            return Err(format!("planted self-test missed {rule} ({name})"));
        }
    }
    if found
        .iter()
        .any(|v| v.rule == "R4" && v.path.ends_with("comment.s"))
    {
        return Err("planted self-test flagged a coprocessor address inside a comment".to_string());
    }
    if !forbidden_tracked("build/game.sfc") || forbidden_tracked("src/rom_blank.s") {
        return Err("R5 extension check drifted".to_string());
    }
    Ok(format!(
        "planted self-test caught {} violations",
        found.len()
    ))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) -> Result<(), String> {
    if depth > 8 {
        return Err(format!("source tree too deep at {}", dir.display()));
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| format!("metadata: {e}"))?;
        // Record the link and do not follow it. scan_file rejects it.
        if meta.file_type().is_symlink() {
            out.push(path);
            continue;
        }
        if meta.is_dir() {
            walk(&path, out, depth + 1)?;
        } else {
            // A fifo, socket, or device is recorded too. scan_file rejects
            // it without opening it.
            out.push(path);
        }
    }
    Ok(())
}

fn ext_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Paths git would show, as raw names. The default listing quotes a newline
/// or a non-UTF-8 byte, and that quoted text is not the file, so a weight or
/// a policy hit inside it would be skipped. `-z` keeps one record per name.
pub(crate) fn git_visible(repo: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let mut files = Vec::new();
    for raw in out.stdout.split(|b| *b == 0) {
        if raw.is_empty() {
            continue;
        }
        let rel = std::str::from_utf8(raw).map_err(|_| {
            "git ls-files returned a name that is not UTF-8".to_string()
        })?;
        if !stays_in_repo(rel) {
            return Err(format!(
                "git ls-files returned a path outside the repo: {rel:?}"
            ));
        }
        files.push(rel.to_string());
    }
    Ok(files)
}

fn stays_in_repo(rel: &str) -> bool {
    let path = Path::new(rel);
    if rel.is_empty() || path.is_absolute() {
        return false;
    }
    path.components().all(|c| {
        matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_stripping_and_addresses() {
        assert_eq!(code_portion("lda $10 ; $3000"), "lda $10 ");
        assert!(!coprocessor_operand("lda $2134"));
        assert!(coprocessor_operand("lda $3000"));
        assert!(coprocessor_operand("lda $03000"));
        assert!(coprocessor_operand("lda $003000"));
        assert!(coprocessor_operand("lda $00003000"));
        assert!(coprocessor_operand("lda $30_00"));
        assert!(coprocessor_operand("lda $2200"));
        assert!(coprocessor_operand("lda $02200"));
        assert!(!coprocessor_operand("lda $7e3000"));
        assert!(!coprocessor_operand("lda $7e_3000"));
        assert!(matches!(
            directive_path(".incbin \"tables/w.bin\"", ".incbin"),
            Some(PathArg::Quoted(path)) if path == "tables/w.bin"
        ));
    }

    #[test]
    fn planted_rules_fire() {
        let msg = planted_self_test().unwrap();
        assert!(msg.contains("planted"));
    }

    #[test]
    fn an_oversize_source_file_is_rejected() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-cap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.s");
        {
            let mut file = std::fs::File::create(&big).unwrap();
            use std::io::Write;
            file.write_all(b".p816\n").unwrap();
            file.set_len((SOURCE_READ_CAP as u64) + 1).unwrap();
        }
        let err = audit_tree(&dir, &mut Vec::new()).unwrap_err();
        assert!(err.contains("byte cap"), "{err}");
        std::fs::write(&big, ".p816\nlda $10\n").unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        assert!(violations.is_empty(), "{violations:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_symlink_is_rejected_and_not_followed() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("gone.s");
        std::os::unix::fs::symlink("/no/such/5a22lm-audit-target", &link).unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        assert!(
            violations
                .iter()
                .any(|v| v.rule == "R1" && v.detail.contains("symlink")),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fifo_is_rejected_and_not_opened() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("pipe.s");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        assert!(
            violations
                .iter()
                .any(|v| { v.rule == "R1" && v.detail.contains("not a regular file") }),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_include_that_leaves_the_tree_is_rejected() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-inc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stay.s"), ".p816\n.include \"hw.inc\"\n").unwrap();
        std::fs::write(dir.join("leave.s"), ".p816\n.include \"../outside.s\"\n").unwrap();
        std::fs::write(dir.join("root.s"), ".p816\n.include \"/tmp/outside.s\"\n").unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        assert!(
            violations
                .iter()
                .any(|v| v.rule == "R3" && v.detail.contains("../outside.s")),
            "{violations:?}"
        );
        assert!(
            violations
                .iter()
                .any(|v| v.rule == "R3" && v.detail.contains("/tmp/outside.s")),
            "{violations:?}"
        );
        assert!(
            !violations
                .iter()
                .any(|v| v.path.ends_with("stay.s") && v.rule == "R3"),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_escaped_or_defined_path_is_rejected() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-esc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("esc.s"),
            ".p816\n.feature string_escapes\n.include \"\\x2e\\x2e/outside.s\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("def.s"),
            ".p816\n.define P \"../outside.s\"\n.include P\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("bin.s"),
            ".p816\n.feature string_escapes\n.incbin \"\\x2e\\x2e/secret.bin\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("defbin.s"),
            ".p816\n.define F \"../secret.bin\"\n.incbin F\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("stay.s"),
            ".p816\n.include \"hw.inc\"\n.incbin \"tables/w.bin\"\n",
        )
        .unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        for name in ["esc.s", "def.s", "bin.s", "defbin.s"] {
            assert!(
                violations
                    .iter()
                    .any(|v| v.rule == "R3" && v.path.ends_with(name)),
                "{name} {violations:?}"
            );
        }
        assert!(
            !violations.iter().any(|v| v.path.ends_with("stay.s")),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn autoimport_forceimport_and_macpack_are_rejected() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("auto.s"), ".p816\n.autoimport on\n").unwrap();
        std::fs::write(dir.join("force.s"), ".p816\n.forceimport _printf\n").unwrap();
        std::fs::write(dir.join("pack.s"), ".p816\n.macpack longbranch\n").unwrap();
        std::fs::write(dir.join("zp.s"), ".p816\n.importzp sp\n").unwrap();
        std::fs::write(dir.join("note.s"), ".p816\nlda $10 ; .macpack longbranch\n").unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        for (name, detail) in [
            ("auto.s", ".autoimport"),
            ("force.s", ".forceimport"),
            ("pack.s", ".macpack"),
            ("zp.s", "runtime import"),
        ] {
            assert!(
                violations
                    .iter()
                    .any(|v| v.rule == "R2" && v.path.ends_with(name) && v.detail.contains(detail)),
                "{name} {violations:?}"
            );
        }
        assert!(
            !violations.iter().any(|v| v.path.ends_with("note.s")),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_trailing_space_or_dot_does_not_hide_the_suffix() {
        assert_eq!(extension_key("weights.bin "), "bin");
        assert_eq!(extension_key("weights.bin."), "bin");
        assert_eq!(extension_key("weights.bin.\n"), "bin");
        assert_eq!(extension_key("script.py "), "py");
        assert_eq!(extension_key("note.md "), "md");
        assert_eq!(extension_key("weights.bin\n"), "bin");
        assert_eq!(extension_key("part\nnote.md"), "md");
        assert!(forbidden_tracked("weights.bin "));
        assert!(forbidden_tracked("weights.bin."));
    }

    #[test]
    fn a_define_alias_of_a_directive_is_rejected() {
        let dir = std::env::temp_dir().join(format!("a22lm-audit-alias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("bin.s"),
            ".p816\n.define bin .incbin\nbin \"../outside/secret.bin\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("imp.s"), ".p816\n.define imp .import\nimp _printf\n").unwrap();
        let mut violations = Vec::new();
        audit_tree(&dir, &mut violations).unwrap();
        assert!(
            violations
                .iter()
                .any(|v| v.rule == "R3" && v.path.ends_with("bin.s")),
            "{violations:?}"
        );
        assert!(
            violations
                .iter()
                .any(|v| v.rule == "R2" && v.path.ends_with("imp.s")),
            "{violations:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_parent_path_is_outside_the_repo() {
        assert!(stays_in_repo("src/rom_blank.s"));
        assert!(stays_in_repo("./src/rom_blank.s"));
        assert!(!stays_in_repo("../outside.md"));
        assert!(!stays_in_repo("/etc/passwd"));
        assert!(!stays_in_repo(""));
    }
}
