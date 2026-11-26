//! `getid3_lib` (wp-includes/ID3/getid3.lib.php): the integer helpers and the
//! `iconv_fallback_*` charset converters.
//!
//! Arguments are PHP values because the pinned functions are untyped: a
//! number where a string is expected is read through `strlen()`/`substr()`
//! (so it counts as its decimal text) but indexing it (`$string[$i]`) yields
//! null, which is what the converters see.
use wprs_php::Value;

/// A thrown PHP exception: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    pub class: &'static str,
    pub message: String,
}

type R<T> = Result<T, Thrown>;

fn type_error(builtin: &str, position: usize, name: &str, expected: &str, got: &str) -> Thrown {
    Thrown {
        class: "TypeError",
        message: format!(
            "{builtin}(): Argument #{position} (${name}) must be of type {expected}, {got} given"
        ),
    }
}

/// A `string` parameter of an internal function, weakly typed.
fn string_arg(builtin: &str, name: &str, value: &Value) -> R<Vec<u8>> {
    match value {
        Value::Array(_) => Err(type_error(builtin, 1, name, "string", "array")),
        other => Ok(other.to_string_bytes()),
    }
}

/// `$string[$i]` for every `$i < strlen( $string )`: bytes of a string, null
/// (`None`) for anything else.
fn indexed(builtin: &str, value: &Value) -> R<Vec<Option<u8>>> {
    let text = string_arg(builtin, "string", value)?;
    Ok(match value {
        Value::String(s) => s.iter().copied().map(Some).collect(),
        _ => vec![None; text.len()],
    })
}

/// A PHP int or float.
#[derive(Clone, Copy, Debug)]
enum Num {
    I(i64),
    F(f64),
}

impl Num {
    fn f(self) -> f64 {
        match self {
            Num::I(i) => i as f64,
            Num::F(f) => f,
        }
    }
    fn add(self, other: Num) -> Num {
        match (self, other) {
            (Num::I(a), Num::I(b)) => a.checked_add(b).map_or(Num::F(a as f64 + b as f64), Num::I),
            _ => Num::F(self.f() + other.f()),
        }
    }
    fn sub(self, other: Num) -> Num {
        match (self, other) {
            (Num::I(a), Num::I(b)) => a.checked_sub(b).map_or(Num::F(a as f64 - b as f64), Num::I),
            _ => Num::F(self.f() - other.f()),
        }
    }
    fn mul(self, other: Num) -> Num {
        match (self, other) {
            (Num::I(a), Num::I(b)) => a.checked_mul(b).map_or(Num::F(a as f64 * b as f64), Num::I),
            _ => Num::F(self.f() * other.f()),
        }
    }
    /// `/` with a non-zero divisor: an int when both are ints and it divides.
    fn div(self, other: Num) -> Num {
        match (self, other) {
            (Num::I(a), Num::I(b)) => {
                if b == -1 && a == i64::MIN {
                    Num::F(-(a as f64))
                } else if a % b == 0 {
                    Num::I(a / b)
                } else {
                    Num::F(a as f64 / b as f64)
                }
            }
            _ => Num::F(self.f() / other.f()),
        }
    }
    fn is_zero(self) -> bool {
        self.f() == 0.0
    }
    /// The integer an operator such as `&` or `>>` converts to.
    fn lval(self) -> i64 {
        match self {
            Num::I(i) => i,
            Num::F(f) => Value::Float(f).to_int(),
        }
    }
}

/// `pow( $base, $exp )` for non-negative int arguments.
fn pow_int(base: i64, exp: usize) -> Num {
    u32::try_from(exp)
        .ok()
        .and_then(|e| base.checked_pow(e))
        .map_or_else(|| Num::F((base as f64).powf(exp as f64)), Num::I)
}

/// The number an arithmetic operator makes of a number-like argument.
fn number_arg(value: &Value) -> Num {
    match value.to_number() {
        Value::Int(i) => Num::I(i),
        Value::Float(f) => Num::F(f),
        other => Num::I(other.to_int()),
    }
}

/// `$a < $k` for an int constant `k`, as PHP compares each scalar type.
fn less_than(value: &Value, k: i64) -> bool {
    match value {
        // null and bool compare as bools: only false is below a non-zero int.
        Value::Null | Value::Bool(false) => k != 0,
        Value::Bool(true) => false,
        _ => match number_arg(value) {
            Num::I(i) => i < k,
            Num::F(f) => f < k as f64,
        },
    }
}

/// The int a bitwise operator reads from a scalar.
fn int_of(value: &Value) -> i64 {
    number_arg(value).lval()
}

/// `chr( $codepoint )`.
fn chr(codepoint: i64) -> u8 {
    codepoint.rem_euclid(256) as u8
}

/// `getid3_lib::intValueSupported( $num )`.
pub fn int_value_supported(num: &Value) -> bool {
    match num {
        Value::Null | Value::Bool(_) | Value::Array(_) => false,
        // A string that is not wholly numeric is compared with the limits
        // written out as strings.
        Value::String(bytes) if num.numeric_value().is_none() => {
            bytes.as_slice() < i64::MAX.to_string().as_bytes()
                && bytes.as_slice() > i64::MIN.to_string().as_bytes()
        }
        other => match number_arg(other) {
            Num::I(i) => i < i64::MAX && i > i64::MIN,
            Num::F(f) => f < i64::MAX as f64 && f > i64::MIN as f64,
        },
    }
}

