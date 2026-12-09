//! Language rules for cartridge source.
//!
//! The same six rules are stated in `tools/audit/auditor.s`. This module is
//! what CI runs. The 65816 file is assembled here so it cannot rot, and a
//! headless emulator runs that binary in a later wave (decision D14).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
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
        if import_directive(&lower) {
            out.push(Violation {
                rule: "R2",
                path: rel.clone(),
                line: idx + 1,
                detail: "cc65 runtime import".to_string(),
            });
        }
        if let Some(inc) = incbin_path(&code) {
            let ok =
                (inc.starts_with("tables/") || inc.contains("/tables/")) && !inc.contains("..");
            if !ok {
                out.push(Violation {
                    rule: "R3",
                    path: rel.clone(),
                    line: idx + 1,
                    detail: format!(".incbin \"{inc}\" is outside tables/"),
                });
            }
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

fn import_directive(lower_code: &str) -> bool {
    let bytes = lower_code.as_bytes();
    let needle = b".import";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let boundary_before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if boundary_before {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn incbin_path(code: &str) -> Option<String> {
    let lower = code.to_ascii_lowercase();
    let idx = lower.find(".incbin")?;
    let rest = code[idx + ".incbin".len()..].trim();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '<' {
        return None;
    }
    let end = if quote == '"' { '"' } else { '>' };
    let body = &rest[1..];
    let stop = body.find(end)?;
    Some(body[..stop].to_string())
}

fn coprocessor_operand(lower_code: &str) -> bool {
    let b = lower_code.as_bytes();
    let mut i = 0;
    while i + 5 <= b.len() {
        if b[i] == b'$' {
            let hex = &lower_code[i + 1..];
            let digits: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            if digits.len() == 4
                && let Ok(addr) = u16::from_str_radix(&digits, 16)
                && ((0x2200..=0x23FF).contains(&addr) || (0x3000..=0x34FF).contains(&addr))
            {
                return true;
            }
        }
        i += 1;
    }
    false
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

pub fn forbidden_tracked(rel: &str) -> bool {
    let ext = Path::new(rel)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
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
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk(&path, out, depth + 1)?;
        } else if meta.is_file() {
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

fn git_visible(repo: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .arg("ls-files")
        .arg("--cached")
        .arg("--others")
        .arg("--exclude-standard")
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|s| s.to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_stripping_and_addresses() {
        assert_eq!(code_portion("lda $10 ; $3000"), "lda $10 ");
        assert!(!coprocessor_operand("lda $2134"));
        assert!(coprocessor_operand("lda $3000"));
        assert!(coprocessor_operand("lda $2200"));
        assert!(!coprocessor_operand("lda $7e3000"));
        assert_eq!(
            incbin_path(".incbin \"tables/w.bin\"").as_deref(),
            Some("tables/w.bin")
        );
    }

    #[test]
    fn planted_rules_fire() {
        let msg = planted_self_test().unwrap();
        assert!(msg.contains("planted"));
    }
}
