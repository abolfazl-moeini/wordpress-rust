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