/// `getid3_lib::trunc( $floatnumber )`.
pub fn trunc(value: &Value) -> Value {
    let f = number_arg(value).f();
    let truncated = if f >= 1.0 {
        Some(f.floor())
    } else if f <= -1.0 {
        Some(f.ceil())
    } else {
        None
    };
    match truncated {
        None => Value::Int(0),
        Some(t) if t < i64::MAX as f64 && t > i64::MIN as f64 => Value::Int(t as i64),
        Some(t) => Value::Float(t),
    }
}

/// `getid3_lib::CastAsInt( $floatnum )`.
pub fn cast_as_int(value: &Value) -> Value {
    let f = match value {
        Value::Int(i) => *i as f64,
        other => other.to_float(),
    };
    let truncated = number_arg(&trunc(&Value::Float(f))).f();
    if truncated == f && f < i64::MAX as f64 && f > i64::MIN as f64 {
        Value::Int(f as i64)
    } else {
        Value::Float(f)
    }
}

fn cast_num(num: Num) -> Value {
    cast_as_int(&match num {
        Num::I(i) => Value::Int(i),
        Num::F(f) => Value::Float(f),
    })
}

/// `getid3_lib::BigEndian2Int( $byteword, $synchsafe, $signed )`.
pub fn big_endian2int(byteword: &Value, synchsafe: &Value, signed: &Value) -> R<Value> {
    let bytes = indexed("strlen", byteword)?;
    let len = bytes.len();
    if len == 0 {
        return Ok(Value::Bool(false));
    }
    let synchsafe = synchsafe.to_bool();
    let mut intvalue = Num::I(0);
    for (i, byte) in bytes.iter().enumerate() {
        let byte = i64::from(byte.unwrap_or(0));
        let place = len - 1 - i;
        let term = if synchsafe {
            Num::I(byte & 0x7F).mul(pow_int(2, place * 7))
        } else {
            Num::I(byte).mul(pow_int(256, place))
        };
        intvalue = intvalue.add(term);
    }
    if signed.to_bool() && !synchsafe {
        if len <= 8 {
            let mask = 0x80_i64.wrapping_shl((8 * (len - 1)) as u32);
            if intvalue.lval() & mask != 0 {
                let below = Num::I(mask).sub(Num::I(1));
                intvalue = Num::I(0).sub(Num::I(intvalue.lval() & below.lval()));
            }
        } else {
            return Err(Thrown {
                class: "Exception",
                message: format!(
                    "ERROR: Cannot have signed integers larger than 64-bits ({len}) in self::BigEndian2Int()"
                ),
            });
        }
    }
    Ok(cast_num(intvalue))
}

/// `getid3_lib::LittleEndian2Int( $byteword, $signed )`.
pub fn little_endian2int(byteword: &Value, signed: &Value) -> R<Value> {
    let reversed: Vec<u8> = string_arg("strrev", "string", byteword)?
        .into_iter()
        .rev()
        .collect();
    big_endian2int(&Value::String(reversed), &Value::Bool(false), signed)
}

/// `str_pad( $string, $length, "\x00", STR_PAD_LEFT )`.
fn pad_left(mut string: Vec<u8>, length: i64) -> Vec<u8> {
    let length = usize::try_from(length).unwrap_or(0);
    if length > string.len() {
        let mut padded = vec![0; length - string.len()];
        padded.append(&mut string);
        padded
    } else {
        string
    }
}

fn pad_right(mut string: Vec<u8>, length: i64) -> Vec<u8> {
    let length = usize::try_from(length).unwrap_or(0);
    if length > string.len() {
        string.resize(length, 0);
    }
    string
}

fn less_than_zero(number: Num) -> bool {
    match number {
        Num::I(i) => i < 0,
        Num::F(f) => f < 0.0,
    }
}

/// `getid3_lib::BigEndian2String( $number, $minbytes, $synchsafe, $signed )`.
pub fn big_endian2string(
    number: &Value,
    minbytes: &Value,
    synchsafe: &Value,
    signed: &Value,
) -> R<Vec<u8>> {
    let mut number = number_arg(number);
    if less_than_zero(number) {
        return Err(Thrown {
            class: "Exception",
            message: "ERROR: self::BigEndian2String() does not support negative numbers".into(),
        });
    }
    let minbytes = minbytes.to_int();
    let (synchsafe, signed) = (synchsafe.to_bool(), signed.to_bool());
    let maskbyte: i64 = if synchsafe || signed { 0x7F } else { 0xFF };
    if signed {
        if minbytes > 8 {
            return Err(Thrown {
                class: "Exception",
                message:
                    "ERROR: Cannot have signed integers larger than 64-bits in self::BigEndian2String()"
                        .into(),
            });
        }
        let shift = 8 * (minbytes - 1);
        if shift < 0 {
            return Err(Thrown {
                class: "ArithmeticError",
                message: "Bit shift by negative number".into(),
            });
        }
        let mask = if shift >= 64 {
            0
        } else {
            0x80_i64.wrapping_shl(shift as u32)
        };
        number = Num::I(number.lval() & mask);
    }
    let mut out: Vec<u8> = Vec::new();
    while !number.is_zero() {
        let quotient = number.div(Num::I(maskbyte + 1));
        let q = quotient.f();
        let part = ((q - q.floor()) * maskbyte as f64).ceil();
        if !part.is_finite() {
            return Err(type_error("chr", 1, "codepoint", "int", "float"));
        }
        out.insert(0, chr(part as i64));
        number = Num::F(q.floor());
    }
    Ok(pad_left(out, minbytes))
}

