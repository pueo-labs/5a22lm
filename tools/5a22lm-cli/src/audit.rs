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
        let lower = lower_code(&code);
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

/// A bank-0 address in the SA-1 or Super FX window. ca65 folds `$03000`,
/// `12288`, `%0011000000000000`, `12_288`, `$2FFF+1+1`, `$1800<<1`,
/// `$1800*2`, `$6000/2`, `~$CFFF&$FFFF`, `>$013000<<8`, and `'0'<<8` to
/// `lda $3000`. A literal expression uses ca65 precedence, including the
/// byte operators `<`, `>`, and `^` and a character constant. A symbol stops
/// the fold, so `stz vmadd+1` stays clean. `$7E3000` is a different bank.
fn coprocessor_operand(lower_code: &str) -> bool {
    let b = lower_code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if starts_expr(b, i) && expr_in_window(&lower_code[i..]) {
            return true;
        }
        i += 1;
    }
    false
}

fn starts_literal(bytes: &[u8], i: usize) -> bool {
    let c = bytes[i];
    if c == b'$' || c == b'%' {
        return true;
    }
    if !c.is_ascii_digit() {
        return false;
    }
    if i == 0 {
        return true;
    }
    let prev = bytes[i - 1];
    !(prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'$' || prev == b'%')
}

fn starts_expr(bytes: &[u8], i: usize) -> bool {
    if starts_literal(bytes, i)
        || bytes[i] == b'~'
        || bytes[i] == b'('
        || bytes[i] == b'^'
        || bytes[i] == b'\''
    {
        return true;
    }
    if bytes[i] == b'<' && !two_char_op(bytes, i) {
        return true;
    }
    if bytes[i] == b'>' && !two_char_op(bytes, i) {
        return true;
    }
    bytes[i] == b'.'
        && (dot_word_at(bytes, i, b"bitnot")
            || dot_word_at(bytes, i, b"lobyte")
            || dot_word_at(bytes, i, b"hibyte")
            || dot_word_at(bytes, i, b"bankbyte"))
}

/// `<<`, `>>`, `<=`, `>=`, and `<>` are not the one-byte operators.
fn two_char_op(bytes: &[u8], i: usize) -> bool {
    let Some(second) = bytes.get(i + 1) else {
        return false;
    };
    *second == bytes[i] || *second == b'=' || (bytes[i] == b'<' && *second == b'>')
}

fn dot_word_at(bytes: &[u8], i: usize, name: &[u8]) -> bool {
    if bytes.get(i) != Some(&b'.') {
        return false;
    }
    let start = i + 1;
    let end = start + name.len();
    bytes.get(start..end) == Some(name) && !bytes.get(end).is_some_and(u8::is_ascii_alphabetic)
}

fn in_coprocessor_window(addr: i64) -> bool {
    (0x2200..=0x23FF).contains(&addr) || (0x3000..=0x34FF).contains(&addr)
}

fn expr_in_window(text: &str) -> bool {
    let mut parser = Parser { text, at: 0 };
    match parse_expr(&mut parser, 0) {
        Fold::Flag => true,
        Fold::Value(value) => in_coprocessor_window(value),
        Fold::None => false,
    }
}

enum Fold {
    None,
    Value(i64),
    /// Nested past the depth cap, or a literal that does not fit. Fail closed.
    Flag,
}

enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    Shl,
    Shr,
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if c == ' ' || c == '\t' {
                self.at += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn eat_dot(&mut self, name: &str) -> bool {
        self.skip_ws();
        let rest = self.rest();
        if !rest.starts_with('.') {
            return false;
        }
        let after = &rest[1..];
        if !after.starts_with(name) {
            return false;
        }
        let end = name.len();
        if after
            .as_bytes()
            .get(end)
            .is_some_and(u8::is_ascii_alphabetic)
        {
            return false;
        }
        self.at += 1 + name.len();
        true
    }

    fn literal(&mut self) -> Fold {
        self.skip_ws();
        let bytes = self.rest().as_bytes();
        if bytes.is_empty() {
            return Fold::None;
        }
        if bytes[0] == b'\'' {
            return self.char_literal();
        }
        let radix: i64 = if bytes[0] == b'$' {
            self.at += 1;
            16
        } else if bytes[0] == b'%' {
            self.at += 1;
            2
        } else if bytes[0].is_ascii_digit() {
            10
        } else {
            return Fold::None;
        };
        let bytes = self.rest().as_bytes();
        let mut acc: i64 = 0;
        let mut any_digit = false;
        let mut n = 0;
        while n < bytes.len() {
            let c = bytes[n];
            if c == b'_' {
                n += 1;
                continue;
            }
            let Some(digit) = digit_value(c, radix) else {
                break;
            };
            any_digit = true;
            let Some(next) = acc.checked_mul(radix).and_then(|v| v.checked_add(digit)) else {
                return Fold::Flag;
            };
            acc = next;
            n += 1;
        }
        if !any_digit {
            return Fold::None;
        }
        self.at += n;
        Fold::Value(acc)
    }

    fn char_literal(&mut self) -> Fold {
        let bytes = self.rest().as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'\'' && bytes[1] != b'\'' && bytes[2] == b'\'' {
            let value = i64::from(bytes[1]);
            self.at += 3;
            return Fold::Value(value);
        }
        Fold::None
    }
}

fn digit_value(c: u8, radix: i64) -> Option<i64> {
    let value = match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => return None,
    } as i64;
    if value < radix { Some(value) } else { None }
}

fn parse_expr(parser: &mut Parser<'_>, depth: u32) -> Fold {
    if depth > 32 {
        return Fold::Flag;
    }
    let mut left = parse_term(parser, depth);
    while let Some(op) = take_expr_op(parser) {
        let right = parse_term(parser, depth);
        left = fold_bin(left, right, op);
    }
    left
}

fn parse_term(parser: &mut Parser<'_>, depth: u32) -> Fold {
    let start = parser.at;
    let mut left = parse_unary(parser, depth);
    if matches!(left, Fold::None) && parser.at == start {
        return Fold::None;
    }
    while let Some(op) = take_term_op(parser) {
        let right = parse_unary(parser, depth);
        left = fold_bin(left, right, op);
    }
    left
}

fn parse_unary(parser: &mut Parser<'_>, depth: u32) -> Fold {
    if depth > 32 {
        return Fold::Flag;
    }
    parser.skip_ws();
    if parser.eat_ascii("~") || parser.eat_dot("bitnot") {
        return fold_not(parse_unary(parser, depth + 1));
    }
    if parser.eat_ascii("+") {
        return parse_unary(parser, depth + 1);
    }
    if parser.eat_ascii("-") {
        return fold_neg(parse_unary(parser, depth + 1));
    }
    // `<<`, `<=`, and `<>` are not the low-byte operator. `>>` and `>=`
    // are not the high-byte operator.
    if !parser.rest().starts_with("<<")
        && !parser.rest().starts_with("<=")
        && !parser.rest().starts_with("<>")
        && (parser.eat_ascii("<") || parser.eat_dot("lobyte"))
    {
        return fold_byte(parse_unary(parser, depth + 1), 0);
    }
    if !parser.rest().starts_with(">>")
        && !parser.rest().starts_with(">=")
        && (parser.eat_ascii(">") || parser.eat_dot("hibyte"))
    {
        return fold_byte(parse_unary(parser, depth + 1), 8);
    }
    if parser.eat_ascii("^") || parser.eat_dot("bankbyte") {
        return fold_byte(parse_unary(parser, depth + 1), 16);
    }
    parse_primary(parser, depth)
}

fn parse_primary(parser: &mut Parser<'_>, depth: u32) -> Fold {
    if depth > 32 {
        return Fold::Flag;
    }
    parser.skip_ws();
    if parser.eat_ascii("(") {
        let inner = parse_expr(parser, depth + 1);
        parser.skip_ws();
        let _ = parser.eat_ascii(")");
        return inner;
    }
    parser.literal()
}

impl<'a> Parser<'a> {
    fn eat_ascii(&mut self, token: &str) -> bool {
        self.skip_ws();
        if self.rest().starts_with(token) {
            self.at += token.len();
            true
        } else {
            false
        }
    }
}

fn take_expr_op(parser: &mut Parser<'_>) -> Option<Bin> {
    parser.skip_ws();
    if parser.rest().starts_with("||") {
        return None;
    }
    if parser.eat_dot("bitor") {
        return Some(Bin::Or);
    }
    let op = match parser.rest().chars().next() {
        Some('+') => Some(Bin::Add),
        Some('-') => Some(Bin::Sub),
        Some('|') => Some(Bin::Or),
        _ => None,
    }?;
    parser.at += 1;
    Some(op)
}

