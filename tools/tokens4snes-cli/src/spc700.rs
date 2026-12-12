//! A small original SPC700 assembler for the project's own sound programs.
//!
//! It accepts the documented native operand forms listed in `encode` and
//! nothing else: no macros, no includes and no binary imports. A program
//! without an `org` line is position independent and keeps the historical
//! 256-byte station limit. A program that starts with `org $xxxx` may use
//! absolute labels (`call`, `jmp`) and equates such as `bars = $1400`.
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
enum Addr {
    Lit(u16),
    Label(String),
}

#[derive(Clone, Debug)]
enum Op {
    A,
    X,
    Y,
    Ya,
    Sp,
    Imm(u8),
    Dp(u8),
    DpX(u8),
    DpY(u8),
    Abs(Addr),
    AbsX(Addr),
    AbsY(Addr),
    IndX(u8),
    IndY(u8),
    Ix,
    IxInc,
    Bit(u8, u8),
    Target(String),
}

fn hex(s: &str) -> Option<(u32, usize)> {
    let digits = s.strip_prefix('$')?;
    if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((u32::from_str_radix(digits, 16).ok()?, digits.len()))
}

fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b == b'_')
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

struct Ctx<'a> {
    equates: &'a BTreeMap<String, (u32, usize)>,
}

impl Ctx<'_> {
    /// A literal or equate. Two hex digits name the direct page, four an absolute address.
    fn value(&self, s: &str) -> Option<(u32, usize)> {
        hex(s).or_else(|| self.equates.get(s).copied())
    }

    fn operand(&self, raw: &str) -> Result<Op, String> {
        let s = raw.trim();
        Ok(match s {
            "a" => Op::A,
            "x" => Op::X,
            "y" => Op::Y,
            "ya" => Op::Ya,
            "sp" => Op::Sp,
            "(x)" => Op::Ix,
            "(x)+" => Op::IxInc,
            _ => {
                if let Some(imm) = s.strip_prefix('#') {
                    let (v, digits) = self
                        .value(imm)
                        .ok_or_else(|| format!("bad immediate {s}"))?;
                    if digits > 2 || v > 0xff {
                        return Err(format!("immediate {s} exceeds a byte"));
                    }
                    return Ok(Op::Imm(v as u8));
                }
                if let Some(inner) = s.strip_prefix('[') {
                    if let Some(dp) = inner.strip_suffix("]+y") {
                        return Ok(Op::IndY(self.dp(dp)?));
                    }
                    if let Some(dp) = inner.strip_suffix("+x]") {
                        return Ok(Op::IndX(self.dp(dp)?));
                    }
                    return Err(format!("bad indirect operand {s}"));
                }
                if let Some((base, bit)) = s.split_once('.') {
                    let bit: u8 = bit.parse().map_err(|_| format!("bad bit {s}"))?;
                    if bit > 7 {
                        return Err(format!("bit {s} exceeds 7"));
                    }
                    return Ok(Op::Bit(self.dp(base)?, bit));
                }
                for (suffix, index) in [("+x", 'x'), ("+y", 'y')] {
                    if let Some(base) = s.strip_suffix(suffix) {
                        return Ok(match (self.value(base), index) {
                            (Some((v, 2)), 'x') if v <= 0xff => Op::DpX(v as u8),
                            (Some((v, 2)), _) if v <= 0xff => Op::DpY(v as u8),
                            (Some((v, 4)), 'x') => Op::AbsX(Addr::Lit(v as u16)),
                            (Some((v, 4)), _) => Op::AbsY(Addr::Lit(v as u16)),
                            (None, 'x') if valid_name(base) => Op::AbsX(Addr::Label(base.into())),
                            (None, _) if valid_name(base) => Op::AbsY(Addr::Label(base.into())),
                            _ => return Err(format!("bad indexed operand {s}")),
                        });
                    }
                }
                match self.value(s) {
                    Some((v, 2)) if v <= 0xff => Op::Dp(v as u8),
                    Some((v, 4)) => Op::Abs(Addr::Lit(v as u16)),
                    Some(_) => return Err(format!("expected two or four hex digits: {s}")),
                    None if valid_name(s) => Op::Target(s.into()),
                    None => return Err(format!("unknown SPC operand {s}")),
                }
            }
        })
    }

    fn dp(&self, s: &str) -> Result<u8, String> {
        match self.value(s.trim()) {
            Some((v, 2)) if v <= 0xff => Ok(v as u8),
            _ => Err(format!("expected a direct-page byte: {s}")),
        }
    }
}