/// `getid3_lib::LittleEndian2String( $number, $minbytes, $synchsafe )`.
pub fn little_endian2string(number: &Value, minbytes: &Value, synchsafe: &Value) -> R<Vec<u8>> {
    let (mask, shift) = if synchsafe.to_bool() {
        (127, 7)
    } else {
        (255, 8)
    };
    let mut number = match number {
        Value::Null | Value::Bool(_) => Num::I(int_of(number)),
        other => number_arg(other),
    };
    let mut out = Vec::new();
    while match number {
        Num::I(i) => i > 0,
        Num::F(f) => f > 0.0,
    } {
        let n = number.lval();
        out.push(chr(n & mask));
        number = Num::I(n >> shift);
    }
    Ok(pad_right(out, minbytes.to_int()))
}

/// `getid3_lib::iconv_fallback_int_utf8( $charval )`.
pub fn iconv_fallback_int_utf8(charval: &Value) -> Vec<u8> {
    let c = int_of(charval);
    if less_than(charval, 128) {
        vec![chr(c)]
    } else if less_than(charval, 2048) {
        vec![chr((c >> 6) | 0xC0), chr((c & 0x3F) | 0x80)]
    } else if less_than(charval, 65536) {
        vec![
            chr((c >> 12) | 0xE0),
            chr((c >> 6) | 0xC0),
            chr((c & 0x3F) | 0x80),
        ]
    } else {
        vec![
            chr((c >> 18) | 0xF0),
            chr((c >> 12) | 0xC0),
            chr((c >> 6) | 0xC0),
            chr((c & 0x3F) | 0x80),
        ]
    }
}

fn int_utf8(charval: i64) -> Vec<u8> {
    iconv_fallback_int_utf8(&Value::Int(charval))
}

/// `iconv_fallback_iso88591_utf8( $string, $bom )`.
pub fn iconv_fallback_iso88591_utf8(string: &Value, bom: &Value) -> R<Vec<u8>> {
    let mut out = if bom.to_bool() {
        vec![0xEF, 0xBB, 0xBF]
    } else {
        Vec::new()
    };
    for byte in indexed("strlen", string)? {
        out.extend(int_utf8(i64::from(byte.unwrap_or(0))));
    }
    Ok(out)
}

/// `iconv_fallback_iso88591_utf16be( $string, $bom )`.
pub fn iconv_fallback_iso88591_utf16be(string: &Value, bom: &Value) -> R<Vec<u8>> {
    let mut out = if bom.to_bool() {
        vec![0xFE, 0xFF]
    } else {
        Vec::new()
    };
    for byte in indexed("strlen", string)? {
        out.push(0);
        out.extend(byte);
    }
    Ok(out)
}

/// `iconv_fallback_iso88591_utf16le( $string, $bom )`.
pub fn iconv_fallback_iso88591_utf16le(string: &Value, bom: &Value) -> R<Vec<u8>> {
    let mut out = if bom.to_bool() {
        vec![0xFF, 0xFE]
    } else {
        Vec::new()
    };
    for byte in indexed("strlen", string)? {
        out.extend(byte);
        out.push(0);
    }
    Ok(out)
}

/// `iconv_fallback_iso88591_utf16( $string )`.
pub fn iconv_fallback_iso88591_utf16(string: &Value) -> R<Vec<u8>> {
    iconv_fallback_iso88591_utf16le(string, &Value::Bool(true))
}

/// The code points `iconv_fallback_utf8_*` read: the continuation bytes are
/// combined with `&` in the pinned source, so a multi-byte sequence is always
/// 0 and an invalid lead byte is dropped.
fn utf8_charvals(string: &Value) -> R<Vec<i64>> {
    let length = string_arg("strlen", "string", string)?.len();
    let bytes: Vec<u8> = match string {
        Value::String(s) => s.clone(),
        _ => Vec::new(),
    };
    let at = |i: usize| i64::from(bytes.get(i).copied().unwrap_or(0));
    let mut out = Vec::new();
    let mut offset = 0;
    while offset < length {
        let lead = at(offset);
        if lead | 0x07 == 0xF7 {
            out.push(
                ((lead & 0x07) << 18)
                    & ((at(offset + 1) & 0x3F) << 12)
                    & ((at(offset + 2) & 0x3F) << 6)
                    & (at(offset + 3) & 0x3F),
            );
            offset += 4;
        } else if lead | 0x0F == 0xEF {
            out.push(
                ((lead & 0x0F) << 12) & ((at(offset + 1) & 0x3F) << 6) & (at(offset + 2) & 0x3F),
            );
            offset += 3;
        } else if lead | 0x1F == 0xDF {
            out.push(((lead & 0x1F) << 6) & (at(offset + 1) & 0x3F));
            offset += 2;
        } else if lead | 0x7F == 0x7F {
            out.push(lead);
            offset += 1;
        } else {
            offset += 1;
        }
    }
    Ok(out)
}