fn take_term_op(parser: &mut Parser<'_>) -> Option<Bin> {
    parser.skip_ws();
    if parser.rest().starts_with("<<") {
        parser.at += 2;
        return Some(Bin::Shl);
    }
    if parser.rest().starts_with(">>") {
        parser.at += 2;
        return Some(Bin::Shr);
    }
    if parser.rest().starts_with("&&") {
        return None;
    }
    if parser.eat_dot("shl") {
        return Some(Bin::Shl);
    }
    if parser.eat_dot("shr") {
        return Some(Bin::Shr);
    }
    if parser.eat_dot("mod") {
        return Some(Bin::Mod);
    }
    if parser.eat_dot("bitand") {
        return Some(Bin::And);
    }
    if parser.eat_dot("bitxor") {
        return Some(Bin::Xor);
    }
    let op = match parser.rest().chars().next() {
        Some('*') => Some(Bin::Mul),
        Some('/') => Some(Bin::Div),
        Some('&') => Some(Bin::And),
        Some('^') => Some(Bin::Xor),
        _ => None,
    }?;
    parser.at += 1;
    Some(op)
}

fn fold_bin(left: Fold, right: Fold, op: Bin) -> Fold {
    match (left, right) {
        (Fold::Flag, _) | (_, Fold::Flag) => Fold::Flag,
        (Fold::Value(a), Fold::Value(b)) => match apply_bin(op, a, b) {
            Some(value) => Fold::Value(value),
            None => Fold::Value(a),
        },
        (Fold::Value(a), Fold::None) => Fold::Value(a),
        _ => Fold::None,
    }
}

fn apply_bin(op: Bin, a: i64, b: i64) -> Option<i64> {
    let a32 = a as i32;
    let b32 = b as i32;
    Some(match op {
        Bin::Add => i64::from(a32.wrapping_add(b32)),
        Bin::Sub => i64::from(a32.wrapping_sub(b32)),
        Bin::Mul => i64::from(a32.wrapping_mul(b32)),
        Bin::Div => i64::from(a32.checked_div(b32)?),
        Bin::Mod => i64::from(a32.checked_rem(b32)?),
        Bin::And => i64::from((a as u32) & (b as u32)),
        Bin::Or => i64::from((a as u32) | (b as u32)),
        Bin::Xor => i64::from((a as u32) ^ (b as u32)),
        Bin::Shl => logical_shift(a, b, true)?,
        Bin::Shr => logical_shift(a, b, false)?,
    })
}

fn logical_shift(a: i64, count: i64, left: bool) -> Option<i64> {
    if !(0..32).contains(&count) {
        return None;
    }
    let count = u32::try_from(count).unwrap_or(0);
    let bits = a as u32;
    Some(i64::from(if left { bits << count } else { bits >> count }))
}

fn fold_not(value: Fold) -> Fold {
    match value {
        Fold::Value(n) => Fold::Value(i64::from(!(n as u32))),
        other => other,
    }
}

fn fold_neg(value: Fold) -> Fold {
    match value {
        Fold::Value(n) => Fold::Value(i64::from((n as i32).wrapping_neg())),
        other => other,
    }
}

fn fold_byte(value: Fold, shift: u32) -> Fold {
    match value {
        Fold::Value(n) => Fold::Value(i64::from((n as u32 >> shift) & 0xFF)),
        other => other,
    }
}