enum Emit {
    Bytes(Vec<u8>),
    /// Bytes, then a two-byte absolute address.
    Absolute(Vec<u8>, Addr),
    /// Bytes, then a signed offset to a label.
    Branch(Vec<u8>, String),
}

fn alu(base: u8, dst: &Op, src: &Op) -> Option<Emit> {
    use Op::*;
    Some(match (dst, src) {
        (A, Ix) => Emit::Bytes(vec![base + 0x06]),
        (A, Dp(d)) => Emit::Bytes(vec![base + 0x04, *d]),
        (A, Abs(a)) => Emit::Absolute(vec![base + 0x05], a.clone()),
        (A, Target(l)) => Emit::Absolute(vec![base + 0x05], Addr::Label(l.clone())),
        (A, IndX(d)) => Emit::Bytes(vec![base + 0x07, *d]),
        (A, Imm(i)) => Emit::Bytes(vec![base + 0x08, *i]),
        (Dp(d), Dp(s)) => Emit::Bytes(vec![base + 0x09, *s, *d]),
        (A, DpX(d)) => Emit::Bytes(vec![base + 0x14, *d]),
        (A, AbsX(a)) => Emit::Absolute(vec![base + 0x15], a.clone()),
        (A, AbsY(a)) => Emit::Absolute(vec![base + 0x16], a.clone()),
        (A, IndY(d)) => Emit::Bytes(vec![base + 0x17, *d]),
        (Dp(d), Imm(i)) => Emit::Bytes(vec![base + 0x18, *i, *d]),
        _ => return None,
    })
}

fn shift(codes: [u8; 4], op: &Op) -> Option<Emit> {
    // A, dp, dp+X, !abs
    Some(match op {
        Op::A => Emit::Bytes(vec![codes[0]]),
        Op::Dp(d) => Emit::Bytes(vec![codes[1], *d]),
        Op::DpX(d) => Emit::Bytes(vec![codes[2], *d]),
        Op::Abs(a) => Emit::Absolute(vec![codes[3]], a.clone()),
        _ => return None,
    })
}