/// `iconv_fallback_utf8_iso88591( $string )`.
pub fn iconv_fallback_utf8_iso88591(string: &Value) -> R<Vec<u8>> {
    Ok(utf8_charvals(string)?
        .into_iter()
        .map(|c| if c < 256 { c as u8 } else { b'?' })
        .collect())
}

/// `iconv_fallback_utf8_utf16be( $string, $bom )`.
pub fn iconv_fallback_utf8_utf16be(string: &Value, bom: &Value) -> R<Vec<u8>> {
    let mut out = if bom.to_bool() {
        vec![0xFE, 0xFF]
    } else {
        Vec::new()
    };
    for c in utf8_charvals(string)? {
        if c < 65536 {
            out.extend(big_endian2string(
                &Value::Int(c),
                &Value::Int(2),
                &Value::Bool(false),
                &Value::Bool(false),
            )?);
        } else {
            out.extend([0, b'?']);
        }
    }
    Ok(out)
}

/// `iconv_fallback_utf8_utf16le( $string, $bom )`.
pub fn iconv_fallback_utf8_utf16le(string: &Value, bom: &Value) -> R<Vec<u8>> {
    let mut out = if bom.to_bool() {
        vec![0xFF, 0xFE]
    } else {
        Vec::new()
    };
    for c in utf8_charvals(string)? {
        if c < 65536 {
            out.extend(little_endian2string(
                &Value::Int(c),
                &Value::Int(2),
                &Value::Bool(false),
            )?);
        } else {
            out.extend([b'?', 0]);
        }
    }
    Ok(out)
}

/// `iconv_fallback_utf8_utf16( $string )`.
pub fn iconv_fallback_utf8_utf16(string: &Value) -> R<Vec<u8>> {
    iconv_fallback_utf8_utf16le(string, &Value::Bool(true))
}

/// The 16-bit units of a UTF-16 string after an optional leading BOM; a lone
/// trailing byte is a unit of its own.
fn utf16_units(string: &Value, bom: &[u8], big: bool) -> R<Vec<i64>> {
    let mut bytes = string_arg("substr", "string", string)?;
    if bytes.starts_with(bom) {
        bytes.drain(..2);
    }
    bytes
        .chunks(2)
        .map(|pair| {
            let word = Value::String(pair.to_vec());
            let value = if big {
                big_endian2int(&word, &Value::Bool(false), &Value::Bool(false))
            } else {
                little_endian2int(&word, &Value::Bool(false))
            }?;
            Ok(value.to_int())
        })
        .collect()
}

/// `iconv_fallback_utf16be_utf8( $string )`.
pub fn iconv_fallback_utf16be_utf8(string: &Value) -> R<Vec<u8>> {
    Ok(utf16_units(string, &[0xFE, 0xFF], true)?
        .into_iter()
        .flat_map(int_utf8)
        .collect())
}

/// `iconv_fallback_utf16le_utf8( $string )`.
pub fn iconv_fallback_utf16le_utf8(string: &Value) -> R<Vec<u8>> {
    Ok(utf16_units(string, &[0xFF, 0xFE], false)?
        .into_iter()
        .flat_map(int_utf8)
        .collect())
}

fn latin1(units: Vec<i64>) -> Vec<u8> {
    units
        .into_iter()
        .map(|c| if c < 256 { c as u8 } else { b'?' })
        .collect()
}

/// `iconv_fallback_utf16be_iso88591( $string )`.
pub fn iconv_fallback_utf16be_iso88591(string: &Value) -> R<Vec<u8>> {
    Ok(latin1(utf16_units(string, &[0xFE, 0xFF], true)?))
}

/// `iconv_fallback_utf16le_iso88591( $string )`.
pub fn iconv_fallback_utf16le_iso88591(string: &Value) -> R<Vec<u8>> {
    Ok(latin1(utf16_units(string, &[0xFF, 0xFE], false)?))
}

/// `iconv_fallback_utf16_iso88591( $string )`: a string without a BOM comes
/// back as it was passed.
pub fn iconv_fallback_utf16_iso88591(string: &Value) -> R<Value> {
    let bytes = string_arg("substr", "string", string)?;
    Ok(match bytes.get(..2) {
        Some([0xFE, 0xFF]) => Value::String(iconv_fallback_utf16be_iso88591(&Value::String(
            bytes[2..].to_vec(),
        ))?),
        Some([0xFF, 0xFE]) => Value::String(iconv_fallback_utf16le_iso88591(&Value::String(
            bytes[2..].to_vec(),
        ))?),
        _ => string.clone(),
    })
}

/// `iconv_fallback_utf16_utf8( $string )`.
pub fn iconv_fallback_utf16_utf8(string: &Value) -> R<Value> {
    let bytes = string_arg("substr", "string", string)?;
    Ok(match bytes.get(..2) {
        Some([0xFE, 0xFF]) => Value::String(iconv_fallback_utf16be_utf8(&Value::String(
            bytes[2..].to_vec(),
        ))?),
        Some([0xFF, 0xFE]) => Value::String(iconv_fallback_utf16le_utf8(&Value::String(
            bytes[2..].to_vec(),
        ))?),
        _ => string.clone(),
    })
}

/// The type name PHP prints in an "Unsupported operand types" error.
fn operand_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object { .. } => "object",
    }
}