/// Lowercase a code line, but keep a character constant's byte. `'A'+$34BE`
/// is `$34FF` in the Super FX window. Lowercasing the letter first would
/// move that sum out of the window. Bytes inside double quotes still fold,
/// so an include path is unchanged.
fn lower_code(code: &str) -> String {
    let bytes = code.as_bytes();
    let mut out = String::with_capacity(code.len());
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let ch = code[i..].chars().next().unwrap_or('\u{FFFD}');
        if ch == '"' {
            in_string = !in_string;
            out.push(ch);
            i += 1;
            continue;
        }
        if !in_string
            && ch == '\''
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii()
            && bytes[i + 1] != b'\''
            && bytes[i + 2] == b'\''
        {
            out.push_str(&code[i..i + 3]);
            i += 3;
            continue;
        }
        out.push(ch.to_ascii_lowercase());
        i += ch.len_utf8();
    }
    out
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
        assert!(coprocessor_operand("lda 12288"));
        assert!(coprocessor_operand("lda %0011000000000000"));
        assert!(coprocessor_operand("lda $2fff+1"));
        assert!(coprocessor_operand("lda $2fff + 1"));
        assert!(coprocessor_operand("lda $21ff+1"));
        assert!(coprocessor_operand("lda $2200"));
        assert!(coprocessor_operand("lda $02200"));
        assert!(coprocessor_operand("lda $2ffe+1+1"));
        assert!(coprocessor_operand("lda $2ffe + 1 + 1"));
        assert!(coprocessor_operand("lda $3002-1-1"));
        assert!(coprocessor_operand("lda $1800<<1"));
        assert!(coprocessor_operand("lda $1800*2"));
        assert!(coprocessor_operand("lda $6000/2"));
        assert!(coprocessor_operand("lda $c000>>2"));
        assert!(coprocessor_operand("lda $2ffe--2"));
        assert!(coprocessor_operand("lda $2fff++1"));
        assert!(coprocessor_operand("lda $2fff+(1)"));
        assert!(coprocessor_operand("lda $2fff+(2-1)"));
        assert!(coprocessor_operand("lda 12_288"));
        assert!(coprocessor_operand("lda %0011_0000_0000_0000"));
        assert!(coprocessor_operand("lda $1000+$1000<<1"));
        assert!(coprocessor_operand("lda $1000<<1+$1000"));
        assert!(coprocessor_operand("lda 1000+100*112+88"));
        assert!(coprocessor_operand("lda $2000|$1000"));
        assert!(coprocessor_operand("lda $2000^$1000"));
        assert!(coprocessor_operand("lda ~$cfff&$ffff"));
        assert!(coprocessor_operand("lda .bitnot $cfff & $ffff"));
        assert!(coprocessor_operand("lda $1800 .shl 1"));
        assert!(coprocessor_operand("lda 2*6144"));
        assert!(coprocessor_operand("lda $8000 .mod $5000"));
        assert!(coprocessor_operand("lda >$013000<<8"));
        assert!(coprocessor_operand("lda <$000130<<8"));
        assert!(coprocessor_operand("lda ^$300000<<8"));
        assert!(coprocessor_operand("lda .lobyte($000130)<<8"));
        assert!(coprocessor_operand("lda .hibyte($013000)<<8"));
        assert!(coprocessor_operand("lda .bankbyte($300000)<<8"));
        assert!(coprocessor_operand("lda >$013000 << 8 | $00"));
        assert!(coprocessor_operand("lda '0'<<8"));
        assert!(coprocessor_operand("lda '0' << 8"));
        assert!(coprocessor_operand("lda '0'*256"));
        assert!(coprocessor_operand(&lower_code("lda 'A'+$34BE")));
        assert!(!coprocessor_operand("lda '0'"));
        assert!(!coprocessor_operand(".byte '5', 'a'"));
        assert!(!coprocessor_operand("don't"));
        assert_eq!(
            lower_code(".INCLUDE \"Tables/W.BIN\""),
            ".include \"tables/w.bin\""
        );
        assert!(coprocessor_operand("lda $2800+$0800"));
        assert!(coprocessor_operand("lda $3500-1"));
        assert!(!coprocessor_operand("lda $7e3000"));
        assert!(!coprocessor_operand("lda $7e_3000"));
        assert!(!coprocessor_operand("lda 77824"));
        assert!(!coprocessor_operand("lda $3100&$ff"));
        assert!(!coprocessor_operand("stz vmadd+1"));
        assert!(!coprocessor_operand("lda $1d+1"));
        assert!(!coprocessor_operand(".res 21 - (* - title), $20"));
        assert!(!coprocessor_operand(".byte (i * 17 + 3) & 255"));
        assert!(!coprocessor_operand(".byte \"<unk>\""));
        assert!(!coprocessor_operand(".byte \"</s>\""));
        assert!(!coprocessor_operand(
            ".assert * < $ffc0, error, \"attn bench overflowed the header\""
        ));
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