fn encode(op: &str, args: &[Op]) -> Option<Emit> {
    use Op::*;
    let b = |v: Vec<u8>| Some(Emit::Bytes(v));
    match (op, args) {
        ("nop", []) => b(vec![0x00]),
        ("clrp", []) => b(vec![0x20]),
        ("setp", []) => b(vec![0x40]),
        ("clrc", []) => b(vec![0x60]),
        ("setc", []) => b(vec![0x80]),
        ("notc", []) => b(vec![0xed]),
        ("clrv", []) => b(vec![0xe0]),
        ("ei", []) => b(vec![0xa0]),
        ("di", []) => b(vec![0xc0]),
        ("ret", []) => b(vec![0x6f]),
        ("xcn", [A]) => b(vec![0x9f]),
        ("mul", [Ya]) => b(vec![0xcf]),
        ("div", [Ya, X]) => b(vec![0x9e]),
        ("push", [A]) => b(vec![0x2d]),
        ("push", [X]) => b(vec![0x4d]),
        ("push", [Y]) => b(vec![0x6d]),
        ("pop", [A]) => b(vec![0xae]),
        ("pop", [X]) => b(vec![0xce]),
        ("pop", [Y]) => b(vec![0xee]),
        ("call", [Abs(a)]) => Some(Emit::Absolute(vec![0x3f], a.clone())),
        ("call", [Target(l)]) => Some(Emit::Absolute(vec![0x3f], Addr::Label(l.clone()))),
        ("jmp", [Abs(a)]) => Some(Emit::Absolute(vec![0x5f], a.clone())),
        ("jmp", [Target(l)]) => Some(Emit::Absolute(vec![0x5f], Addr::Label(l.clone()))),
        ("movw", [Ya, Dp(d)]) => b(vec![0xba, *d]),
        ("movw", [Dp(d), Ya]) => b(vec![0xda, *d]),
        ("incw", [Dp(d)]) => b(vec![0x3a, *d]),
        ("decw", [Dp(d)]) => b(vec![0x1a, *d]),
        ("addw", [Ya, Dp(d)]) => b(vec![0x7a, *d]),
        ("subw", [Ya, Dp(d)]) => b(vec![0x9a, *d]),
        ("cmpw", [Ya, Dp(d)]) => b(vec![0x5a, *d]),
        ("set1", [Bit(d, bit)]) => b(vec![0x02 | bit << 5, *d]),
        ("clr1", [Bit(d, bit)]) => b(vec![0x12 | bit << 5, *d]),
        ("bbs", [Bit(d, bit), Target(l)]) => {
            Some(Emit::Branch(vec![0x03 | bit << 5, *d], l.clone()))
        }
        ("bbc", [Bit(d, bit), Target(l)]) => {
            Some(Emit::Branch(vec![0x13 | bit << 5, *d], l.clone()))
        }
        ("cbne", [Dp(d), Target(l)]) => Some(Emit::Branch(vec![0x2e, *d], l.clone())),
        ("dbnz", [Dp(d), Target(l)]) => Some(Emit::Branch(vec![0x6e, *d], l.clone())),
        ("dbnz", [Y, Target(l)]) => Some(Emit::Branch(vec![0xfe], l.clone())),
        ("bpl" | "bmi" | "bvc" | "bvs" | "bcc" | "bcs" | "bne" | "beq" | "bra", [Target(l)]) => {
            let code = match op {
                "bpl" => 0x10,
                "bmi" => 0x30,
                "bvc" => 0x50,
                "bvs" => 0x70,
                "bcc" => 0x90,
                "bcs" => 0xb0,
                "bne" => 0xd0,
                "beq" => 0xf0,
                _ => 0x2f,
            };
            Some(Emit::Branch(vec![code], l.clone()))
        }
        ("or", [d, s]) => alu(0x00, d, s),
        ("and", [d, s]) => alu(0x20, d, s),
        ("eor", [d, s]) => alu(0x40, d, s),
        ("cmp", [X, Imm(i)]) => b(vec![0xc8, *i]),
        ("cmp", [X, Dp(d)]) => b(vec![0x3e, *d]),
        ("cmp", [Y, Imm(i)]) => b(vec![0xad, *i]),
        ("cmp", [Y, Dp(d)]) => b(vec![0x7e, *d]),
        ("cmp", [d, s]) => alu(0x60, d, s),
        ("adc", [d, s]) => alu(0x80, d, s),
        ("sbc", [d, s]) => alu(0xa0, d, s),
        ("asl", [o]) => shift([0x1c, 0x0b, 0x1b, 0x0c], o),
        ("rol", [o]) => shift([0x3c, 0x2b, 0x3b, 0x2c], o),
        ("lsr", [o]) => shift([0x5c, 0x4b, 0x5b, 0x4c], o),
        ("ror", [o]) => shift([0x7c, 0x6b, 0x7b, 0x6c], o),
        ("inc", [X]) => b(vec![0x3d]),
        ("inc", [Y]) => b(vec![0xfc]),
        ("inc", [o]) => shift([0xbc, 0xab, 0xbb, 0xac], o),
        ("dec", [X]) => b(vec![0x1d]),
        ("dec", [Y]) => b(vec![0xdc]),
        ("dec", [o]) => shift([0x9c, 0x8b, 0x9b, 0x8c], o),
        ("mov", [dst, src]) => mov(dst, src),
        _ => None,
    }
}