/// Whether a string starts with a number (after leading whitespace).
fn has_numeric_prefix(bytes: &[u8]) -> bool {
    let rest = bytes
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
        .map_or(&[][..], |i| &bytes[i..]);
    let rest = match rest.first() {
        Some(b'+' | b'-') => &rest[1..],
        _ => rest,
    };
    match rest {
        [d, ..] if d.is_ascii_digit() => true,
        [b'.', d, ..] => d.is_ascii_digit(),
        _ => false,
    }
}

/// An operand of an arithmetic operator: numbers, null and bools convert, a
/// string needs a leading number, anything else is an "Unsupported operand
/// types" TypeError.
fn operand(value: &Value, op: &str, left: &Value, right: &Value) -> R<Num> {
    let ok = match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) => true,
        Value::String(bytes) => has_numeric_prefix(bytes),
        _ => false,
    };
    if ok {
        Ok(number_arg(value))
    } else {
        Err(Thrown {
            class: "TypeError",
            message: format!(
                "Unsupported operand types: {} {op} {}",
                operand_type(left),
                operand_type(right)
            ),
        })
    }
}

/// Whether a float converts to an int parameter without a TypeError.
fn fits_int(f: f64) -> bool {
    f.is_finite() && f >= i64::MIN as f64 && f < i64::MAX as f64
}

/// An `int` parameter of an internal function, weakly typed.
fn int_arg(builtin: &str, name: &str, value: &Value) -> R<i64> {
    let fail = || type_error(builtin, 1, name, "int", operand_type_name(value));
    match value {
        Value::Null => Ok(0),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Int(i) => Ok(*i),
        Value::Float(f) => {
            if fits_int(*f) {
                Ok(f.trunc() as i64)
            } else {
                Err(fail())
            }
        }
        Value::String(_) => match value.numeric_value() {
            Some(Value::Int(i)) => Ok(i),
            Some(Value::Float(f)) if fits_int(f) => Ok(f.trunc() as i64),
            _ => Err(fail()),
        },
        _ => Err(fail()),
    }
}

/// The type name PHP prints in an argument TypeError.
fn operand_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(true) => "true",
        Value::Bool(false) => "false",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object { .. } => "object",
    }
}

/// `decbin( $num )`.
fn decbin(builtin_value: &Value) -> R<String> {
    Ok(format!(
        "{:b}",
        int_arg("decbin", "num", builtin_value)? as u64
    ))
}

fn pad_left_with(string: String, length: usize, fill: char) -> String {
    let have = string.chars().count();
    if have >= length {
        string
    } else {
        format!("{}{string}", fill.to_string().repeat(length - have))
    }
}

/// `getid3_lib::Bin2Dec( $binstring, $signed )`.
pub fn bin2dec(binstring: &Value, signed: &Value) -> R<Value> {
    let signed = signed.to_bool();
    if signed && matches!(binstring, Value::Array(_)) {
        return Err(type_error("substr", 1, "string", "string", "array"));
    }
    let mut signmult = 1;
    let mut text = string_arg("strlen", "string", binstring)?;
    if signed {
        let first = match binstring {
            Value::String(s) => s.first().copied(),
            _ => None,
        };
        if first == Some(b'1') {
            signmult = -1;
        }
        text.drain(..text.len().min(1));
    }
    let mut decvalue = Num::I(0);
    for i in 0..text.len() {
        let digit = text[text.len() - i - 1];
        let digit = if digit.is_ascii_digit() {
            i64::from(digit - b'0')
        } else {
            0
        };
        decvalue = decvalue.add(Num::I(digit).mul(pow_int(2, i)));
    }
    Ok(cast_num(decvalue.mul(Num::I(signmult))))
}

/// `getid3_lib::Dec2Bin( $number )`.
pub fn dec2bin(number: &Value) -> Vec<u8> {
    let numeric = match number {
        Value::Int(_) | Value::Float(_) => Some(number.clone()),
        Value::String(_) => number.numeric_value(),
        _ => None,
    };
    let Some(numeric) = numeric else {
        // trigger_error( ..., E_USER_WARNING ) and an empty string.
        return Vec::new();
    };
    let mut value = number_arg(&numeric);
    let mut zero_bytes = 0;
    while value.f() >= 256.0 {
        zero_bytes += 1;
        value = Num::F((value.f() / 256.0).floor());
    }
    let last = match value {
        Num::I(i) => i,
        Num::F(f) => Value::Float(f).to_int(),
    };
    let mut out = format!("{:b}", last as u64);
    out.push_str(&"00000000".repeat(zero_bytes));
    out.into_bytes()
}

/// `getid3_lib::Bin2String( $binstring )`.
pub fn bin2string(binstring: &Value) -> R<Vec<u8>> {
    let reversed: Vec<u8> = string_arg("strrev", "string", binstring)?
        .into_iter()
        .rev()
        .collect();
    let mut out: Vec<u8> = Vec::new();
    for chunk in reversed.chunks(8) {
        let forward: Vec<u8> = chunk.iter().rev().copied().collect();
        let value = bin2dec(&Value::String(forward), &Value::Bool(false))?;
        out.insert(0, chr(value.to_int()));
    }
    Ok(out)
}

/// `getid3_lib::BigEndian2Bin( $byteword )`.
pub fn big_endian2bin(byteword: &Value) -> R<Vec<u8>> {
    let mut out = String::new();
    for byte in indexed("strlen", byteword)? {
        out.push_str(&format!("{:08b}", byte.unwrap_or(0)));
    }
    Ok(out.into_bytes())
}

/// `getid3_lib::LittleEndian2Bin( $byteword )`.
pub fn little_endian2bin(byteword: &Value) -> R<Vec<u8>> {
    let reversed: Vec<u8> = string_arg("strrev", "string", byteword)?
        .into_iter()
        .rev()
        .collect();
    big_endian2bin(&Value::String(reversed))
}

fn value_of(num: Num) -> Value {
    match num {
        Num::I(i) => Value::Int(i),
        Num::F(f) => Value::Float(f),
    }
}

/// `getid3_lib::SafeDiv( $numerator, $denominator, $fallback )`.
pub fn safe_div(numerator: &Value, denominator: &Value, fallback: &Value) -> R<Value> {
    if !denominator.to_bool() {
        return Ok(fallback.clone());
    }
    divide(numerator, denominator)
}

/// `$numerator / $denominator`.
fn divide(numerator: &Value, denominator: &Value) -> R<Value> {
    let n = operand(numerator, "/", numerator, denominator)?;
    let d = operand(denominator, "/", numerator, denominator)?;
    if d.is_zero() {
        return Err(Thrown {
            class: "DivisionByZeroError",
            message: "Division by zero".into(),
        });
    }
    Ok(value_of(n.div(d)))
}

/// `getid3_lib::DecimalizeFraction( $fraction )`.
pub fn decimalize_fraction(fraction: &Value) -> R<Value> {
    let text = match fraction {
        Value::Array(_) => return Err(type_error("explode", 2, "string", "string", "array")),
        other => other.to_string_bytes(),
    };
    let mut parts = text.split(|b| *b == b'/');
    let numerator = Value::Int(Value::String(parts.next().unwrap_or(&[]).to_vec()).to_int());
    let denominator = parts
        .next()
        .map_or(Value::Null, |part| Value::String(part.to_vec()));
    let denominator = if denominator.to_bool() {
        denominator
    } else {
        Value::Int(1)
    };
    divide(&numerator, &denominator)
}

/// `getid3_lib::DecimalBinary2Float( $binarynumerator )`.
pub fn decimal_binary2float(binarynumerator: &Value) -> R<Value> {
    let numerator = bin2dec(binarynumerator, &Value::Bool(false))?;
    let length = string_arg("strlen", "string", binarynumerator)?.len();
    let denominator = bin2dec(
        &Value::String([b"1".to_vec(), vec![b'0'; length]].concat()),
        &Value::Bool(false),
    )?;
    divide(&numerator, &denominator)
}

fn substr(value: &Value, offset: usize, length: usize) -> R<Vec<u8>> {
    let bytes = string_arg("substr", "string", value)?;
    Ok(bytes.iter().skip(offset).take(length).copied().collect())
}

/// `BigEndian2Int( substr( $raw, $offset, $length ) )` as the operand of `+`
/// (false counts as 0).
fn raw_int(raw: &Value, offset: usize, length: usize) -> R<Num> {
    let part = Value::String(substr(raw, offset, length)?);
    let value = big_endian2int(&part, &Value::Bool(false), &Value::Bool(false))?;
    Ok(number_arg(&value))
}

fn fixed_point(whole: Num, fraction: Num, scale: i64) -> Value {
    let fraction = fraction.div(Num::I(scale)).f();
    Value::Float(whole.f() + fraction)
}

/// `getid3_lib::FixedPoint8_8( $rawdata )`.
pub fn fixed_point8_8(rawdata: &Value) -> R<Value> {
    Ok(fixed_point(
        raw_int(rawdata, 0, 1)?,
        raw_int(rawdata, 1, 1)?,
        256,
    ))
}

/// `getid3_lib::FixedPoint16_16( $rawdata )`.
pub fn fixed_point16_16(rawdata: &Value) -> R<Value> {
    Ok(fixed_point(
        raw_int(rawdata, 0, 2)?,
        raw_int(rawdata, 2, 2)?,
        65536,
    ))
}

/// `getid3_lib::FixedPoint2_30( $rawdata )`.
pub fn fixed_point2_30(rawdata: &Value) -> R<Value> {
    let binary = Value::String(big_endian2bin(rawdata)?);
    let whole = bin2dec(&Value::String(substr(&binary, 0, 2)?), &Value::Bool(false))?;
    let fraction = bin2dec(&Value::String(substr(&binary, 2, 30)?), &Value::Bool(false))?;
    Ok(fixed_point(
        number_arg(&whole),
        number_arg(&fraction),
        1 << 30,
    ))
}

/// `getid3_lib::DateMac2Unix( $macdate )`.
pub fn date_mac2unix(macdate: &Value) -> R<Value> {
    let operand_value = operand(macdate, "-", macdate, &Value::Int(2_082_844_800))?;
    Ok(cast_num(operand_value.sub(Num::I(2_082_844_800))))
}

/// `$value < 0` as PHP compares it.
fn is_negative(value: &Value) -> bool {
    match value {
        Value::Int(i) => *i < 0,
        Value::Float(f) => *f < 0.0,
        Value::String(bytes) => match value.numeric_value() {
            Some(Value::Int(i)) => i < 0,
            Some(Value::Float(f)) => f < 0.0,
            _ => bytes.as_slice() < b"0".as_slice(),
        },
        _ => false,
    }
}