fn mov(dst: &Op, src: &Op) -> Option<Emit> {
    use Op::*;
    let b = |v: Vec<u8>| Some(Emit::Bytes(v));
    let abs = |code: u8, a: &Addr| Some(Emit::Absolute(vec![code], a.clone()));
    let label = |code: u8, l: &String| Some(Emit::Absolute(vec![code], Addr::Label(l.clone())));
    match (dst, src) {
        (A, Imm(i)) => b(vec![0xe8, *i]),
        (A, Ix) => b(vec![0xe6]),
        (A, IxInc) => b(vec![0xbf]),
        (A, Dp(d)) => b(vec![0xe4, *d]),
        (A, DpX(d)) => b(vec![0xf4, *d]),
        (A, Abs(a)) => abs(0xe5, a),
        (A, Target(l)) => label(0xe5, l),
        (A, AbsX(a)) => abs(0xf5, a),
        (A, AbsY(a)) => abs(0xf6, a),
        (A, IndX(d)) => b(vec![0xe7, *d]),
        (A, IndY(d)) => b(vec![0xf7, *d]),
        (X, Imm(i)) => b(vec![0xcd, *i]),
        (X, Dp(d)) => b(vec![0xf8, *d]),
        (X, DpY(d)) => b(vec![0xf9, *d]),
        (X, Abs(a)) => abs(0xe9, a),
        (Y, Imm(i)) => b(vec![0x8d, *i]),
        (Y, Dp(d)) => b(vec![0xeb, *d]),
        (Y, DpX(d)) => b(vec![0xfb, *d]),
        (Y, Abs(a)) => abs(0xec, a),
        (Ix, A) => b(vec![0xc6]),
        (IxInc, A) => b(vec![0xaf]),
        (Dp(d), A) => b(vec![0xc4, *d]),
        (DpX(d), A) => b(vec![0xd4, *d]),
        (Abs(a), A) => abs(0xc5, a),
        (Target(l), A) => label(0xc5, l),
        (AbsX(a), A) => abs(0xd5, a),
        (AbsY(a), A) => abs(0xd6, a),
        (IndX(d), A) => b(vec![0xc7, *d]),
        (IndY(d), A) => b(vec![0xd7, *d]),
        (Dp(d), X) => b(vec![0xd8, *d]),
        (DpY(d), X) => b(vec![0xd9, *d]),
        (Abs(a), X) => abs(0xc9, a),
        (Dp(d), Y) => b(vec![0xcb, *d]),
        (DpX(d), Y) => b(vec![0xdb, *d]),
        (Abs(a), Y) => abs(0xcc, a),
        (A, X) => b(vec![0x7d]),
        (A, Y) => b(vec![0xdd]),
        (X, A) => b(vec![0x5d]),
        (Y, A) => b(vec![0xfd]),
        (X, Sp) => b(vec![0x9d]),
        (Sp, X) => b(vec![0xbd]),
        (Dp(d), Dp(s)) => b(vec![0xfa, *s, *d]),
        (Dp(d), Imm(i)) => b(vec![0x8f, *i, *d]),
        _ => None,
    }
}