/// An `int|float` parameter of an internal function.
fn number_param(builtin: &str, name: &str, value: &Value) -> R<Num> {
    match value {
        Value::Null => Ok(Num::I(0)),
        Value::Bool(b) => Ok(Num::I(i64::from(*b))),
        Value::Int(i) => Ok(Num::I(*i)),
        Value::Float(f) => Ok(Num::F(*f)),
        Value::String(_) => match value.numeric_value() {
            Some(Value::Int(i)) => Ok(Num::I(i)),
            Some(Value::Float(f)) => Ok(Num::F(f)),
            _ => Err(type_error(builtin, 1, name, "int|float", "string")),
        },
        other => Err(type_error(
            builtin,
            1,
            name,
            "int|float",
            operand_type_name(other),
        )),
    }
}

fn php_round(value: f64) -> f64 {
    wprs_php::functions::round(value, 0)
}

/// `getid3_lib::PlaytimeString( $seconds )`.
pub fn playtime_string(seconds: &Value) -> R<Vec<u8>> {
    let sign = if is_negative(seconds) { "-" } else { "" };
    let magnitude = match number_param("abs", "num", seconds)? {
        Num::I(i) => i.checked_abs().map_or(Num::F(-(i as f64)), Num::I),
        Num::F(f) => Num::F(f.abs()),
    };
    let seconds = php_round(magnitude.f());
    let to_int = |f: f64| Value::Float(f).to_int();
    let hours = to_int((seconds / 3600.0).floor());
    let minutes_left = Num::F(seconds).sub(Num::I(3600).mul(Num::I(hours)));
    let minutes = to_int((minutes_left.f() / 60.0).floor());
    let rest = Num::F(seconds)
        .sub(Num::I(3600).mul(Num::I(hours)))
        .sub(Num::I(60).mul(Num::I(minutes)));
    let secs = to_int(php_round(rest.f()));
    let mut out = String::from(sign);
    if hours != 0 {
        out.push_str(&format!("{hours}:"));
        out.push_str(&pad_left_with(minutes.to_string(), 2, '0'));
    } else {
        out.push_str(&minutes.to_string());
    }
    out.push(':');
    out.push_str(&pad_left_with(secs.to_string(), 2, '0'));
    Ok(out.into_bytes())
}

/// The key a scalar becomes in an array offset, `None` when it matches no
/// integer key of a small list.
fn small_key(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Int(i) => Some(*i),
        Value::Float(f) => Some(Value::Float(*f).to_int()),
        Value::String(bytes) => {
            let text = std::str::from_utf8(bytes).ok()?;
            let canonical = match text.strip_prefix('-') {
                Some(rest) => !rest.is_empty() && rest != "0",
                None => true,
            };
            let digits = text.strip_prefix('-').unwrap_or(text);
            let plain = !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (digits == "0" || !digits.starts_with('0'));
            if canonical && plain {
                text.parse::<i64>().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn lookup(code: &Value, names: &[&'static str]) -> R<Vec<u8>> {
    if let Value::Array(_) = code {
        return Err(Thrown {
            class: "TypeError",
            message: "Cannot access offset of type array in isset or empty".into(),
        });
    }
    Ok(small_key(code)
        .and_then(|k| usize::try_from(k).ok())
        .and_then(|k| names.get(k))
        .map_or_else(Vec::new, |name| name.as_bytes().to_vec()))
}

/// `getid3_lib::RGADnameLookup( $namecode )`.
pub fn rgad_name_lookup(namecode: &Value) -> R<Vec<u8>> {
    lookup(
        namecode,
        &["not set", "Track Gain Adjustment", "Album Gain Adjustment"],
    )
}

/// `getid3_lib::RGADoriginatorLookup( $originatorcode )`.
pub fn rgad_originator_lookup(originatorcode: &Value) -> R<Vec<u8>> {
    lookup(
        originatorcode,
        &[
            "unspecified",
            "pre-set by artist/producer/mastering engineer",
            "set by user",
            "determined automatically",
        ],
    )
}

/// `getid3_lib::RGADadjustmentLookup( $rawadjustment, $signbit )`.
pub fn rgad_adjustment_lookup(rawadjustment: &Value, signbit: &Value) -> Value {
    let mut adjustment = rawadjustment.to_float() / 10.0;
    if signbit.loose_eq(&Value::Int(1)) {
        adjustment *= -1.0;
    }
    Value::Float(adjustment)
}

/// `getid3_lib::RGADgainString( $namecode, $originatorcode, $replaygain )`.
pub fn rgad_gain_string(
    namecode: &Value,
    originatorcode: &Value,
    replaygain: &Value,
) -> R<Vec<u8>> {
    let signbit = if is_negative(replaygain) { '1' } else { '0' };
    let scaled = operand(replaygain, "*", replaygain, &Value::Int(10))?.mul(Num::I(10));
    let stored = Value::Float(php_round(scaled.f())).to_int();
    let mut out = pad_left_with(decbin(namecode)?, 3, '0');
    out.push_str(&pad_left_with(decbin(originatorcode)?, 3, '0'));
    out.push(signbit);
    out.push_str(&pad_left_with(decbin(&Value::Int(stored))?, 9, '0'));
    Ok(out.into_bytes())
}

/// `getid3_lib::RGADamplitude2dB( $amplitude )`.
pub fn rgad_amplitude2db(amplitude: &Value) -> R<Value> {
    let number = match amplitude {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Int(i) => *i as f64,
        Value::Float(f) => *f,
        Value::String(_) => match amplitude.numeric_value() {
            Some(n) => n.to_float(),
            None => return Err(type_error("log10", 1, "num", "float", "string")),
        },
        other => {
            return Err(type_error(
                "log10",
                1,
                "num",
                "float",
                operand_type_name(other),
            ));
        }
    };
    Ok(Value::Float(20.0 * number.log10()))
}

/// `getid3_lib::trimNullByte( $string )`.
pub fn trim_null_byte(string: &Value) -> R<Vec<u8>> {
    let bytes = string_arg("trim", "string", string)?;
    let start = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|b| *b != 0).map_or(start, |i| i + 1);
    Ok(bytes[start..end].to_vec())
}

fn replace_all(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

fn image_ext(subject: &[u8]) -> Vec<u8> {
    let mut text = subject.to_vec();
    for (search, replace) in [("image/", ""), ("x-", ""), ("jpeg", "jpg")] {
        text = replace_all(&text, search.as_bytes(), replace.as_bytes());
    }
    text
}

/// `getid3_lib::ImageExtFromMime( $mime_type )`.
pub fn image_ext_from_mime(mime_type: &Value) -> Value {
    match mime_type {
        Value::Array(items) => {
            let mut out = wprs_php::PhpArray::new();
            for (key, item) in items.iter() {
                out.insert(
                    key.clone(),
                    Value::String(image_ext(&item.to_string_bytes())),
                );
            }
            Value::Array(out)
        }
        other => Value::String(image_ext(&other.to_string_bytes())),
    }
}

/// `getid3_lib::BigEndian2Float( $byteword )`.
pub fn big_endian2float(byteword: &Value) -> R<Value> {
    let bitword = big_endian2bin(byteword)?;
    if bitword.is_empty() || bitword == b"0" {
        return Ok(Value::Int(0));
    }
    let negative = bitword[0] == b'1';
    let sign = |f: f64| if negative { -f } else { f };
    let slice = |start: usize, len: usize| Value::String(substr_bytes(&bitword, start, len));
    let bits = string_arg("strlen", "string", byteword)?.len() * 8;
    let (exponent_bits, fraction_bits): (i64, usize) = match bits {
        32 => (8, 23),
        64 => (11, 52),
        80 => {
            let exponent_value = bin2dec(&slice(1, 15), &Value::Bool(false))?;
            let normalized = i64::from(bitword.get(16).is_some_and(|b| *b == b'1'));
            let fraction = decimal_binary2float(&slice(17, 63))?;
            let exponent = pow_signed(2, number_arg(&exponent_value).lval() - 16383);
            let fraction = Num::I(normalized).add(number_arg(&fraction));
            return Ok(Value::Float(sign(exponent.mul(fraction).f())));
        }
        _ => return Ok(Value::Bool(false)),
    };
    let exponent_string = slice(1, exponent_bits as usize);
    let fraction_string = slice(exponent_bits as usize + 1, fraction_bits);
    let exponent = number_arg(&bin2dec(&exponent_string, &Value::Bool(false))?);
    let fraction = number_arg(&bin2dec(&fraction_string, &Value::Bool(false))?);
    let all_ones = pow_signed(2, exponent_bits).sub(Num::I(1));
    let value = if exponent.f() == all_ones.f() && fraction.f() != 0.0 {
        f64::NAN
    } else if exponent.f() == all_ones.f() {
        if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }
    } else if exponent.f() == 0.0 && fraction.f() == 0.0 {
        if negative { -0.0 } else { 0.0 }
    } else if exponent.f() == 0.0 {
        let scale = pow_signed(2, -(pow_signed(2, exponent_bits - 1).sub(Num::I(2)).lval()));
        sign(
            scale
                .mul(number_arg(&decimal_binary2float(&fraction_string)?))
                .f(),
        )
    } else {
        let bias = pow_signed(2, exponent_bits - 1).sub(Num::I(1));
        let scale = pow_signed(2, exponent.sub(bias).lval());
        let mantissa = Num::I(1).add(number_arg(&decimal_binary2float(&fraction_string)?));
        sign(scale.mul(mantissa).f())
    };
    Ok(Value::Float(value))
}

fn substr_bytes(bytes: &[u8], start: usize, len: usize) -> Vec<u8> {
    bytes.iter().skip(start).take(len).copied().collect()
}

/// `pow( $base, $exp )` for any int exponent.
fn pow_signed(base: i64, exp: i64) -> Num {
    if exp >= 0 {
        pow_int(base, exp as usize)
    } else {
        Num::F((base as f64).powf(exp as f64))
    }
}

/// `getid3_lib::LittleEndian2Float( $byteword )`.
pub fn little_endian2float(byteword: &Value) -> R<Value> {
    let reversed: Vec<u8> = string_arg("strrev", "string", byteword)?
        .into_iter()
        .rev()
        .collect();
    big_endian2float(&Value::String(reversed))
}