/// Assemble one program. Returns its origin and bytes.
pub(crate) fn assemble_at(text: &str) -> Result<(u16, Vec<u8>), String> {
    let mut origin = None::<u16>;
    let mut equates = BTreeMap::new();
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    let mut code = Vec::new();
    let mut absolutes = Vec::new();
    let mut branches = Vec::new();
    let mut first = true;
    for (index, line) in text.lines().enumerate() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = index + 1;
        if let Some(rest) = line.strip_prefix("org ") {
            if !first {
                return Err(format!("org must be the first statement (line {at})"));
            }
            let (v, digits) = hex(rest.trim()).ok_or(format!("bad org on line {at}"))?;
            if digits != 4 {
                return Err(format!("org needs four hex digits on line {at}"));
            }
            origin = Some(v as u16);
            first = false;
            continue;
        }
        first = false;
        if let Some((name, value)) = line.split_once('=') {
            let name = name.trim();
            if origin.is_none() || !valid_name(name) || labels.contains_key(name) {
                return Err(format!("invalid equate on line {at}"));
            }
            let v = hex(value.trim()).ok_or(format!("bad equate value on line {at}"))?;
            if v.1 != 2 && v.1 != 4 || equates.insert(name.to_string(), v).is_some() {
                return Err(format!("invalid or repeated equate on line {at}"));
            }
            continue;
        }
        if let Some(label) = line.strip_suffix(':') {
            if !valid_name(label)
                || equates.contains_key(label)
                || labels.insert(label.to_string(), code.len()).is_some()
            {
                return Err(format!("invalid or repeated SPC label on line {at}"));
            }
            continue;
        }
        let (op, operands) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let ctx = Ctx { equates: &equates };
        let mut args = Vec::new();
        let operands = operands.trim();
        if !operands.is_empty() {
            for part in operands.split(',') {
                args.push(ctx.operand(part).map_err(|e| format!("line {at}: {e}"))?);
            }
        }
        match encode(op, &args) {
            Some(Emit::Bytes(bytes)) => code.extend(bytes),
            Some(Emit::Absolute(bytes, addr)) => {
                code.extend(bytes);
                absolutes.push((code.len(), addr, at));
                code.extend([0, 0]);
            }
            Some(Emit::Branch(bytes, target)) => {
                code.extend(bytes);
                branches.push((code.len(), target, at));
                code.push(0);
            }
            None => return Err(format!("unsupported SPC instruction on line {at}: {line}")),
        }
        if origin.is_none() && code.len() > 256 {
            return Err("station driver overlaps the sample directory at $0300".into());
        }
    }
    if code.is_empty() {
        return Err("empty SPC program".into());
    }
    let base = usize::from(origin.unwrap_or(0));
    if base + code.len() > 0xffc0 {
        return Err("SPC program runs into the IPL ROM".into());
    }
    for (place, addr, at) in absolutes {
        let value = match addr {
            Addr::Lit(v) => v,
            Addr::Label(name) => {
                if origin.is_none() {
                    return Err(format!("absolute label {name} needs an org (line {at})"));
                }
                let offset = labels
                    .get(&name)
                    .ok_or_else(|| format!("undefined SPC label {name} (line {at})"))?;
                (base + offset) as u16
            }
        };
        code[place..place + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (place, target, at) in branches {
        let destination = *labels
            .get(&target)
            .ok_or_else(|| format!("undefined SPC label {target}"))?;
        code[place] = i8::try_from(destination as i32 - place as i32 - 1)
            .map_err(|_| format!("SPC branch to {target} exceeds signed byte (line {at})"))?
            as u8;
    }
    Ok((origin.unwrap_or(0), code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_encodings() {
        let src = "org $0400
tbl = $1000
zp = $10
start:
mov a,#$12
mov a,[zp]+y
mov [$20]+y,a
mov a,tbl+x
mov a,$1000+y
mov $f2,#$5d
mov $11,$10
movw ya,$10
addw ya,$12
cmpw ya,$14
xcn a
mul ya
div ya,x
asl a
lsr $10
ror $11
inc y
dec x
cmp x,#$03
cmp y,$12
and a,#$0f
or a,$10
eor a,#$ff
adc $10,#$01
sbc a,$1001+x
set1 $10.3
clr1 $10.0
bbs $10.7,start
cbne $12,start
dbnz y,start
call sub
jmp start
sub:
ret";
        let (org, code) = assemble_at(src).unwrap();
        assert_eq!(org, 0x0400);
        let expected: Vec<u8> = vec![
            0xe8, 0x12, 0xf7, 0x10, 0xd7, 0x20, 0xf5, 0x00, 0x10, 0xf6, 0x00, 0x10, 0x8f, 0x5d,
            0xf2, 0xfa, 0x10, 0x11, 0xba, 0x10, 0x7a, 0x12, 0x5a, 0x14, 0x9f, 0xcf, 0x9e, 0x1c,
            0x4b, 0x10, 0x6b, 0x11, 0xfc, 0x1d, 0xc8, 0x03, 0x7e, 0x12, 0x28, 0x0f, 0x04, 0x10,
            0x48, 0xff, 0x98, 0x01, 0x10, 0xb5, 0x01, 0x10, 0x62, 0x10, 0x12, 0x10,
        ];
        assert_eq!(&code[..expected.len()], &expected[..]);
        let rest = &code[expected.len()..];
        // bbs $10.7: opcode $e3, then a branch back to offset 0.
        assert_eq!(rest[0], 0xe3);
        assert_eq!(rest[1], 0x10);
        assert_eq!(rest[2] as i8 as i32, -(expected.len() as i32 + 3));
        assert_eq!(rest[3], 0x2e);
        assert_eq!(rest[6], 0xfe);
        assert_eq!(&rest[8..11], &[0x3f, (0x0400 + code.len() - 1) as u8, 0x04]);
        assert_eq!(&rest[11..14], &[0x5f, 0x00, 0x04]);
        assert_eq!(*code.last().unwrap(), 0x6f);
    }

    #[test]
    fn rejects_unknown_forms() {
        for src in [
            "org $0200\nmov $1000,#$01",
            "org $0200\nlda #$00",
            "org $0200\nfoo = $123\nnop",
            "nop\norg $0200",
            "call missing",
            "org $0200\nmov a,#$100",
            "org $0200\nset1 $10.8",
        ] {
            assert!(assemble_at(src).is_err(), "{src}");
        }
    }
}
