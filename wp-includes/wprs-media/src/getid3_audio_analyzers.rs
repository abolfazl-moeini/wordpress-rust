//! `getid3_dts`, `getid3_ac3`, `getid3_flac`, `getid3_ogg`, and `getid3_flv`
//! (`wp-includes/ID3/module.audio.{dts,ac3,flac,ogg}.php` and `module.audio-video.flv.php`).

use crate::getid3_extra as gextra;
use crate::getid3_flv::{AmfReader, AmfStream, AvcReader};
use crate::getid3_handler::{AttachmentMode, GetId3Handler, R, SEEK_CUR, SEEK_SET};
use crate::getid3_lib as glib;
use crate::getid3_modules as gmod;
use wprs_php::{Key, PhpArray, Value};

pub const GETID3_VERSION: &str = "1.9.25-202603080933";

fn k(s: &str) -> Key {
    Key::String(s.as_bytes().to_vec())
}

fn sv(b: &[u8]) -> Value {
    Value::String(b.to_vec())
}

fn ss(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn php_slice(data: &[u8], start: usize, len: usize) -> &[u8] {
    if start >= data.len() || len == 0 {
        return b"";
    }
    let end = start.saturating_add(len).min(data.len());
    &data[start..end]
}

fn php_slice_from(data: &[u8], start: usize) -> &[u8] {
    if start >= data.len() {
        return b"";
    }
    &data[start..]
}

fn get_path<'a>(root: &'a PhpArray, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = root;
    for (idx, &seg) in keys.iter().enumerate() {
        let v = cur.get(&k(seg))?;
        if idx + 1 == keys.len() {
            return Some(v);
        }
        match v {
            Value::Array(a) => cur = a,
            _ => return None,
        }
    }
    None
}

fn ensure_subarray(arr: &mut PhpArray, key: Key) -> &mut PhpArray {
    if !matches!(arr.get(&key), Some(Value::Array(_))) {
        arr.insert(key.clone(), Value::Array(PhpArray::new()));
    }
    match arr.get_mut(&key) {
        Some(Value::Array(a)) => a,
        _ => unreachable!(),
    }
}

fn set_path(root: &mut PhpArray, keys: &[Key], value: Value) {
    if keys.is_empty() {
        return;
    }
    let mut cur = root;
    for key in &keys[..keys.len() - 1] {
        cur = ensure_subarray(cur, key.clone());
    }
    cur.insert(keys[keys.len() - 1].clone(), value);
}

fn push_array(arr: &mut PhpArray, value: Value) {
    let next = arr
        .iter()
        .filter_map(|(k, _)| match k {
            Key::Int(i) => Some(*i),
            Key::String(_) => None,
        })
        .max()
        .map_or(0, |m| m + 1);
    arr.insert(Key::Int(next), value);
}

fn push_path(root: &mut PhpArray, keys: &[Key], value: Value) {
    let mut cur = root;
    for key in keys {
        cur = ensure_subarray(cur, key.clone());
    }
    push_array(cur, value);
}

fn info_i64(info: &PhpArray, field: &str) -> i64 {
    info.get(&k(field)).map(Value::to_int).unwrap_or(0)
}

fn php_trim_ws(b: &[u8]) -> Vec<u8> {
    let is_ws = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x00 | 0x0B);
    let mut start = 0;
    while start < b.len() && is_ws(b[start]) {
        start += 1;
    }
    let mut end = b.len();
    while end > start && is_ws(b[end - 1]) {
        end -= 1;
    }
    b[start..end].to_vec()
}

fn be_int(bytes: &[u8]) -> i64 {
    glib::big_endian2int(&sv(bytes), &Value::Bool(false), &Value::Bool(false))
        .map(|v| v.to_int())
        .unwrap_or(0)
}

fn le_int(bytes: &[u8]) -> i64 {
    glib::little_endian2int(&sv(bytes), &Value::Bool(false))
        .map(|v| v.to_int())
        .unwrap_or(0)
}

fn be_int_val(bytes: &[u8]) -> Value {
    glib::big_endian2int(&sv(bytes), &Value::Bool(false), &Value::Bool(false))
        .unwrap_or(Value::Int(0))
}

fn le_int_val(bytes: &[u8]) -> Value {
    glib::little_endian2int(&sv(bytes), &Value::Bool(false)).unwrap_or(Value::Int(0))
}

fn php_number_format_int(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        out.push('-');
    }
    out.chars().rev().collect()
}

fn php_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::String(s) => !s.is_empty() && s.as_slice() != b"0",
        Value::Array(a) => !a.is_empty(),
        Value::Object { .. } => true,
    }
}

fn php_div(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) if *y != 0 => {
            if !(*x == i64::MIN && *y == -1) && *x % *y == 0 {
                Value::Int(*x / *y)
            } else {
                Value::Float(*x as f64 / *y as f64)
            }
        }
        _ => Value::Float(a.to_float() / b.to_float()),
    }
}

fn php_mul(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => match x.checked_mul(*y) {
            Some(p) => Value::Int(p),
            None => Value::Float(*x as f64 * *y as f64),
        },
        _ => Value::Float(a.to_float() * b.to_float()),
    }
}

fn php_round_half_away(x: f64) -> f64 {
    x.round()
}

fn php_float_to_str(f: f64) -> String {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}

fn php_value_to_str(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => php_float_to_str(*f),
        Value::String(b) => String::from_utf8_lossy(b).into_owned(),
        Value::Bool(true) => "1".into(),
        Value::Bool(false) | Value::Null => String::new(),
        Value::Array(_) => "Array".into(),
        Value::Object { .. } => "Object".into(),
    }
}

fn php_bindec(bits: &[u8]) -> Value {
    let mut acc: u128 = 0;
    let mut overflow = false;
    let mut f_acc: f64 = 0.0;
    for &b in bits {
        let d = match b {
            b'0' => 0u128,
            b'1' => 1u128,
            _ => continue,
        };
        if !overflow {
            let next = acc.wrapping_mul(2).wrapping_add(d);
            if next <= i64::MAX as u128 {
                acc = next;
            } else {
                overflow = true;
                f_acc = (acc as f64) * 2.0 + (d as f64);
            }
        } else {
            f_acc = f_acc * 2.0 + (d as f64);
        }
    }
    if overflow {
        Value::Float(f_acc)
    } else {
        Value::Int(acc as i64)
    }
}

fn php_base64_decode(input: &[u8]) -> Vec<u8> {
    let mut vals: Vec<u8> = Vec::with_capacity(input.len());
    for &b in input {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    let mut i = 0;
    while i + 1 < vals.len() {
        let a = vals[i];
        let b = vals[i + 1];
        out.push((a << 2) | (b >> 4));
        if i + 2 < vals.len() {
            let c = vals[i + 2];
            out.push((b << 4) | (c >> 2));
            if i + 3 < vals.len() {
                let d = vals[i + 3];
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    out
}

fn find_subslice(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(start.min(haystack.len()));
    }
    if start >= haystack.len() || haystack.len() - start < needle.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

fn unset_path(root: &mut PhpArray, keys: &[Key]) {
    if keys.is_empty() {
        return;
    }
    let mut cur = root;
    for key in &keys[..keys.len() - 1] {
        match cur.get_mut(key) {
            Some(Value::Array(a)) => cur = a,
            _ => return,
        }
    }
    cur.remove(&keys[keys.len() - 1]);
}

// ============================================================================
// getid3_dts (wp-includes/ID3/module.audio.dts.php)
// ============================================================================

/// `getid3_dts` (`wp-includes/ID3/module.audio.dts.php`).
#[derive(Debug, Default)]
pub struct GetId3Dts {
    read_bin_data_offset: usize,
}

impl GetId3Dts {
    pub const SYNCWORD: &'static [u8; 4] = b"\x7F\xFE\x80\x01";

    pub const SYNCWORDS: [&'static [u8; 4]; 4] = [
        b"\x7F\xFE\x80\x01", // 0: raw big-endian
        b"\xFE\x7F\x01\x80", // 1: raw little-endian
        b"\x1F\xFF\xE8\x00", // 2: 14-bit big-endian
        b"\xFF\x1F\x00\xE8", // 3: 14-bit little-endian
    ];

    pub fn new() -> Self {
        Self {
            read_bin_data_offset: 0,
        }
    }

    /// `getid3_dts::Analyze()`
    pub fn analyze(&mut self, h: &mut GetId3Handler) -> R<bool> {
        h.host.info.insert(k("fileformat"), ss("dts"));

        let avdataoffset = info_i64(&h.host.info, "avdataoffset");
        h.fseek(avdataoffset, SEEK_SET)?;
        let dts_header = h.fread(20)?;

        let sync = php_slice(&dts_header, 0, 4);
        let encoding: usize;
        if let Some(enc) = Self::SYNCWORDS.iter().position(|s| s.as_slice() == sync) {
            set_path(
                &mut h.host.info,
                &[k("dts"), k("raw"), k("magic")],
                sv(sync),
            );
            self.read_bin_data_offset = 32;
            encoding = enc;
        } else if h.is_dependency_for(b"matroska") {
            encoding = 0;
            self.read_bin_data_offset = 0;
        } else {
            h.host.info.remove(&k("fileformat"));
            let mut hex_parts = Vec::with_capacity(4);
            for sw in Self::SYNCWORDS {
                let b = glib::print_hex_bytes(
                    &sv(sw),
                    &Value::Bool(true),
                    &Value::Bool(true),
                    &Value::Bool(true),
                )?;
                hex_parts.push(String::from_utf8_lossy(&b).into_owned());
            }
            let found_b = glib::print_hex_bytes(
                &sv(sync),
                &Value::Bool(true),
                &Value::Bool(true),
                &Value::Bool(true),
            )?;
            let found_s = String::from_utf8_lossy(&found_b);
            let msg = format!(
                "Expecting \"{}\" at offset {avdataoffset}, found \"{found_s}\"",
                hex_parts.join("| ")
            );
            return Ok(h.error(msg.as_bytes()));
        }

        // Decode header
        let mut fh_bs: Vec<u8> = Vec::new();
        let mut word_offset = 0usize;
        while word_offset <= dts_header.len() {
            let chunk = php_slice(&dts_header, word_offset, 2);
            match encoding {
                0 => {
                    let b = glib::big_endian2bin(&sv(chunk))?;
                    fh_bs.extend_from_slice(&b);
                }
                1 => {
                    let mut rev = chunk.to_vec();
                    rev.reverse();
                    let b = glib::big_endian2bin(&sv(&rev))?;
                    fh_bs.extend_from_slice(&b);
                }
                2 => {
                    let b = glib::big_endian2bin(&sv(chunk))?;
                    fh_bs.extend_from_slice(php_slice(&b, 2, 14));
                }
                3 => {
                    let mut rev = chunk.to_vec();
                    rev.reverse();
                    let b = glib::big_endian2bin(&sv(&rev))?;
                    fh_bs.extend_from_slice(php_slice(&b, 2, 14));
                }
                _ => {}
            }
            word_offset += 2;
        }

        let frame_type = self.read_bin_data(&fh_bs, 1);
        let deficit_samples = self.read_bin_data(&fh_bs, 5);
        let crc_present = self.read_bin_data(&fh_bs, 1) != 0;
        let pcm_sample_blocks = self.read_bin_data(&fh_bs, 7);
        let frame_byte_size = self.read_bin_data(&fh_bs, 14);
        let channel_arrangement = self.read_bin_data(&fh_bs, 6);
        let sample_frequency = self.read_bin_data(&fh_bs, 4);
        let bitrate_raw = self.read_bin_data(&fh_bs, 5);
        let embedded_downmix = self.read_bin_data(&fh_bs, 1) != 0;
        let dynamicrange = self.read_bin_data(&fh_bs, 1) != 0;
        let timestamp = self.read_bin_data(&fh_bs, 1) != 0;
        let auxdata = self.read_bin_data(&fh_bs, 1) != 0;
        let hdcd = self.read_bin_data(&fh_bs, 1) != 0;
        let extension_audio = self.read_bin_data(&fh_bs, 3);
        let extended_coding = self.read_bin_data(&fh_bs, 1) != 0;
        let audio_sync_insertion = self.read_bin_data(&fh_bs, 1) != 0;
        let lfe_effects = self.read_bin_data(&fh_bs, 2);
        let predictor_history = self.read_bin_data(&fh_bs, 1) != 0;
        let crc16 = if crc_present {
            Some(self.read_bin_data(&fh_bs, 16))
        } else {
            None
        };
        let mri_perfect_reconst = self.read_bin_data(&fh_bs, 1) != 0;
        let encoder_soft_version = self.read_bin_data(&fh_bs, 4);
        let copy_history = self.read_bin_data(&fh_bs, 2);
        let bits_per_sample_raw = self.read_bin_data(&fh_bs, 2);
        let surround_es = self.read_bin_data(&fh_bs, 1) != 0;
        let front_sum_diff = self.read_bin_data(&fh_bs, 1) != 0;
        let surround_sum_diff = self.read_bin_data(&fh_bs, 1) != 0;
        let dialog_normalization_raw = self.read_bin_data(&fh_bs, 4);

        let info = &mut h.host.info;
        set_path(
            info,
            &[k("dts"), k("raw"), k("frame_type")],
            Value::Int(frame_type),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("deficit_samples")],
            Value::Int(deficit_samples),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("crc_present")],
            Value::Bool(crc_present),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("pcm_sample_blocks")],
            Value::Int(pcm_sample_blocks),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("frame_byte_size")],
            Value::Int(frame_byte_size),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("channel_arrangement")],
            Value::Int(channel_arrangement),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("sample_frequency")],
            Value::Int(sample_frequency),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("bitrate")],
            Value::Int(bitrate_raw),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("embedded_downmix")],
            Value::Bool(embedded_downmix),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("dynamicrange")],
            Value::Bool(dynamicrange),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("timestamp")],
            Value::Bool(timestamp),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("auxdata")],
            Value::Bool(auxdata),
        );
        set_path(info, &[k("dts"), k("flags"), k("hdcd")], Value::Bool(hdcd));
        set_path(
            info,
            &[k("dts"), k("raw"), k("extension_audio")],
            Value::Int(extension_audio),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("extended_coding")],
            Value::Bool(extended_coding),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("audio_sync_insertion")],
            Value::Bool(audio_sync_insertion),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("lfe_effects")],
            Value::Int(lfe_effects),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("predictor_history")],
            Value::Bool(predictor_history),
        );
        if let Some(c) = crc16 {
            set_path(info, &[k("dts"), k("raw"), k("crc16")], Value::Int(c));
        }
        set_path(
            info,
            &[k("dts"), k("flags"), k("mri_perfect_reconst")],
            Value::Bool(mri_perfect_reconst),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("encoder_soft_version")],
            Value::Int(encoder_soft_version),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("copy_history")],
            Value::Int(copy_history),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("bits_per_sample")],
            Value::Int(bits_per_sample_raw),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("surround_es")],
            Value::Bool(surround_es),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("front_sum_diff")],
            Value::Bool(front_sum_diff),
        );
        set_path(
            info,
            &[k("dts"), k("flags"), k("surround_sum_diff")],
            Value::Bool(surround_sum_diff),
        );
        set_path(
            info,
            &[k("dts"), k("raw"), k("dialog_normalization")],
            Value::Int(dialog_normalization_raw),
        );

        let bitrate = gmod::dts_bitrate_lookup(&Value::Int(bitrate_raw))?;
        let bits_per_sample = gmod::dts_bit_per_sample_lookup(&Value::Int(bits_per_sample_raw))?;
        let sample_rate = gmod::dts_sample_rate_lookup(&Value::Int(sample_frequency))?;
        let dialog_norm = gmod::dts_dialog_normalization(
            &Value::Int(dialog_normalization_raw),
            &Value::Int(encoder_soft_version),
        )?;
        let lossless = bitrate_raw == 31;
        let bitrate_mode = if bitrate_raw == 30 { "vbr" } else { "cbr" };
        let channels = gmod::dts_num_channels_lookup(&Value::Int(channel_arrangement));
        let chan_arr = gmod::dts_channel_arrangement_lookup(&Value::Int(channel_arrangement))?;

        set_path(info, &[k("dts"), k("bitrate")], bitrate.clone());
        set_path(
            info,
            &[k("dts"), k("bits_per_sample")],
            bits_per_sample.clone(),
        );
        set_path(info, &[k("dts"), k("sample_rate")], sample_rate.clone());
        set_path(info, &[k("dts"), k("dialog_normalization")], dialog_norm);
        set_path(
            info,
            &[k("dts"), k("flags"), k("lossless")],
            Value::Bool(lossless),
        );
        set_path(info, &[k("dts"), k("bitrate_mode")], ss(bitrate_mode));
        set_path(info, &[k("dts"), k("channels")], channels.clone());
        set_path(info, &[k("dts"), k("channel_arrangement")], chan_arr);

        set_path(info, &[k("audio"), k("dataformat")], ss("dts"));
        set_path(info, &[k("audio"), k("lossless")], Value::Bool(lossless));
        set_path(info, &[k("audio"), k("bitrate_mode")], ss(bitrate_mode));
        set_path(info, &[k("audio"), k("bits_per_sample")], bits_per_sample);
        set_path(info, &[k("audio"), k("sample_rate")], sample_rate);
        set_path(info, &[k("audio"), k("channels")], channels);
        set_path(info, &[k("audio"), k("bitrate")], bitrate.clone());

        if let Some(avend_val) = info.get(&k("avdataend")).cloned()
            && !matches!(avend_val, Value::Null)
            && php_truthy(&bitrate)
            && bitrate.numeric_value().is_some()
        {
            let avend = avend_val.to_int();
            let avoff = info_i64(info, "avdataoffset");
            let bytes_per_sec = php_div(&bitrate, &Value::Int(8));
            let mut playtime = php_div(&Value::Int(avend - avoff), &bytes_per_sec);
            if encoding == 2 || encoding == 3 {
                playtime = Value::Float(playtime.to_float() * (14.0 / 16.0));
            }
            info.insert(k("playtime_seconds"), playtime);
        }
        Ok(true)
    }

    /// `getid3_dts::readBinData( $bin, $length )`
    pub fn read_bin_data(&mut self, bin: &[u8], length: usize) -> i64 {
        let data = php_slice(bin, self.read_bin_data_offset, length);
        self.read_bin_data_offset += length;
        php_bindec(data).to_int()
    }
}

// ============================================================================
// getid3_ac3 (wp-includes/ID3/module.audio.ac3.php)
// ============================================================================

/// `getid3_ac3` (`wp-includes/ID3/module.audio.ac3.php`).
#[derive(Debug, Default)]
pub struct GetId3Ac3 {
    ac3_syncinfo: i64,
    ac3_bsi: Vec<u8>,
    bsi_offset: usize,
}

impl GetId3Ac3 {
    pub const SYNCWORD: i64 = 0x0B77;

    pub fn new() -> Self {
        Self::default()
    }

    /// `getid3_ac3::readHeaderBSI( $length )`
    pub fn read_header_bsi(&mut self, length: usize) -> Value {
        let data = php_slice(&self.ac3_bsi, self.bsi_offset, length);
        self.bsi_offset += length;
        php_bindec(data)
    }

    fn read_bsi_i64(&mut self, length: usize) -> i64 {
        self.read_header_bsi(length).to_int()
    }

    /// `getid3_ac3::Analyze()`
    pub fn analyze(&mut self, h: &mut GetId3Handler) -> R<bool> {
        set_path(
            &mut h.host.info,
            &[k("ac3"), k("raw"), k("bsi")],
            Value::Array(PhpArray::new()),
        );
        h.host.info.insert(k("fileformat"), ss("ac3"));

        let avdataoffset = info_i64(&h.host.info, "avdataoffset");
        h.fseek(avdataoffset, SEEK_SET)?;
        let temp_header = h.fread(100)?;
        self.ac3_syncinfo = be_int(php_slice(&temp_header, 0, 2));
        self.ac3_bsi = glib::big_endian2bin(&sv(php_slice_from(&temp_header, 2)))?;
        self.bsi_offset = 0;
        let bsid_pre = (le_int(php_slice(&temp_header, 5, 1)) & 0xF8) >> 3;
        set_path(
            &mut h.host.info,
            &[k("ac3"), k("raw"), k("bsi"), k("bsid")],
            Value::Int(bsid_pre),
        );

        if self.ac3_syncinfo != Self::SYNCWORD && !h.is_dependency_for(b"matroska") {
            h.host.info.remove(&k("fileformat"));
            h.host.info.remove(&k("ac3"));
            let msg = format!(
                "Expecting \"{:x}\" at offset {avdataoffset}, found \"{:x}\"",
                Self::SYNCWORD as u64,
                self.ac3_syncinfo as u64
            );
            return Ok(h.error(msg.as_bytes()));
        }

        set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("ac3"));
        set_path(
            &mut h.host.info,
            &[k("audio"), k("bitrate_mode")],
            ss("cbr"),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("lossless")],
            Value::Bool(false),
        );

        if bsid_pre <= 8 {
            let crc1_raw = self.read_header_bsi(16);
            let crc1 = glib::bin2dec(&crc1_raw, &Value::Bool(false))?;
            let fscod = self.read_bsi_i64(2);
            let frmsizecod = self.read_bsi_i64(6);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("crc1")],
                crc1,
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("fscod")],
                Value::Int(fscod),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("frmsizecod")],
                Value::Int(frmsizecod),
            );
            if frmsizecod > 37 {
                let w = format!(
                    "Unexpected ac3.bsi.frmsizecod value: {frmsizecod}, bitrate not set correctly"
                );
                h.warning(w.as_bytes());
            }

            let bsid = self.read_bsi_i64(5);
            let bsmod = self.read_bsi_i64(3);
            let acmod = self.read_bsi_i64(3);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("bsid")],
                Value::Int(bsid),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("bsmod")],
                Value::Int(bsmod),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("acmod")],
                Value::Int(acmod),
            );

            if (acmod & 0x01) != 0 {
                let cmixlev = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("cmixlev")],
                    Value::Int(cmixlev),
                );
                let v = gmod::ac3_center_mix_level_lookup(&Value::Int(cmixlev))?;
                set_path(&mut h.host.info, &[k("ac3"), k("center_mix_level")], v);
            }
            if (acmod & 0x04) != 0 {
                let surmixlev = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("surmixlev")],
                    Value::Int(surmixlev),
                );
                let v = gmod::ac3_surround_mix_level_lookup(&Value::Int(surmixlev))?;
                set_path(&mut h.host.info, &[k("ac3"), k("surround_mix_level")], v);
            }
            if acmod == 0x02 {
                let dsurmod = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("dsurmod")],
                    Value::Int(dsurmod),
                );
                let v = gmod::ac3_dolby_surround_mode_lookup(&Value::Int(dsurmod))?;
                set_path(&mut h.host.info, &[k("ac3"), k("dolby_surround_mode")], v);
            }

            let lfeon = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("lfeon")],
                Value::Bool(lfeon),
            );

            let dialnorm = self.read_bsi_i64(5);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("dialnorm")],
                Value::Int(dialnorm),
            );

            let compr_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("compr")],
                Value::Bool(compr_f),
            );
            if compr_f {
                let compr = self.read_bsi_i64(8);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("compr")],
                    Value::Int(compr),
                );
                let hc = gmod::ac3_heavy_compression(&Value::Int(compr))?;
                set_path(&mut h.host.info, &[k("ac3"), k("heavy_compression")], hc);
            }

            let langcod_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("langcod")],
                Value::Bool(langcod_f),
            );
            if langcod_f {
                let langcod = self.read_bsi_i64(8);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("langcod")],
                    Value::Int(langcod),
                );
            }

            let audprod_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("audprodinfo")],
                Value::Bool(audprod_f),
            );
            if audprod_f {
                let mixlevel = self.read_bsi_i64(5);
                let roomtyp = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("mixlevel")],
                    Value::Int(mixlevel),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("roomtyp")],
                    Value::Int(roomtyp),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("mixing_level")],
                    ss(&format!("{}dB", 80 + mixlevel)),
                );
                let rt = gmod::ac3_room_type_lookup(&Value::Int(roomtyp))?;
                set_path(&mut h.host.info, &[k("ac3"), k("room_type")], rt);
            }

            let dialnorm2 = self.read_bsi_i64(5);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("dialnorm2")],
                Value::Int(dialnorm2),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("dialogue_normalization2")],
                ss(&format!("-{dialnorm2}dB")),
            );

            let compr2_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("compr2")],
                Value::Bool(compr2_f),
            );
            if compr2_f {
                let compr2 = self.read_bsi_i64(8);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("compr2")],
                    Value::Int(compr2),
                );
                let hc2 = gmod::ac3_heavy_compression(&Value::Int(compr2))?;
                set_path(&mut h.host.info, &[k("ac3"), k("heavy_compression2")], hc2);
            }

            let langcod2_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("langcod2")],
                Value::Bool(langcod2_f),
            );
            if langcod2_f {
                let langcod2 = self.read_bsi_i64(8);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("langcod2")],
                    Value::Int(langcod2),
                );
            }

            let audprod2_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("audprodinfo2")],
                Value::Bool(audprod2_f),
            );
            if audprod2_f {
                let mixlevel2 = self.read_bsi_i64(5);
                let roomtyp2 = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("mixlevel2")],
                    Value::Int(mixlevel2),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("roomtyp2")],
                    Value::Int(roomtyp2),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("mixing_level2")],
                    ss(&format!("{}dB", 80 + mixlevel2)),
                );
                let rt2 = gmod::ac3_room_type_lookup(&Value::Int(roomtyp2))?;
                set_path(&mut h.host.info, &[k("ac3"), k("room_type2")], rt2);
            }

            let copyright = self.read_bsi_i64(1) != 0;
            let original = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("copyright")],
                Value::Bool(copyright),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("original")],
                Value::Bool(original),
            );

            let timecod1_flag = self.read_bsi_i64(2);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("timecod1")],
                Value::Int(timecod1_flag),
            );
            if (timecod1_flag & 0x01) != 0 {
                let tc1 = self.read_bsi_i64(14);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("timecod1")],
                    Value::Int(tc1),
                );
                let val =
                    ((tc1 & 0x3E00) >> 9) * 3600 + ((tc1 & 0x01F8) >> 3) * 60 + (tc1 & 0x0003) * 8;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("timecode1")],
                    Value::Int(val),
                );
            }
            if (timecod1_flag & 0x02) != 0 {
                let tc2 = self.read_bsi_i64(14);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("timecod2")],
                    Value::Int(tc2),
                );
                let mut val = ((tc2 & 0x3800) >> 11) as f64;
                val += (((tc2 & 0x07C0) >> 6) as f64) * (1.0 / 30.0);
                val += ((tc2 & 0x003F) as f64) * ((1.0 / 30.0) / 60.0);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("timecode2")],
                    Value::Float(val),
                );
            }

            let addbsi_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("addbsi")],
                Value::Bool(addbsi_f),
            );
            if addbsi_f {
                let addbsi_len = self.read_bsi_i64(6) + 1;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("addbsi_length")],
                    Value::Int(addbsi_len),
                );
                let extra = h.fread(addbsi_len)?;
                let extra_bin = glib::big_endian2bin(&sv(&extra))?;
                self.ac3_bsi.extend_from_slice(&extra_bin);
                let bits_len = (addbsi_len * 8) as usize;
                let data = php_slice(&self.ac3_bsi, self.bsi_offset, bits_len).to_vec();
                self.bsi_offset += bits_len;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("addbsi_data")],
                    Value::String(data),
                );
            }
        } else if bsid_pre <= 16 {
            let err = format!(
                "E-AC3 parsing is incomplete and experimental in this version of getID3 ({GETID3_VERSION}). Notably the bitrate calculations are wrong -- value might (or not) be correct, but it is not calculated correctly. Email info@getid3.org if you know how to calculate EAC3 bitrate correctly."
            );
            h.error(err.as_bytes());
            set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("eac3"));

            let strmtyp = self.read_bsi_i64(2);
            let substreamid = self.read_bsi_i64(3);
            let frmsiz = self.read_bsi_i64(11);
            let fscod = self.read_bsi_i64(2);
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("strmtyp")],
                Value::Int(strmtyp),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("substreamid")],
                Value::Int(substreamid),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("frmsiz")],
                Value::Int(frmsiz),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("fscod")],
                Value::Int(fscod),
            );

            let numblkscod = if fscod == 3 {
                let fscod2 = self.read_bsi_i64(2);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("fscod2")],
                    Value::Int(fscod2),
                );
                3
            } else {
                self.read_bsi_i64(2)
            };
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("numblkscod")],
                Value::Int(numblkscod),
            );
            let bpsf = gmod::ac3_blocks_per_sync_frame(&Value::Int(numblkscod))?;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("bsi"), k("blocks_per_sync_frame")],
                bpsf,
            );

            let acmod = self.read_bsi_i64(3);
            let lfeon = self.read_bsi_i64(1) != 0;
            let bsid = self.read_bsi_i64(5);
            let dialnorm = self.read_bsi_i64(5);
            let compr_f = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("acmod")],
                Value::Int(acmod),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("lfeon")],
                Value::Bool(lfeon),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("bsid")],
                Value::Int(bsid),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("dialnorm")],
                Value::Int(dialnorm),
            );
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("compr")],
                Value::Bool(compr_f),
            );
            if compr_f {
                let v = self.read_bsi_i64(8);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("compr")],
                    Value::Int(v),
                );
            }
            if acmod == 0 {
                let dn2 = self.read_bsi_i64(5);
                let c2f = self.read_bsi_i64(1) != 0;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("dialnorm2")],
                    Value::Int(dn2),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("compr2")],
                    Value::Bool(c2f),
                );
                if c2f {
                    let v = self.read_bsi_i64(8);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("compr2")],
                        Value::Int(v),
                    );
                }
            }
            if strmtyp == 1 {
                let cmf = self.read_bsi_i64(1) != 0;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("chanmap")],
                    Value::Bool(cmf),
                );
                if cmf {
                    let v = self.read_bsi_i64(8);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("chanmap")],
                        Value::Int(v),
                    );
                }
            }
            let mixmdat = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("mixmdat")],
                Value::Bool(mixmdat),
            );
            if mixmdat {
                if acmod > 2 {
                    let v = self.read_bsi_i64(2);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("dmixmod")],
                        Value::Int(v),
                    );
                }
                if (acmod & 0x01) != 0 && acmod > 2 {
                    let a = self.read_bsi_i64(3);
                    let b = self.read_bsi_i64(3);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("ltrtcmixlev")],
                        Value::Int(a),
                    );
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("lorocmixlev")],
                        Value::Int(b),
                    );
                }
                if (acmod & 0x04) != 0 {
                    let a = self.read_bsi_i64(3);
                    let b = self.read_bsi_i64(3);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("ltrtsurmixlev")],
                        Value::Int(a),
                    );
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("lorosurmixlev")],
                        Value::Int(b),
                    );
                }
                if lfeon {
                    let lf = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("lfemixlevcod")],
                        Value::Bool(lf),
                    );
                    if lf {
                        let v = self.read_bsi_i64(5);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("lfemixlevcod")],
                            Value::Int(v),
                        );
                    }
                }
                if strmtyp == 0 {
                    let pgm_f = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("pgmscl")],
                        Value::Bool(pgm_f),
                    );
                    if pgm_f {
                        let v = self.read_bsi_i64(6);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("pgmscl")],
                            Value::Int(v),
                        );
                    }
                    if acmod == 0 {
                        let pgm2_f = self.read_bsi_i64(1) != 0;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("pgmscl2")],
                            Value::Bool(pgm2_f),
                        );
                        if pgm2_f {
                            let v = self.read_bsi_i64(6);
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("pgmscl2")],
                                Value::Int(v),
                            );
                        }
                    }
                    let ext_f = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("extpgmscl")],
                        Value::Bool(ext_f),
                    );
                    if ext_f {
                        let v = self.read_bsi_i64(6);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("extpgmscl")],
                            Value::Int(v),
                        );
                    }
                    let mixdef = self.read_bsi_i64(2);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("mixdef")],
                        Value::Int(mixdef),
                    );
                    if mixdef == 1 {
                        let a = self.read_bsi_i64(1) != 0;
                        let b = self.read_bsi_i64(1) != 0;
                        let c = self.read_bsi_i64(3);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("premixcmpsel")],
                            Value::Bool(a),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("drcsrc")],
                            Value::Bool(b),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("premixcmpscl")],
                            Value::Int(c),
                        );
                    } else if mixdef == 2 {
                        let md = self.read_bsi_i64(12);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("mixdata")],
                            Value::Int(md),
                        );
                    } else if mixdef == 3 {
                        let mut mixdefbitsread: i64 = 0;
                        let mixdeflen = self.read_bsi_i64(5);
                        mixdefbitsread += 5;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("mixdeflen")],
                            Value::Int(mixdeflen),
                        );
                        let mixdata2 = self.read_bsi_i64(1) != 0;
                        mixdefbitsread += 1;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("mixdata2")],
                            Value::Bool(mixdata2),
                        );
                        if mixdata2 {
                            let a = self.read_bsi_i64(1) != 0;
                            mixdefbitsread += 1;
                            let b = self.read_bsi_i64(1) != 0;
                            mixdefbitsread += 1;
                            let c = self.read_bsi_i64(3);
                            mixdefbitsread += 3;
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("premixcmpsel")],
                                Value::Bool(a),
                            );
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("drcsrc")],
                                Value::Bool(b),
                            );
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("premixcmpscl")],
                                Value::Int(c),
                            );

                            for (name, count_bits) in [
                                ("extpgmlscl", true),
                                ("extpgmcscl", true),
                                ("extpgmrscl", false), // matches PHP line 297 quirk (no $mixdefbitsread += 4)
                                ("extpgmlsscl", true),
                                ("extpgmrsscl", true),
                                ("extpgmlfescl", true),
                                ("dmixscl", true),
                            ] {
                                let fl = self.read_bsi_i64(1) != 0;
                                mixdefbitsread += 1;
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k(name)],
                                    Value::Bool(fl),
                                );
                                if fl {
                                    let v = self.read_bsi_i64(4);
                                    if count_bits {
                                        mixdefbitsread += 4;
                                    }
                                    set_path(
                                        &mut h.host.info,
                                        &[k("ac3"), k("raw"), k("bsi"), k(name)],
                                        Value::Int(v),
                                    );
                                }
                            }
                            let addch = self.read_bsi_i64(1) != 0;
                            mixdefbitsread += 1;
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("addch")],
                                Value::Bool(addch),
                            );
                            if addch {
                                for name in ["extpgmaux1scl", "extpgmaux2scl"] {
                                    let fl = self.read_bsi_i64(1) != 0;
                                    mixdefbitsread += 1;
                                    set_path(
                                        &mut h.host.info,
                                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k(name)],
                                        Value::Bool(fl),
                                    );
                                    if fl {
                                        let v = self.read_bsi_i64(4);
                                        mixdefbitsread += 4;
                                        set_path(
                                            &mut h.host.info,
                                            &[k("ac3"), k("raw"), k("bsi"), k(name)],
                                            Value::Int(v),
                                        );
                                    }
                                }
                            }
                        }
                        let mixdata3 = self.read_bsi_i64(1) != 0;
                        mixdefbitsread += 1;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("mixdata3")],
                            Value::Bool(mixdata3),
                        );
                        if mixdata3 {
                            let sp = self.read_bsi_i64(5);
                            mixdefbitsread += 5;
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("spchdat")],
                                Value::Int(sp),
                            );
                            let addsp = self.read_bsi_i64(1) != 0;
                            mixdefbitsread += 1;
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("addspchdat")],
                                Value::Bool(addsp),
                            );
                            if addsp {
                                let sp1 = self.read_bsi_i64(5);
                                mixdefbitsread += 5;
                                let att1 = self.read_bsi_i64(2);
                                mixdefbitsread += 2;
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("spchdat1")],
                                    Value::Int(sp1),
                                );
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("spchan1att")],
                                    Value::Int(att1),
                                );
                                let addsp1 = self.read_bsi_i64(1) != 0;
                                mixdefbitsread += 1;
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("addspchdat1")],
                                    Value::Bool(addsp1),
                                );
                                if addsp1 {
                                    let sp2 = self.read_bsi_i64(5);
                                    mixdefbitsread += 5;
                                    let att2 = self.read_bsi_i64(3);
                                    mixdefbitsread += 3;
                                    set_path(
                                        &mut h.host.info,
                                        &[k("ac3"), k("raw"), k("bsi"), k("spchdat2")],
                                        Value::Int(sp2),
                                    );
                                    set_path(
                                        &mut h.host.info,
                                        &[k("ac3"), k("raw"), k("bsi"), k("spchan2att")],
                                        Value::Int(att2),
                                    );
                                }
                            }
                        }
                        let mixdata_bits = (8 * (mixdeflen + 2)) - mixdefbitsread;
                        let mixdata_fill = if mixdata_bits % 8 != 0 {
                            8 - (mixdata_bits % 8)
                        } else {
                            0
                        };
                        let md = self.read_header_bsi(mixdata_bits.max(0) as usize);
                        let mdf = self.read_header_bsi(mixdata_fill.max(0) as usize);
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("mixdata")],
                            md,
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("mixdatafill")],
                            mdf,
                        );
                    }
                    if acmod < 2 {
                        let pf = self.read_bsi_i64(1) != 0;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("paninfo")],
                            Value::Bool(pf),
                        );
                        if pf {
                            let pm = self.read_bsi_i64(8);
                            let pi = self.read_bsi_i64(6);
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("panmean")],
                                Value::Int(pm),
                            );
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("paninfo")],
                                Value::Int(pi),
                            );
                        }
                        if acmod == 0 {
                            let pf2 = self.read_bsi_i64(1) != 0;
                            set_path(
                                &mut h.host.info,
                                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("paninfo2")],
                                Value::Bool(pf2),
                            );
                            if pf2 {
                                let pm2 = self.read_bsi_i64(8);
                                let pi2 = self.read_bsi_i64(6);
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("panmean2")],
                                    Value::Int(pm2),
                                );
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("paninfo2")],
                                    Value::Int(pi2),
                                );
                            }
                        }
                    }
                    let fmc = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("frmmixcfginfo")],
                        Value::Bool(fmc),
                    );
                    if fmc {
                        if numblkscod == 0 {
                            let v = self.read_bsi_i64(5);
                            set_path(
                                &mut h.host.info,
                                &[
                                    k("ac3"),
                                    k("raw"),
                                    k("bsi"),
                                    k("blkmixcfginfo"),
                                    Key::Int(0),
                                ],
                                Value::Int(v),
                            );
                        } else {
                            for blk in 0..numblkscod {
                                let fl = self.read_bsi_i64(1) != 0;
                                let fk = format!("blkmixcfginfo{blk}");
                                set_path(
                                    &mut h.host.info,
                                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k(&fk)],
                                    Value::Bool(fl),
                                );
                                if fl {
                                    let v = self.read_bsi_i64(5);
                                    set_path(
                                        &mut h.host.info,
                                        &[
                                            k("ac3"),
                                            k("raw"),
                                            k("bsi"),
                                            k("blkmixcfginfo"),
                                            Key::Int(blk),
                                        ],
                                        Value::Int(v),
                                    );
                                }
                            }
                        }
                    }
                }
            }
            let infomdat = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("infomdat")],
                Value::Bool(infomdat),
            );
            if infomdat {
                let bsmod = self.read_bsi_i64(3);
                let copyrightb = self.read_bsi_i64(1) != 0;
                let origbs = self.read_bsi_i64(1) != 0;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("bsmod")],
                    Value::Int(bsmod),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("copyrightb")],
                    Value::Bool(copyrightb),
                );
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("origbs")],
                    Value::Bool(origbs),
                );
                if acmod == 2 {
                    let ds = self.read_bsi_i64(2);
                    let dh = self.read_bsi_i64(2);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("dsurmod")],
                        Value::Int(ds),
                    );
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("dheadphonmod")],
                        Value::Int(dh),
                    );
                }
                if acmod >= 6 {
                    let dex = self.read_bsi_i64(2);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("dsurexmod")],
                        Value::Int(dex),
                    );
                }
                let ap1 = self.read_bsi_i64(1) != 0;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("audprodi")],
                    Value::Bool(ap1),
                );
                if ap1 {
                    let ml = self.read_bsi_i64(5);
                    let rt = self.read_bsi_i64(2);
                    let ad = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("mixlevel")],
                        Value::Int(ml),
                    );
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("roomtyp")],
                        Value::Int(rt),
                    );
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("adconvtyp")],
                        Value::Bool(ad),
                    );
                }
                if acmod == 0 {
                    let ap2 = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("audprodi2")],
                        Value::Bool(ap2),
                    );
                    if ap2 {
                        let ml2 = self.read_bsi_i64(5);
                        let rt2 = self.read_bsi_i64(2);
                        let ad2 = self.read_bsi_i64(1) != 0;
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("mixlevel2")],
                            Value::Int(ml2),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("roomtyp2")],
                            Value::Int(rt2),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("adconvtyp2")],
                            Value::Bool(ad2),
                        );
                    }
                }
                if fscod < 3 {
                    let sf = self.read_bsi_i64(1) != 0;
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("sourcefscod")],
                        Value::Bool(sf),
                    );
                }
            }
            if strmtyp == 0 && numblkscod != 3 {
                let cs = self.read_bsi_i64(1) != 0;
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("convsync")],
                    Value::Bool(cs),
                );
            }
            if strmtyp == 2 {
                let blkid_val = if numblkscod != 3 {
                    Value::Int(1)
                } else {
                    Value::Bool(self.read_bsi_i64(1) != 0)
                };
                let blkid_truthy = php_truthy(&blkid_val);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("blkid")],
                    blkid_val,
                );
                if blkid_truthy {
                    let fsc = self.read_bsi_i64(6);
                    set_path(
                        &mut h.host.info,
                        &[k("ac3"), k("raw"), k("bsi"), k("frmsizecod")],
                        Value::Int(fsc),
                    );
                }
            }
            let addbsi = self.read_bsi_i64(1) != 0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("raw"), k("bsi"), k("flags"), k("addbsi")],
                Value::Bool(addbsi),
            );
            if addbsi {
                let addbsil = self.read_bsi_i64(6);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("addbsil")],
                    Value::Int(addbsil),
                );
                let addbsi_v = self.read_header_bsi(((addbsil + 1) * 8) as usize);
                set_path(
                    &mut h.host.info,
                    &[k("ac3"), k("raw"), k("bsi"), k("addbsi")],
                    addbsi_v,
                );
            }
        } else {
            let err = format!(
                "Bit stream identification is version {bsid_pre}, but getID3() only understands up to version 16. Please submit a support ticket with a sample file."
            );
            h.error(err.as_bytes());
            h.host.info.remove(&k("ac3"));
            return Ok(false);
        }

        // Common post-processing
        let fscod2 = get_path(&h.host.info, &["ac3", "raw", "bsi", "fscod2"]).cloned();
        let fscod_v = get_path(&h.host.info, &["ac3", "raw", "bsi", "fscod"])
            .cloned()
            .unwrap_or(Value::Int(0));
        let sr = if let Some(f2) = fscod2 {
            gmod::ac3_sample_rate_code_lookup2(&f2)?
        } else {
            gmod::ac3_sample_rate_code_lookup(&fscod_v)?
        };
        set_path(&mut h.host.info, &[k("ac3"), k("sample_rate")], sr.clone());
        if fscod_v.to_int() <= 3 {
            set_path(&mut h.host.info, &[k("audio"), k("sample_rate")], sr);
        } else {
            let w = format!("Unexpected ac3.bsi.fscod value: {}", fscod_v.to_int());
            h.warning(w.as_bytes());
        }

        if let Some(frmsizecod_v) =
            get_path(&h.host.info, &["ac3", "raw", "bsi", "frmsizecod"]).cloned()
        {
            let fl = gmod::ac3_frame_size_lookup(&frmsizecod_v, &fscod_v)?;
            let br = gmod::ac3_bitrate_lookup(&frmsizecod_v)?;
            set_path(&mut h.host.info, &[k("ac3"), k("frame_length")], fl);
            set_path(&mut h.host.info, &[k("ac3"), k("bitrate")], br);
        } else if let Some(frmsiz_v) =
            get_path(&h.host.info, &["ac3", "raw", "bsi", "frmsiz"]).cloned()
            && php_truthy(&frmsiz_v)
        {
            let base = (frmsiz_v.to_int() + 1) * 16 * 30;
            let br = php_round_half_away(((base as f64) * 1.05) / 16000.0) * 16000.0;
            set_path(
                &mut h.host.info,
                &[k("ac3"), k("bitrate")],
                Value::Float(br),
            );
        }

        let br_val = get_path(&h.host.info, &["ac3", "bitrate"])
            .cloned()
            .unwrap_or(Value::Null);
        set_path(&mut h.host.info, &[k("audio"), k("bitrate")], br_val);

        let bsmod_opt = get_path(&h.host.info, &["ac3", "raw", "bsi", "bsmod"]).cloned();
        let acmod_opt = get_path(&h.host.info, &["ac3", "raw", "bsi", "acmod"]).cloned();
        if let (Some(bm), Some(am)) = (bsmod_opt, acmod_opt.clone()) {
            let st = gmod::ac3_service_type_lookup(&bm, &am)?;
            set_path(&mut h.host.info, &[k("ac3"), k("service_type")], st);
        }

        let acmod_v = acmod_opt.unwrap_or(Value::Int(0));
        let coding_mode = gmod::ac3_audio_coding_mode_lookup(&acmod_v)?;
        if let Value::Array(cm_arr) = coding_mode {
            for (ck, cv) in cm_arr.iter() {
                set_path(&mut h.host.info, &[k("ac3"), ck.clone()], cv.clone());
            }
        }
        let chanmode = match acmod_v.to_int() {
            0 | 1 => "mono",
            3 | 4 => "stereo",
            _ => "surround",
        };
        set_path(
            &mut h.host.info,
            &[k("audio"), k("channelmode")],
            ss(chanmode),
        );

        let num_channels = get_path(&h.host.info, &["ac3", "num_channels"])
            .cloned()
            .unwrap_or(Value::Null);
        let lfeon_v = get_path(&h.host.info, &["ac3", "raw", "bsi", "flags", "lfeon"])
            .cloned()
            .unwrap_or(Value::Bool(false));
        let lfeon = php_truthy(&lfeon_v);
        set_path(
            &mut h.host.info,
            &[k("ac3"), k("lfe_enabled")],
            Value::Bool(lfeon),
        );
        let audio_channels = if lfeon {
            ss(&format!("{}.1", php_value_to_str(&num_channels)))
        } else {
            num_channels
        };
        set_path(
            &mut h.host.info,
            &[k("audio"), k("channels")],
            audio_channels,
        );

        let ce = gmod::ac3_channels_enabled_lookup(&acmod_v, &Value::Bool(lfeon))?;
        set_path(&mut h.host.info, &[k("ac3"), k("channels_enabled")], ce);
        let dialnorm = get_path(&h.host.info, &["ac3", "raw", "bsi", "dialnorm"])
            .map(Value::to_int)
            .unwrap_or(0);
        set_path(
            &mut h.host.info,
            &[k("ac3"), k("dialogue_normalization")],
            ss(&format!("-{dialnorm}dB")),
        );

        Ok(true)
    }
}

// ============================================================================
// getid3_flac (wp-includes/ID3/module.audio.flac.php)
// ============================================================================

/// `getid3_flac` (`wp-includes/ID3/module.audio.flac.php`).
#[derive(Debug, Default)]
pub struct GetId3Flac;

impl GetId3Flac {
    pub const SYNCWORD: &'static [u8; 4] = b"fLaC";

    /// `getid3_flac::Analyze()`
    pub fn analyze(&self, h: &mut GetId3Handler) -> R<bool> {
        let avdataoffset = info_i64(&h.host.info, "avdataoffset");
        h.fseek(avdataoffset, SEEK_SET)?;
        let stream_marker = h.fread(4)?;
        if stream_marker.as_slice() != Self::SYNCWORD {
            let exp = glib::print_hex_bytes(
                &sv(Self::SYNCWORD),
                &Value::Bool(true),
                &Value::Bool(true),
                &Value::Bool(true),
            )?;
            let fnd = glib::print_hex_bytes(
                &sv(&stream_marker),
                &Value::Bool(true),
                &Value::Bool(true),
                &Value::Bool(true),
            )?;
            let msg = format!(
                "Expecting \"{}\" at offset {avdataoffset}, found \"{}\"",
                String::from_utf8_lossy(&exp),
                String::from_utf8_lossy(&fnd)
            );
            return Ok(h.error(msg.as_bytes()));
        }
        h.host.info.insert(k("fileformat"), ss("flac"));
        set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("flac"));
        set_path(
            &mut h.host.info,
            &[k("audio"), k("bitrate_mode")],
            ss("vbr"),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("lossless")],
            Value::Bool(true),
        );

        self.parse_metadata(h)
    }

    /// `getid3_flac::parseMETAdata()`
    pub fn parse_metadata(&self, h: &mut GetId3Handler) -> R<bool> {
        loop {
            let block_offset = h.ftell()?;
            let block_header = h.fread(4)?;
            let lbfbt = be_int(php_slice(&block_header, 0, 1));
            let last_block_flag = (lbfbt & 0x80) != 0;
            let block_type = lbfbt & 0x7F;
            let block_length = be_int(php_slice(&block_header, 1, 3));
            let block_type_text_v = gmod::flac_meta_block_type_lookup(&Value::Int(block_type))?;
            let block_type_text =
                String::from_utf8_lossy(&block_type_text_v.to_string_bytes()).into_owned();

            let avdataend = info_i64(&h.host.info, "avdataend");
            if block_offset + 4 + block_length > avdataend {
                let w = format!(
                    "METADATA_BLOCK_HEADER.BLOCK_TYPE ({block_type_text}) at offset {block_offset} extends beyond end of file"
                );
                h.warning(w.as_bytes());
                break;
            }
            if block_length < 1 {
                if block_type_text != "reserved" {
                    let w = format!(
                        "METADATA_BLOCK_HEADER.BLOCK_LENGTH ({block_type_text}) at offset {block_offset} is zero bytes"
                    );
                    h.warning(w.as_bytes());
                    if !last_block_flag {
                        continue;
                    }
                    break;
                }
                let e = format!(
                    "METADATA_BLOCK_HEADER.BLOCK_LENGTH ({block_length}) at offset {block_offset} is invalid"
                );
                h.error(e.as_bytes());
                break;
            }

            let mut raw = PhpArray::new();
            raw.insert(k("offset"), Value::Int(block_offset));
            raw.insert(k("last_meta_block"), Value::Bool(last_block_flag));
            raw.insert(k("block_type"), Value::Int(block_type));
            raw.insert(k("block_type_text"), ss(&block_type_text));
            raw.insert(k("block_length"), Value::Int(block_length));
            let block_data = if block_type != 0x06 {
                let d = h.fread(block_length)?;
                raw.insert(k("block_data"), Value::String(d.clone()));
                d
            } else {
                Vec::new()
            };
            set_path(
                &mut h.host.info,
                &[k("flac"), k(&block_type_text), k("raw")],
                Value::Array(raw),
            );

            match block_type_text.as_str() {
                "STREAMINFO" => {
                    if !self.parse_streaminfo(h, &block_data)? {
                        return Ok(false);
                    }
                }
                "PADDING" => {
                    unset_path(&mut h.host.info, &[k("flac"), k("PADDING")]);
                }
                "APPLICATION" => {
                    if !self.parse_application(h, &block_data)? {
                        return Ok(false);
                    }
                }
                "SEEKTABLE" => {
                    if !self.parse_seektable(h, &block_data)? {
                        return Ok(false);
                    }
                }
                "VORBIS_COMMENT" => {
                    if !self.parse_vorbis_comment(h, &block_data)? {
                        return Ok(false);
                    }
                }
                "CUESHEET" => {
                    if !self.parse_cuesheet(h, &block_data)? {
                        return Ok(false);
                    }
                }
                "PICTURE" => {
                    if !self.parse_picture(h)? {
                        return Ok(false);
                    }
                }
                _ => {
                    let w = format!(
                        "Unhandled METADATA_BLOCK_HEADER.BLOCK_TYPE ({block_type}) at offset {block_offset}"
                    );
                    h.warning(w.as_bytes());
                }
            }

            unset_path(
                &mut h.host.info,
                &[k("flac"), k(&block_type_text), k("raw")],
            );
            let pos = h.ftell()?;
            h.host.info.insert(k("avdataoffset"), Value::Int(pos));

            if last_block_flag {
                break;
            }
        }

        // Handle tags
        if let Some(comments) =
            get_path(&h.host.info, &["flac", "VORBIS_COMMENT", "comments"]).cloned()
            && php_truthy(&comments)
        {
            set_path(&mut h.host.info, &[k("flac"), k("comments")], comments);
        }
        if let Some(vendor) = get_path(&h.host.info, &["flac", "VORBIS_COMMENT", "vendor"]).cloned()
            && php_truthy(&vendor)
        {
            let v_str =
                String::from_utf8_lossy(&vendor.to_string_bytes()).replace("reference ", "");
            set_path(&mut h.host.info, &[k("audio"), k("encoder")], ss(&v_str));
        }

        // Copy attachments to 'comments' array if necessary
        if !matches!(h.host.option_save_attachments, AttachmentMode::None)
            && let Some(Value::Array(pics)) = get_path(&h.host.info, &["flac", "PICTURE"]).cloned()
        {
            for (_, entry_v) in pics.iter() {
                let Value::Array(entry) = entry_v else {
                    continue;
                };
                if entry.get(&k("data")).is_some_and(php_truthy) {
                    if get_path(&h.host.info, &["flac", "comments", "picture"]).is_none() {
                        set_path(
                            &mut h.host.info,
                            &[k("flac"), k("comments"), k("picture")],
                            Value::Array(PhpArray::new()),
                        );
                    }
                    let mut cpd = PhpArray::new();
                    for pk in [
                        "data",
                        "image_mime",
                        "image_width",
                        "image_height",
                        "imagetype",
                        "picturetype",
                        "description",
                        "datalength",
                    ] {
                        if let Some(v) = entry.get(&k(pk))
                            && !matches!(v, Value::Null)
                        {
                            cpd.insert(k(pk), v.clone());
                        }
                    }
                    push_path(
                        &mut h.host.info,
                        &[k("flac"), k("comments"), k("picture")],
                        Value::Array(cpd),
                    );
                }
            }
        }

        if let Some(Value::Array(si)) = get_path(&h.host.info, &["flac", "STREAMINFO"]).cloned() {
            if !h.is_dependency_for(b"matroska") {
                let avend = info_i64(&h.host.info, "avdataend");
                let avoff = info_i64(&h.host.info, "avdataoffset");
                set_path(
                    &mut h.host.info,
                    &[k("flac"), k("compressed_audio_bytes")],
                    Value::Int(avend - avoff),
                );
            }
            let samples = si
                .get(&k("samples_stream"))
                .cloned()
                .unwrap_or(Value::Int(0));
            let channels = si.get(&k("channels")).cloned().unwrap_or(Value::Int(0));
            let bps = si
                .get(&k("bits_per_sample"))
                .cloned()
                .unwrap_or(Value::Int(0));
            let bps_bytes = php_div(&bps, &Value::Int(8));
            let sc = php_mul(&samples, &channels);
            let uncompressed = php_mul(&sc, &bps_bytes);
            set_path(
                &mut h.host.info,
                &[k("flac"), k("uncompressed_audio_bytes")],
                uncompressed.clone(),
            );
            if uncompressed.to_float() == 0.0 && samples.to_float() > 0.0 {
                return Ok(h.error(b"Corrupt FLAC file: uncompressed_audio_bytes == zero"));
            }
            let compressed = get_path(&h.host.info, &["flac", "compressed_audio_bytes"]).cloned();
            if let Some(comp) = compressed
                && php_truthy(&comp)
                && samples.to_float() > 0.0
            {
                let ratio = php_div(&comp, &uncompressed);
                set_path(
                    &mut h.host.info,
                    &[k("flac"), k("compression_ratio")],
                    ratio,
                );
            }
        }

        // md5_data_source
        if let Some(sig_v) =
            get_path(&h.host.info, &["flac", "STREAMINFO", "audio_signature"]).cloned()
            && !matches!(sig_v, Value::Null)
        {
            let sig = sig_v.to_string_bytes();
            if sig.as_slice() == [0u8; 16] {
                h.warning(b"FLAC STREAMINFO.audio_signature is null (known issue with libOggFLAC)");
            } else {
                let mut hex = String::with_capacity(sig.len() * 2);
                for &b in &sig {
                    use std::fmt::Write;
                    let _ = write!(hex, "{b:02x}");
                }
                if hex.len() == 32 && hex.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
                    h.host.info.insert(k("md5_data_source"), ss(&hex));
                }
            }
        }

        if let Some(bps_v) =
            get_path(&h.host.info, &["flac", "STREAMINFO", "bits_per_sample"]).cloned()
            && !matches!(bps_v, Value::Null)
        {
            let bps_i = bps_v.to_int();
            set_path(&mut h.host.info, &[k("audio"), k("bits_per_sample")], bps_v);
            if bps_i == 8 {
                h.warning(b"FLAC calculates MD5 data strangely on 8-bit audio, so the stored md5_data_source value will not match the decoded WAV file");
            }
        }

        Ok(true)
    }

    /// `getid3_flac::parseSTREAMINFOdata( $BlockData )`
    pub fn parse_streaminfo_data(block_data: &[u8]) -> R<PhpArray> {
        let mut si = PhpArray::new();
        si.insert(k("min_block_size"), be_int_val(php_slice(block_data, 0, 2)));
        si.insert(k("max_block_size"), be_int_val(php_slice(block_data, 2, 2)));
        si.insert(k("min_frame_size"), be_int_val(php_slice(block_data, 4, 3)));
        si.insert(k("max_frame_size"), be_int_val(php_slice(block_data, 7, 3)));

        let srcsbss = glib::big_endian2bin(&sv(php_slice(block_data, 10, 8)))?;
        si.insert(
            k("sample_rate"),
            glib::bin2dec(&sv(php_slice(&srcsbss, 0, 20)), &Value::Bool(false))?,
        );
        let ch = glib::bin2dec(&sv(php_slice(&srcsbss, 20, 3)), &Value::Bool(false))?.to_int() + 1;
        si.insert(k("channels"), Value::Int(ch));
        let bps = glib::bin2dec(&sv(php_slice(&srcsbss, 23, 5)), &Value::Bool(false))?.to_int() + 1;
        si.insert(k("bits_per_sample"), Value::Int(bps));
        si.insert(
            k("samples_stream"),
            glib::bin2dec(&sv(php_slice(&srcsbss, 28, 36)), &Value::Bool(false))?,
        );
        si.insert(k("audio_signature"), sv(php_slice(block_data, 18, 16)));
        Ok(si)
    }

    /// `getid3_flac::parseSTREAMINFO( $BlockData )`
    pub fn parse_streaminfo(&self, h: &mut GetId3Handler, block_data: &[u8]) -> R<bool> {
        let si = Self::parse_streaminfo_data(block_data)?;
        let sr = si.get(&k("sample_rate")).cloned().unwrap_or(Value::Int(0));
        let ch = si.get(&k("channels")).cloned().unwrap_or(Value::Int(0));
        let bps = si
            .get(&k("bits_per_sample"))
            .cloned()
            .unwrap_or(Value::Int(0));
        let samples = si
            .get(&k("samples_stream"))
            .cloned()
            .unwrap_or(Value::Int(0));
        set_path(
            &mut h.host.info,
            &[k("flac"), k("STREAMINFO")],
            Value::Array(si),
        );

        if php_truthy(&sr) {
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("vbr"),
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("sample_rate")],
                sr.clone(),
            );
            set_path(&mut h.host.info, &[k("audio"), k("channels")], ch);
            set_path(&mut h.host.info, &[k("audio"), k("bits_per_sample")], bps);
            let playtime = php_div(&samples, &sr);
            let pt_pos = playtime.to_float() > 0.0;
            h.host.info.insert(k("playtime_seconds"), playtime.clone());
            if pt_pos {
                if !h.is_dependency_for(b"matroska") {
                    let avend = info_i64(&h.host.info, "avdataend");
                    let avoff = info_i64(&h.host.info, "avdataoffset");
                    let br = php_div(&Value::Int((avend - avoff) * 8), &playtime);
                    set_path(&mut h.host.info, &[k("audio"), k("bitrate")], br);
                } else {
                    h.warning(
                        b"Cannot determine audio bitrate because total stream size is unknown",
                    );
                }
            }
        } else {
            return Ok(h.error(b"Corrupt METAdata block: STREAMINFO"));
        }
        Ok(true)
    }

    /// `getid3_flac::parseAPPLICATION( $BlockData )`
    pub fn parse_application(&self, h: &mut GetId3Handler, block_data: &[u8]) -> R<bool> {
        let app_id = be_int(php_slice(block_data, 0, 4));
        let name = gmod::flac_application_id_lookup(&Value::Int(app_id))?;
        set_path(
            &mut h.host.info,
            &[k("flac"), k("APPLICATION"), Key::Int(app_id), k("name")],
            name,
        );
        set_path(
            &mut h.host.info,
            &[k("flac"), k("APPLICATION"), Key::Int(app_id), k("data")],
            sv(php_slice_from(block_data, 4)),
        );
        Ok(true)
    }

    /// `getid3_flac::parseSEEKTABLE( $BlockData )`
    pub fn parse_seektable(&self, h: &mut GetId3Handler, block_data: &[u8]) -> R<bool> {
        let mut offset = 0usize;
        let block_length = block_data.len();
        let placeholder = [0xFFu8; 8];
        while offset < block_length {
            let sample_num_str = php_slice(block_data, offset, 8);
            offset += 8;
            if sample_num_str == placeholder {
                let prev = get_path(&h.host.info, &["flac", "SEEKTABLE", "placeholders"])
                    .map(Value::to_int)
                    .unwrap_or(0);
                set_path(
                    &mut h.host.info,
                    &[k("flac"), k("SEEKTABLE"), k("placeholders")],
                    Value::Int(prev + 1),
                );
                offset += 10;
            } else {
                let sample_num_v = be_int_val(sample_num_str);
                let sk = match sample_num_v {
                    Value::Int(i) => Key::Int(i),
                    other => Key::from_bytes(php_value_to_str(&other).into_bytes()),
                };
                let off_v = be_int_val(php_slice(block_data, offset, 8));
                offset += 8;
                let samp_v = be_int_val(php_slice(block_data, offset, 2));
                offset += 2;
                set_path(
                    &mut h.host.info,
                    &[k("flac"), k("SEEKTABLE"), sk.clone(), k("offset")],
                    off_v,
                );
                set_path(
                    &mut h.host.info,
                    &[k("flac"), k("SEEKTABLE"), sk, k("samples")],
                    samp_v,
                );
            }
        }
        Ok(true)
    }

    /// `getid3_flac::parseVORBIS_COMMENT( $BlockData )`
    pub fn parse_vorbis_comment(&self, h: &mut GetId3Handler, _block_data: &[u8]) -> R<bool> {
        let matroska_str = if h.is_dependency_for(b"matroska") {
            Some(h.data_string.clone())
        } else {
            None
        };
        h.with_child(None, matroska_str.as_deref(), |child| {
            let ogg = GetId3Ogg;
            let _ = ogg.parse_vorbis_comments(child)?;
            Ok(())
        })?;
        if let Some(Value::Array(mut ogg_arr)) = h.host.info.remove(&k("ogg")) {
            ogg_arr.remove(&k("comments_raw"));
            set_path(
                &mut h.host.info,
                &[k("flac"), k("VORBIS_COMMENT")],
                Value::Array(ogg_arr),
            );
        }
        Ok(true)
    }

    /// `getid3_flac::parseCUESHEET( $BlockData )`
    pub fn parse_cuesheet(&self, h: &mut GetId3Handler, block_data: &[u8]) -> R<bool> {
        let mut offset = 0usize;
        let mcn_raw = php_slice(block_data, offset, 128);
        let mcn = mcn_raw
            .iter()
            .copied()
            .skip_while(|&b| b == 0)
            .collect::<Vec<u8>>();
        let mcn_end = mcn.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
        let mcn = mcn[..mcn_end].to_vec();
        offset += 128;

        let lead_in = be_int_val(php_slice(block_data, offset, 8));
        offset += 8;
        let is_cd = (be_int(php_slice(block_data, offset, 1)) & 0x80) != 0;
        offset += 1;
        offset += 258; // reserved
        let num_tracks = be_int(php_slice(block_data, offset, 1));
        offset += 1;

        set_path(
            &mut h.host.info,
            &[k("flac"), k("CUESHEET"), k("media_catalog_number")],
            Value::String(mcn),
        );
        set_path(
            &mut h.host.info,
            &[k("flac"), k("CUESHEET"), k("lead_in_samples")],
            lead_in,
        );
        set_path(
            &mut h.host.info,
            &[k("flac"), k("CUESHEET"), k("flags"), k("is_cd")],
            Value::Bool(is_cd),
        );
        set_path(
            &mut h.host.info,
            &[k("flac"), k("CUESHEET"), k("number_tracks")],
            Value::Int(num_tracks),
        );

        for _ in 0..num_tracks {
            let track_sample_offset = be_int_val(php_slice(block_data, offset, 8));
            offset += 8;
            let track_number = be_int(php_slice(block_data, offset, 1));
            offset += 1;
            let isrc = php_slice(block_data, offset, 12).to_vec();
            offset += 12;
            let track_flags_raw = be_int(php_slice(block_data, offset, 1));
            offset += 1;
            let is_audio = (track_flags_raw & 0x80) != 0;
            let pre_emphasis = (track_flags_raw & 0x40) != 0;
            offset += 13; // reserved
            let index_points = be_int(php_slice(block_data, offset, 1));
            offset += 1;

            let tk = Key::Int(track_number);
            set_path(
                &mut h.host.info,
                &[
                    k("flac"),
                    k("CUESHEET"),
                    k("tracks"),
                    tk.clone(),
                    k("sample_offset"),
                ],
                track_sample_offset,
            );
            set_path(
                &mut h.host.info,
                &[k("flac"), k("CUESHEET"), k("tracks"), tk.clone(), k("isrc")],
                Value::String(isrc),
            );
            set_path(
                &mut h.host.info,
                &[
                    k("flac"),
                    k("CUESHEET"),
                    k("tracks"),
                    tk.clone(),
                    k("flags"),
                    k("is_audio"),
                ],
                Value::Bool(is_audio),
            );
            set_path(
                &mut h.host.info,
                &[
                    k("flac"),
                    k("CUESHEET"),
                    k("tracks"),
                    tk.clone(),
                    k("flags"),
                    k("pre_emphasis"),
                ],
                Value::Bool(pre_emphasis),
            );
            set_path(
                &mut h.host.info,
                &[
                    k("flac"),
                    k("CUESHEET"),
                    k("tracks"),
                    tk.clone(),
                    k("index_points"),
                ],
                Value::Int(index_points),
            );

            for _ in 0..index_points {
                let idx_sample_offset = be_int_val(php_slice(block_data, offset, 8));
                offset += 8;
                let idx_num = be_int(php_slice(block_data, offset, 1));
                offset += 1;
                offset += 3; // reserved
                set_path(
                    &mut h.host.info,
                    &[
                        k("flac"),
                        k("CUESHEET"),
                        k("tracks"),
                        tk.clone(),
                        k("indexes"),
                        Key::Int(idx_num),
                    ],
                    idx_sample_offset,
                );
            }
        }
        Ok(true)
    }

    /// `getid3_flac::parsePICTURE()`
    pub fn parse_picture(&self, h: &mut GetId3Handler) -> R<bool> {
        let mut pic = PhpArray::new();
        let typeid = be_int(&h.fread(4)?);
        let picturetype = gmod::flac_picture_type_lookup(&Value::Int(typeid))?;
        let mime_len = be_int(&h.fread(4)?);
        let image_mime = h.fread(mime_len)?;
        let descr_len = be_int(&h.fread(4)?);
        let descr = if descr_len != 0 {
            Some(h.fread(descr_len)?)
        } else {
            None
        };
        let image_width = be_int(&h.fread(4)?);
        let image_height = be_int(&h.fread(4)?);
        let color_depth = be_int(&h.fread(4)?);
        let colors_indexed = be_int(&h.fread(4)?);
        let datalength = be_int(&h.fread(4)?);

        pic.insert(k("typeid"), Value::Int(typeid));
        pic.insert(k("picturetype"), picturetype.clone());
        pic.insert(k("image_mime"), Value::String(image_mime.clone()));
        if let Some(d) = descr {
            pic.insert(k("description"), Value::String(d));
        }
        pic.insert(k("image_width"), Value::Int(image_width));
        pic.insert(k("image_height"), Value::Int(image_height));
        pic.insert(k("color_depth"), Value::Int(color_depth));
        pic.insert(k("colors_indexed"), Value::Int(colors_indexed));
        pic.insert(k("datalength"), Value::Int(datalength));

        let data = if image_mime.as_slice() == b"-->" {
            Value::String(h.fread(datalength)?)
        } else {
            let pos = h.ftell()?;
            let pt_s = String::from_utf8_lossy(&picturetype.to_string_bytes()).replace('/', "_");
            let name = format!("{pt_s}_{pos}");
            h.save_attachment(name.as_bytes(), pos, datalength, Some(&image_mime))?
        };
        pic.insert(k("data"), data);
        push_path(
            &mut h.host.info,
            &[k("flac"), k("PICTURE")],
            Value::Array(pic),
        );
        Ok(true)
    }
}

// ============================================================================
// getid3_ogg (wp-includes/ID3/module.audio.ogg.php)
// ============================================================================

/// `getid3_ogg` (`wp-includes/ID3/module.audio.ogg.php`).
#[derive(Debug, Default)]
pub struct GetId3Ogg;

impl GetId3Ogg {
    /// `getid3_ogg::Analyze()`
    pub fn analyze(&self, h: &mut GetId3Handler) -> R<bool> {
        h.host.info.insert(k("fileformat"), ss("ogg"));

        if h.host
            .info
            .get(&k("id3v2"))
            .is_some_and(|v| !matches!(v, Value::Null))
        {
            h.warning(b"Illegal ID3v2 tag present.");
        }
        if h.host
            .info
            .get(&k("id3v1"))
            .is_some_and(|v| !matches!(v, Value::Null))
        {
            h.warning(b"Illegal ID3v1 tag present.");
        }
        if h.host
            .info
            .get(&k("ape"))
            .is_some_and(|v| !matches!(v, Value::Null))
        {
            h.warning(b"Illegal APE tag present.");
        }

        // Page 1 - Stream Header
        let avdataoffset = info_i64(&h.host.info, "avdataoffset");
        h.fseek(avdataoffset, SEEK_SET)?;

        let oggpageinfo_val = self.parse_ogg_page_header(h)?;
        let (page_seqno, page_length) = match &oggpageinfo_val {
            Value::Array(arr) => (
                arr.get(&k("page_seqno")).map(Value::to_int).unwrap_or(0),
                arr.get(&k("page_length")).map(Value::to_int).unwrap_or(0),
            ),
            _ => (0, 0),
        };
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), Key::Int(page_seqno)],
            oggpageinfo_val.clone(),
        );

        let buf_sz = h.host.fread_buffer_size as i64;
        if h.ftell()? >= buf_sz {
            let err = format!(
                "Could not find start of Ogg page in the first {buf_sz} bytes (this might not be an Ogg-Vorbis file?)"
            );
            h.error(err.as_bytes());
            h.host.info.remove(&k("fileformat"));
            h.host.info.remove(&k("ogg"));
            return Ok(false);
        }

        let filedata = h.fread(page_length)?;
        let mut filedataoffset = 0usize;

        if php_slice(&filedata, 0, 4) == b"fLaC" {
            set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("flac"));
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("vbr"),
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("lossless")],
                Value::Bool(true),
            );
        } else if php_slice(&filedata, 1, 6) == b"vorbis" {
            let mut ogg_arr = match oggpageinfo_val {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            self.parse_vorbis_page_header(h, &filedata, &mut filedataoffset, &mut ogg_arr)?;
        } else if php_slice(&filedata, 0, 8) == b"OpusHead" {
            let mut ogg_arr = match oggpageinfo_val {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            if !self.parse_opus_page_header(h, &filedata, &mut filedataoffset, &mut ogg_arr)? {
                return Ok(false);
            }
        } else if php_slice(&filedata, 0, 8) == b"Speex   " {
            set_path(
                &mut h.host.info,
                &[k("audio"), k("dataformat")],
                ss("speex"),
            );
            h.host.info.insert(k("mime_type"), ss("audio/speex"));
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("abr"),
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("lossless")],
                Value::Bool(false),
            );

            let seq_k = Key::Int(page_seqno);
            let speex_str = php_slice(&filedata, filedataoffset, 8).to_vec();
            filedataoffset += 8;
            let speex_ver = php_slice(&filedata, filedataoffset, 20).to_vec();
            filedataoffset += 20;
            let read_le4 = |off: &mut usize| -> Value {
                let v = le_int_val(php_slice(&filedata, *off, 4));
                *off += 4;
                v
            };
            let speex_ver_id = read_le4(&mut filedataoffset);
            let header_size = read_le4(&mut filedataoffset);
            let rate = read_le4(&mut filedataoffset);
            let mode = read_le4(&mut filedataoffset);
            let mode_bs_ver = read_le4(&mut filedataoffset);
            let nb_channels = read_le4(&mut filedataoffset);
            let bitrate = read_le4(&mut filedataoffset);
            let framesize = read_le4(&mut filedataoffset);
            let vbr_v = read_le4(&mut filedataoffset);
            let frames_per_pkt = read_le4(&mut filedataoffset);
            let extra_headers = read_le4(&mut filedataoffset);
            let reserved1 = read_le4(&mut filedataoffset);
            let reserved2 = read_le4(&mut filedataoffset);

            let info = &mut h.host.info;
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("speex_string")],
                Value::String(speex_str),
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("speex_version")],
                Value::String(speex_ver.clone()),
            );
            set_path(
                info,
                &[
                    k("ogg"),
                    k("pageheader"),
                    seq_k.clone(),
                    k("speex_version_id"),
                ],
                speex_ver_id,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("header_size")],
                header_size,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("rate")],
                rate.clone(),
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("mode")],
                mode.clone(),
            );
            set_path(
                info,
                &[
                    k("ogg"),
                    k("pageheader"),
                    seq_k.clone(),
                    k("mode_bitstream_version"),
                ],
                mode_bs_ver,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("nb_channels")],
                nb_channels.clone(),
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("bitrate")],
                bitrate,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("framesize")],
                framesize,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("vbr")],
                vbr_v.clone(),
            );
            set_path(
                info,
                &[
                    k("ogg"),
                    k("pageheader"),
                    seq_k.clone(),
                    k("frames_per_packet"),
                ],
                frames_per_pkt,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("extra_headers")],
                extra_headers,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k.clone(), k("reserved1")],
                reserved1,
            );
            set_path(
                info,
                &[k("ogg"), k("pageheader"), seq_k, k("reserved2")],
                reserved2,
            );

            let vbr_bool = php_truthy(&vbr_v);
            let band_type = gmod::ogg_speex_band_mode_lookup(&mode)?;
            set_path(
                info,
                &[k("speex"), k("speex_version")],
                Value::String(php_trim_ws(&speex_ver)),
            );
            set_path(info, &[k("speex"), k("sample_rate")], rate.clone());
            set_path(info, &[k("speex"), k("channels")], nb_channels.clone());
            set_path(info, &[k("speex"), k("vbr")], Value::Bool(vbr_bool));
            set_path(info, &[k("speex"), k("band_type")], band_type);

            set_path(info, &[k("audio"), k("sample_rate")], rate);
            set_path(info, &[k("audio"), k("channels")], nb_channels);
            if vbr_bool {
                set_path(info, &[k("audio"), k("bitrate_mode")], ss("vbr"));
            }
        } else if php_slice(&filedata, 0, 7) == b"\x80theora" {
            let r_be = |off: &mut usize, n: usize| -> i64 {
                let v = be_int(php_slice(&filedata, *off, n));
                *off += n;
                v
            };
            let magic = php_slice(&filedata, filedataoffset, 7).to_vec();
            filedataoffset += 7;
            let ver_maj = r_be(&mut filedataoffset, 1);
            let ver_min = r_be(&mut filedataoffset, 1);
            let ver_rev = r_be(&mut filedataoffset, 1);
            let fw_mb = r_be(&mut filedataoffset, 2);
            let fh_mb = r_be(&mut filedataoffset, 2);
            let res_x = r_be(&mut filedataoffset, 3);
            let res_y = r_be(&mut filedataoffset, 3);
            let pic_x = r_be(&mut filedataoffset, 1);
            let pic_y = r_be(&mut filedataoffset, 1);
            let fr_num = r_be(&mut filedataoffset, 4);
            let fr_den = r_be(&mut filedataoffset, 4);
            let pa_num = r_be(&mut filedataoffset, 3);
            let pa_den = r_be(&mut filedataoffset, 3);
            let cs_id = r_be(&mut filedataoffset, 1);
            let nom_br = r_be(&mut filedataoffset, 3);
            let flags = r_be(&mut filedataoffset, 2);

            let quality = (flags & 0xFC00) >> 10;
            let kfg_shift = (flags & 0x03E0) >> 5;
            let pf_id = (flags & 0x0018) >> 3;
            let reserved = flags & 0x0007;
            let color_space = gmod::ogg_theora_color_space(&Value::Int(cs_id))?;
            let pixel_format = gmod::ogg_theora_pixel_format(&Value::Int(pf_id))?;

            let info = &mut h.host.info;
            let th = &[k("ogg"), k("pageheader"), k("theora")];
            let mut set_th = |f: &str, v: Value| {
                set_path(
                    info,
                    &[th[0].clone(), th[1].clone(), th[2].clone(), k(f)],
                    v,
                );
            };
            set_th("theora_magic", Value::String(magic));
            set_th("version_major", Value::Int(ver_maj));
            set_th("version_minor", Value::Int(ver_min));
            set_th("version_revision", Value::Int(ver_rev));
            set_th("frame_width_macroblocks", Value::Int(fw_mb));
            set_th("frame_height_macroblocks", Value::Int(fh_mb));
            set_th("resolution_x", Value::Int(res_x));
            set_th("resolution_y", Value::Int(res_y));
            set_th("picture_offset_x", Value::Int(pic_x));
            set_th("picture_offset_y", Value::Int(pic_y));
            set_th("frame_rate_numerator", Value::Int(fr_num));
            set_th("frame_rate_denominator", Value::Int(fr_den));
            set_th("pixel_aspect_numerator", Value::Int(pa_num));
            set_th("pixel_aspect_denominator", Value::Int(pa_den));
            set_th("color_space_id", Value::Int(cs_id));
            set_th("nominal_bitrate", Value::Int(nom_br));
            set_th("flags", Value::Int(flags));
            set_th("quality", Value::Int(quality));
            set_th("kfg_shift", Value::Int(kfg_shift));
            set_th("pixel_format_id", Value::Int(pf_id));
            set_th("reserved", Value::Int(reserved));
            set_th("color_space", color_space);
            set_th("pixel_format", pixel_format);

            set_path(info, &[k("video"), k("dataformat")], ss("theora"));
            info.insert(k("mime_type"), ss("video/ogg"));
            set_path(info, &[k("video"), k("resolution_x")], Value::Int(res_x));
            set_path(info, &[k("video"), k("resolution_y")], Value::Int(res_y));
            if fr_den > 0 {
                set_path(
                    info,
                    &[k("video"), k("frame_rate")],
                    Value::Float(fr_num as f64 / fr_den as f64),
                );
            }
            if pa_den > 0 {
                set_path(
                    info,
                    &[k("video"), k("pixel_aspect_ratio")],
                    Value::Float(pa_num as f64 / pa_den as f64),
                );
            }
            let w = format!(
                "Ogg Theora (v3) not fully supported in this version of getID3 [{GETID3_VERSION}] -- bitrate, playtime and all audio data are currently unavailable"
            );
            h.warning(w.as_bytes());
        } else if php_slice(&filedata, 0, 8) == b"fishead\x00" {
            filedataoffset += 8;
            let vmaj = le_int_val(php_slice(&filedata, filedataoffset, 2));
            filedataoffset += 2;
            let vmin = le_int_val(php_slice(&filedata, filedataoffset, 2));
            filedataoffset += 2;
            let pt_num = le_int_val(php_slice(&filedata, filedataoffset, 8));
            filedataoffset += 8;
            let pt_den = le_int_val(php_slice(&filedata, filedataoffset, 8));
            filedataoffset += 8;
            let bt_num = le_int_val(php_slice(&filedata, filedataoffset, 8));
            filedataoffset += 8;
            let bt_den = le_int_val(php_slice(&filedata, filedataoffset, 8));
            filedataoffset += 8;
            let utc = le_int_val(php_slice(&filedata, filedataoffset, 20));
            filedataoffset += 20;

            let ver_str = format!("{}.{}", php_value_to_str(&vmaj), php_value_to_str(&vmin));
            let pt = glib::safe_div(&pt_num, &pt_den, &Value::Int(0))?;
            let bt = glib::safe_div(&bt_num, &bt_den, &Value::Int(0))?;
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("version_major"),
                ],
                vmaj,
            );
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("version_minor"),
                ],
                vmin,
            );
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("presentationtime_numerator"),
                ],
                pt_num,
            );
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("presentationtime_denominator"),
                ],
                pt_den,
            );
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("basetime_numerator"),
                ],
                bt_num,
            );
            set_path(
                &mut h.host.info,
                &[
                    k("ogg"),
                    k("skeleton"),
                    k("fishead"),
                    k("raw"),
                    k("basetime_denominator"),
                ],
                bt_den,
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("skeleton"), k("fishead"), k("raw"), k("utc")],
                utc.clone(),
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("skeleton"), k("fishead"), k("version")],
                ss(&ver_str),
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("skeleton"), k("fishead"), k("presentationtime")],
                pt,
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("skeleton"), k("fishead"), k("basetime")],
                bt,
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("skeleton"), k("fishead"), k("utc")],
                utc,
            );

            let mut counter = 0i64;
            let mut last_start_offset: i64;
            loop {
                let page_v = self.parse_ogg_page_header(h)?;
                let (seqno, plen, pend, pstart) = match &page_v {
                    Value::Array(a) => (
                        a.get(&k("page_seqno")).map(Value::to_int).unwrap_or(0),
                        a.get(&k("page_length")).map(Value::to_int).unwrap_or(0),
                        a.get(&k("page_end_offset")).map(Value::to_int).unwrap_or(0),
                        a.get(&k("page_start_offset"))
                            .map(Value::to_int)
                            .unwrap_or(0),
                    ),
                    _ => (0, 0, 0, 0),
                };
                last_start_offset = pstart;
                let pk = format!("{seqno}.{counter}");
                counter += 1;
                set_path(
                    &mut h.host.info,
                    &[k("ogg"), k("pageheader"), k(&pk)],
                    page_v.clone(),
                );
                let fd = h.fread(plen)?;
                h.fseek(pend, SEEK_SET)?;

                if php_slice(&fd, 0, 8) == b"fisbone\x00" {
                    let mut fdo = 8usize;
                    let mho = le_int_val(php_slice(&fd, fdo, 4));
                    fdo += 4;
                    let sn = le_int_val(php_slice(&fd, fdo, 4));
                    fdo += 4;
                    let nhp = le_int_val(php_slice(&fd, fdo, 4));
                    fdo += 4;
                    let grn = le_int_val(php_slice(&fd, fdo, 8));
                    fdo += 8;
                    let grd = le_int_val(php_slice(&fd, fdo, 8));
                    fdo += 8;
                    let bg = le_int_val(php_slice(&fd, fdo, 8));
                    fdo += 8;
                    let pr = le_int_val(php_slice(&fd, fdo, 4));
                    fdo += 4;
                    let gs = le_int_val(php_slice(&fd, fdo, 1));
                    fdo += 1;
                    let pad = php_slice(&fd, fdo, 3).to_vec();
                    let fb = &mut h.host.info;
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("message_header_offset"),
                        ],
                        mho,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("serial_number"),
                        ],
                        sn,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("number_header_packets"),
                        ],
                        nhp,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("granulerate_numerator"),
                        ],
                        grn,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("granulerate_denominator"),
                        ],
                        grd,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("basegranule"),
                        ],
                        bg,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("preroll"),
                        ],
                        pr,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("granuleshift"),
                        ],
                        gs,
                    );
                    set_path(
                        fb,
                        &[
                            k("ogg"),
                            k("skeleton"),
                            k("fisbone"),
                            k("raw"),
                            k("padding"),
                        ],
                        Value::String(pad),
                    );
                } else if php_slice(&fd, 1, 6) == b"theora" {
                    set_path(
                        &mut h.host.info,
                        &[k("video"), k("dataformat")],
                        ss("theora1"),
                    );
                    let e = format!(
                        "Ogg Theora (v1) not correctly handled in this version of getID3 [{GETID3_VERSION}]"
                    );
                    h.error(e.as_bytes());
                } else if php_slice(&fd, 1, 6) == b"vorbis" {
                    let mut pa = match page_v {
                        Value::Array(a) => a,
                        _ => PhpArray::new(),
                    };
                    self.parse_vorbis_page_header(h, &fd, &mut filedataoffset, &mut pa)?;
                } else {
                    h.error(b"unexpected");
                }
                if !(seqno == 0 && php_slice(&fd, 0, 8) != b"fisbone\x00") {
                    break;
                }
            }
            h.fseek(last_start_offset, SEEK_SET)?;
            let e = format!(
                "Ogg Skeleton not correctly handled in this version of getID3 [{GETID3_VERSION}]"
            );
            h.error(e.as_bytes());
        } else if php_slice(&filedata, 0, 5) == b"\x7FFLAC" {
            set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("flac"));
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("vbr"),
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("lossless")],
                Value::Bool(true),
            );

            let vmaj = php_slice(&filedata, 5, 1)
                .first()
                .copied()
                .map_or(0, i64::from);
            let vmin = php_slice(&filedata, 6, 1)
                .first()
                .copied()
                .map_or(0, i64::from);
            let hp = be_int(php_slice(&filedata, 7, 2)) + 1;
            let magic = php_slice(&filedata, 9, 4).to_vec();
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("flac"), k("header"), k("version_major")],
                Value::Int(vmaj),
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("flac"), k("header"), k("version_minor")],
                Value::Int(vmin),
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("flac"), k("header"), k("header_packets")],
                Value::Int(hp),
            );
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("flac"), k("header"), k("magic")],
                Value::String(magic.clone()),
            );
            if magic.as_slice() != b"fLaC" {
                let hex = glib::print_hex_bytes(
                    &Value::String(magic.clone()),
                    &Value::Bool(true),
                    &Value::Bool(true),
                    &Value::Bool(true),
                )?;
                let hex_t = php_trim_ws(&hex);
                let err = format!(
                    "Ogg-FLAC expecting \"fLaC\", found \"{}\" ({})",
                    String::from_utf8_lossy(&magic),
                    String::from_utf8_lossy(&hex_t)
                );
                return Ok(h.error(err.as_bytes()));
            }
            let si_bytes = be_int_val(php_slice(&filedata, 13, 4));
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("flac"), k("header"), k("STREAMINFO_bytes")],
                si_bytes,
            );
            let si = GetId3Flac::parse_streaminfo_data(php_slice(&filedata, 17, 34))?;
            let sr = si.get(&k("sample_rate")).cloned().unwrap_or(Value::Int(0));
            let ch = si.get(&k("channels")).cloned().unwrap_or(Value::Int(0));
            let bps = si
                .get(&k("bits_per_sample"))
                .cloned()
                .unwrap_or(Value::Int(0));
            let samples = si
                .get(&k("samples_stream"))
                .cloned()
                .unwrap_or(Value::Int(0));
            set_path(
                &mut h.host.info,
                &[k("flac"), k("STREAMINFO")],
                Value::Array(si),
            );
            if php_truthy(&sr) {
                set_path(
                    &mut h.host.info,
                    &[k("audio"), k("bitrate_mode")],
                    ss("vbr"),
                );
                set_path(
                    &mut h.host.info,
                    &[k("audio"), k("sample_rate")],
                    sr.clone(),
                );
                set_path(&mut h.host.info, &[k("audio"), k("channels")], ch);
                set_path(&mut h.host.info, &[k("audio"), k("bits_per_sample")], bps);
                let pt = glib::safe_div(&samples, &sr, &Value::Int(0))?;
                h.host.info.insert(k("playtime_seconds"), pt);
            }
        } else {
            let found = String::from_utf8_lossy(php_slice(&filedata, 0, 8));
            let err = format!(
                "Expecting one of \"vorbis\", \"Speex\", \"OpusHead\", \"vorbis\", \"fishhead\", \"theora\", \"fLaC\" identifier strings, found \"{found}\""
            );
            h.error(err.as_bytes());
            h.host.info.remove(&k("ogg"));
            h.host.info.remove(&k("mime_type"));
            return Ok(false);
        }

        // Page 2 - Comment Header
        let page2_val = self.parse_ogg_page_header(h)?;
        let (p2_seqno, p2_len) = match &page2_val {
            Value::Array(a) => (
                a.get(&k("page_seqno")).map(Value::to_int).unwrap_or(0),
                a.get(&k("page_length")).map(Value::to_int).unwrap_or(0),
            ),
            _ => (0, 0),
        };
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), Key::Int(p2_seqno)],
            page2_val,
        );

        let dataformat = get_path(&h.host.info, &["audio", "dataformat"])
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();

        match dataformat.as_str() {
            "vorbis" => {
                let fd2 = h.fread(p2_len)?;
                let pkt_type = le_int_val(php_slice(&fd2, 0, 1));
                let stype = php_slice(&fd2, 1, 6).to_vec();
                set_path(
                    &mut h.host.info,
                    &[
                        k("ogg"),
                        k("pageheader"),
                        Key::Int(p2_seqno),
                        k("packet_type"),
                    ],
                    pkt_type,
                );
                set_path(
                    &mut h.host.info,
                    &[
                        k("ogg"),
                        k("pageheader"),
                        Key::Int(p2_seqno),
                        k("stream_type"),
                    ],
                    Value::String(stype),
                );
                self.parse_vorbis_comments(h)?;
            }
            "flac" => {
                let ok = h.with_child(None, None, |child| GetId3Flac.parse_metadata(child))?;
                if !ok {
                    h.error(b"Failed to parse FLAC headers");
                    return Ok(false);
                }
            }
            "speex" => {
                h.fseek(p2_len, SEEK_CUR)?;
                self.parse_vorbis_comments(h)?;
            }
            "opus" => {
                let fd2 = h.fread(p2_len)?;
                let stype = php_slice(&fd2, 0, 8).to_vec();
                set_path(
                    &mut h.host.info,
                    &[
                        k("ogg"),
                        k("pageheader"),
                        Key::Int(p2_seqno),
                        k("stream_type"),
                    ],
                    Value::String(stype.clone()),
                );
                if stype.as_slice() != b"OpusTags" {
                    let err = format!(
                        "Expected \"OpusTags\" as header but got \"{}\"",
                        String::from_utf8_lossy(&stype)
                    );
                    h.error(err.as_bytes());
                    return Ok(false);
                }
                self.parse_vorbis_comments(h)?;
            }
            _ => {}
        }

        // Last Page - Number of Samples
        let avdataend = info_i64(&h.host.info, "avdataend");
        if !glib::int_value_supported(&Value::Int(avdataend)) {
            let gb = php_round_half_away(i64::MAX as f64 / 1073741824.0) as i64;
            let w = format!(
                "Unable to parse Ogg end chunk file (PHP does not support file operations beyond {gb}GB)"
            );
            h.warning(w.as_bytes());
        } else {
            let buf_sz = h.host.fread_buffer_size as i64;
            h.fseek((avdataend - buf_sz).max(0), SEEK_SET)?;
            let mut last_chunk = h.fread(buf_sz)?;
            last_chunk.reverse();
            if let Some(mut last_pos) = find_subslice(&last_chunk, b"SggO", 0)
                && last_pos != 0
            {
                if php_slice(&last_chunk, 13, 8) == [0xFFu8; 8] {
                    if let Some(p2) = find_subslice(&last_chunk, b"SggO", last_pos + 1) {
                        last_pos = p2;
                    } else {
                        last_pos = 0; // PHP strpos returns false -> casts to 0 in subtraction
                    }
                }
                h.fseek(avdataend - (last_pos as i64 + 4), SEEK_SET)?;
                let new_avend = h.ftell()?;
                h.host.info.insert(k("avdataend"), Value::Int(new_avend));
                let eos = self.parse_ogg_page_header(h)?;
                let samples = match &eos {
                    Value::Array(a) => a
                        .get(&k("pcm_abs_position"))
                        .cloned()
                        .unwrap_or(Value::Int(0)),
                    _ => Value::Int(0),
                };
                set_path(
                    &mut h.host.info,
                    &[k("ogg"), k("pageheader"), k("eos")],
                    eos,
                );
                set_path(&mut h.host.info, &[k("ogg"), k("samples")], samples.clone());
                if samples.to_float() == 0.0 {
                    h.error(b"Corrupt Ogg file: eos.number of samples == zero");
                    return Ok(false);
                }
                if let Some(sr) = get_path(&h.host.info, &["audio", "sample_rate"]).cloned()
                    && php_truthy(&sr)
                {
                    let avoff = info_i64(&h.host.info, "avdataoffset");
                    let bits = Value::Int((new_avend - avoff) * 8);
                    let num = php_mul(&bits, &sr);
                    let avg = php_div(&num, &samples);
                    set_path(&mut h.host.info, &[k("ogg"), k("bitrate_average")], avg);
                }
            }
        }

        if let Some(avg) = get_path(&h.host.info, &["ogg", "bitrate_average"]).cloned()
            && php_truthy(&avg)
        {
            set_path(&mut h.host.info, &[k("audio"), k("bitrate")], avg);
        } else if let Some(nom) = get_path(&h.host.info, &["ogg", "bitrate_nominal"]).cloned()
            && php_truthy(&nom)
        {
            set_path(&mut h.host.info, &[k("audio"), k("bitrate")], nom);
        } else if let (Some(bmin), Some(bmax)) = (
            get_path(&h.host.info, &["ogg", "bitrate_min"]).cloned(),
            get_path(&h.host.info, &["ogg", "bitrate_max"]).cloned(),
        ) && php_truthy(&bmin)
            && php_truthy(&bmax)
        {
            let sum = Value::Int(bmin.to_int() + bmax.to_int());
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate")],
                php_div(&sum, &Value::Int(2)),
            );
        }

        if let Some(br) = get_path(&h.host.info, &["audio", "bitrate"]).cloned()
            && !matches!(br, Value::Null)
            && h.host
                .info
                .get(&k("playtime_seconds"))
                .is_none_or(|v| matches!(v, Value::Null))
        {
            if br.to_float() == 0.0 {
                h.error(b"Corrupt Ogg file: bitrate_audio == zero");
                return Ok(false);
            }
            let avend = info_i64(&h.host.info, "avdataend");
            let avoff = info_i64(&h.host.info, "avdataoffset");
            let pt = (((avend - avoff) * 8) as f64) / br.to_float();
            h.host.info.insert(k("playtime_seconds"), Value::Float(pt));
        }

        if let Some(vendor_v) = get_path(&h.host.info, &["ogg", "vendor"]).cloned()
            && !matches!(vendor_v, Value::Null)
        {
            let v_bytes = vendor_v.to_string_bytes();
            let enc = if v_bytes.starts_with(b"Encoded with ") {
                v_bytes[b"Encoded with ".len()..].to_vec()
            } else {
                v_bytes
            };
            set_path(
                &mut h.host.info,
                &[k("audio"), k("encoder")],
                Value::String(enc.clone()),
            );

            if get_path(&h.host.info, &["audio", "dataformat"])
                .is_some_and(|v| v.to_string_bytes().as_slice() == b"vorbis")
            {
                let starts_xiph = enc.len() >= 8
                    && &enc[0..4] == b"Xiph"
                    && enc[4] != b'\n'
                    && &enc[5..8] == b"Org";
                if starts_xiph {
                    let bmode = get_path(&h.host.info, &["audio", "bitrate_mode"])
                        .map(|v| v.to_string_bytes())
                        .unwrap_or_default();
                    let ch = get_path(&h.host.info, &["audio", "channels"])
                        .map(Value::to_int)
                        .unwrap_or(0);
                    let sr = get_path(&h.host.info, &["audio", "sample_rate"])
                        .map(Value::to_int)
                        .unwrap_or(0);
                    let nom = get_path(&h.host.info, &["ogg", "bitrate_nominal"])
                        .cloned()
                        .unwrap_or(Value::Int(0));
                    if bmode.as_slice() == b"abr" {
                        let r = php_round_half_away(nom.to_float() / 1000.0);
                        set_path(
                            &mut h.host.info,
                            &[k("audio"), k("encoder_options")],
                            ss(&format!("-b {}", php_float_to_str(r))),
                        );
                    } else if bmode.as_slice() == b"vbr" && ch == 2 && (44100..=48000).contains(&sr)
                    {
                        let q = gmod::ogg_get_quality_from_nominal_bitrate(&nom)?;
                        set_path(
                            &mut h.host.info,
                            &[k("audio"), k("encoder_options")],
                            ss(&format!("-q {}", php_value_to_str(&q))),
                        );
                    }
                }
                let has_opts =
                    get_path(&h.host.info, &["audio", "encoder_options"]).is_some_and(php_truthy);
                let nom_opt = get_path(&h.host.info, &["ogg", "bitrate_nominal"]).cloned();
                if !has_opts
                    && let Some(nom) = nom_opt
                    && php_truthy(&nom)
                {
                    let kbps = php_round_half_away(nom.to_float() / 1000.0) as i64;
                    set_path(
                        &mut h.host.info,
                        &[k("audio"), k("encoder_options")],
                        ss(&format!("Nominal bitrate: {kbps}kbps")),
                    );
                }
            }
        }

        Ok(true)
    }

    /// `getid3_ogg::ParseVorbisPageHeader( &$filedata, &$filedataoffset, &$oggpageinfo )`
    pub fn parse_vorbis_page_header(
        &self,
        h: &mut GetId3Handler,
        filedata: &[u8],
        filedataoffset: &mut usize,
        oggpageinfo: &mut PhpArray,
    ) -> R<bool> {
        let page_seqno = oggpageinfo
            .get(&k("page_seqno"))
            .map(Value::to_int)
            .unwrap_or(0);
        set_path(
            &mut h.host.info,
            &[k("audio"), k("dataformat")],
            ss("vorbis"),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("lossless")],
            Value::Bool(false),
        );

        let pkt_type = le_int_val(php_slice(filedata, *filedataoffset, 1));
        *filedataoffset += 1;
        let stream_type = php_slice(filedata, *filedataoffset, 6).to_vec();
        *filedataoffset += 6;
        let bs_ver = le_int_val(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;
        let num_ch = le_int_val(php_slice(filedata, *filedataoffset, 1));
        *filedataoffset += 1;
        let sample_rate = le_int_val(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;

        set_path(
            &mut h.host.info,
            &[
                k("ogg"),
                k("pageheader"),
                Key::Int(page_seqno),
                k("packet_type"),
            ],
            pkt_type,
        );
        set_path(
            &mut h.host.info,
            &[
                k("ogg"),
                k("pageheader"),
                Key::Int(page_seqno),
                k("stream_type"),
            ],
            Value::String(stream_type),
        );
        set_path(&mut h.host.info, &[k("ogg"), k("bitstreamversion")], bs_ver);
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("numberofchannels")],
            num_ch.clone(),
        );
        set_path(&mut h.host.info, &[k("audio"), k("channels")], num_ch);
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("samplerate")],
            sample_rate.clone(),
        );

        if sample_rate.to_int() == 0 {
            h.error(b"Corrupt Ogg file: sample rate == zero");
            return Ok(false);
        }

        set_path(
            &mut h.host.info,
            &[k("audio"), k("sample_rate")],
            sample_rate,
        );
        set_path(&mut h.host.info, &[k("ogg"), k("samples")], Value::Int(0));
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("bitrate_average")],
            Value::Int(0),
        );

        let br_max = le_int_val(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;
        let br_nom = le_int_val(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;
        let br_min = le_int_val(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;
        let bs_byte = le_int(php_slice(filedata, *filedataoffset, 1));
        let bs_small = 1i64 << (bs_byte & 0x0F);
        let bs_large = 1i64 << ((bs_byte & 0xF0) >> 4);
        let stop_bit = bs_byte;

        set_path(
            &mut h.host.info,
            &[k("ogg"), k("bitrate_max")],
            br_max.clone(),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("bitrate_nominal")],
            br_nom.clone(),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("bitrate_min")],
            br_min.clone(),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("blocksize_small")],
            Value::Int(bs_small),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("blocksize_large")],
            Value::Int(bs_large),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("stop_bit")],
            Value::Int(stop_bit),
        );

        set_path(
            &mut h.host.info,
            &[k("audio"), k("bitrate_mode")],
            ss("vbr"),
        );
        if br_max.to_int() == 0xFFFF_FFFF {
            unset_path(&mut h.host.info, &[k("ogg"), k("bitrate_max")]);
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("abr"),
            );
        }
        if br_nom.to_int() == 0xFFFF_FFFF {
            unset_path(&mut h.host.info, &[k("ogg"), k("bitrate_nominal")]);
        }
        if br_min.to_int() == 0xFFFF_FFFF {
            unset_path(&mut h.host.info, &[k("ogg"), k("bitrate_min")]);
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bitrate_mode")],
                ss("abr"),
            );
        }
        Ok(true)
    }

    /// `getid3_ogg::ParseOpusPageHeader( &$filedata, &$filedataoffset, &$oggpageinfo )`
    pub fn parse_opus_page_header(
        &self,
        h: &mut GetId3Handler,
        filedata: &[u8],
        filedataoffset: &mut usize,
        _oggpageinfo: &mut PhpArray,
    ) -> R<bool> {
        set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("opus"));
        h.host
            .info
            .insert(k("mime_type"), ss("audio/ogg; codecs=opus"));
        set_path(
            &mut h.host.info,
            &[k("audio"), k("bitrate_mode")],
            ss("vbr"),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("lossless")],
            Value::Bool(false),
        );

        let magic = php_slice(filedata, *filedataoffset, 8).to_vec();
        *filedataoffset += 8;
        let version = le_int(php_slice(filedata, *filedataoffset, 1));
        *filedataoffset += 1;

        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), k("opus"), k("opus_magic")],
            Value::String(magic),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), k("opus"), k("version")],
            Value::Int(version),
        );
        if !(1..=15).contains(&version) {
            h.error(b"Unknown opus version number (only accepting 1-15)");
            return Ok(false);
        }

        let out_ch = le_int(php_slice(filedata, *filedataoffset, 1));
        *filedataoffset += 1;
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), k("opus"), k("out_channel_count")],
            Value::Int(out_ch),
        );
        if out_ch == 0 {
            h.error(b"Invalid channel count in opus header (must not be zero)");
            return Ok(false);
        }

        let pre_skip = le_int(php_slice(filedata, *filedataoffset, 2));
        *filedataoffset += 2;
        let input_sr = le_int(php_slice(filedata, *filedataoffset, 4));
        *filedataoffset += 4;

        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), k("opus"), k("pre_skip")],
            Value::Int(pre_skip),
        );
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("pageheader"), k("opus"), k("input_sample_rate")],
            Value::Int(input_sr),
        );

        set_path(
            &mut h.host.info,
            &[k("opus"), k("opus_version")],
            Value::Int(version),
        );
        set_path(
            &mut h.host.info,
            &[k("opus"), k("sample_rate_input")],
            Value::Int(input_sr),
        );
        set_path(
            &mut h.host.info,
            &[k("opus"), k("out_channel_count")],
            Value::Int(out_ch),
        );

        set_path(
            &mut h.host.info,
            &[k("audio"), k("channels")],
            Value::Int(out_ch),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("sample_rate_input")],
            Value::Int(input_sr),
        );
        set_path(
            &mut h.host.info,
            &[k("audio"), k("sample_rate")],
            Value::Int(48000),
        );
        Ok(true)
    }

    /// `getid3_ogg::ParseOggPageHeader()`
    pub fn parse_ogg_page_header(&self, h: &mut GetId3Handler) -> R<Value> {
        let page_start_offset = h.ftell()?;
        let buf_sz = h.host.fread_buffer_size as i64;
        let mut filedata = h.fread(buf_sz)?;
        let mut filedataoffset = 0usize;
        loop {
            let cur = php_slice(&filedata, filedataoffset, 4);
            filedataoffset += 1;
            if cur == b"OggS" {
                break;
            }
            if h.ftell()? - page_start_offset >= buf_sz {
                return Ok(Value::Bool(false));
            }
            if filedataoffset + 28 > filedata.len() {
                if h.feof()? {
                    return Ok(Value::Bool(false));
                }
                let more = h.fread(buf_sz)?;
                if more.is_empty() {
                    return Ok(Value::Bool(false));
                }
                filedata.extend_from_slice(&more);
            }
        }
        filedataoffset += 3; // strlen('OggS') - 1

        let stream_structver = le_int(php_slice(&filedata, filedataoffset, 1));
        filedataoffset += 1;
        let flags_raw = le_int(php_slice(&filedata, filedataoffset, 1));
        filedataoffset += 1;
        let pcm_abs = le_int_val(php_slice(&filedata, filedataoffset, 8));
        filedataoffset += 8;
        let serialno = le_int_val(php_slice(&filedata, filedataoffset, 4));
        filedataoffset += 4;
        let seqno = le_int_val(php_slice(&filedata, filedataoffset, 4));
        filedataoffset += 4;
        let checksum = le_int_val(php_slice(&filedata, filedataoffset, 4));
        filedataoffset += 4;
        let page_segments = le_int(php_slice(&filedata, filedataoffset, 1));
        filedataoffset += 1;

        let mut seg_table = PhpArray::new();
        let mut page_length = 0i64;
        for i in 0..page_segments {
            let v = le_int(php_slice(&filedata, filedataoffset, 1));
            filedataoffset += 1;
            seg_table.insert(Key::Int(i), Value::Int(v));
            page_length += v;
        }

        let header_end_offset = page_start_offset + filedataoffset as i64;
        let page_end_offset = header_end_offset + page_length;
        h.fseek(header_end_offset, SEEK_SET)?;

        let mut flags = PhpArray::new();
        flags.insert(k("fresh"), Value::Bool((flags_raw & 0x01) != 0));
        flags.insert(k("bos"), Value::Bool((flags_raw & 0x02) != 0));
        flags.insert(k("eos"), Value::Bool((flags_raw & 0x04) != 0));

        let mut out = PhpArray::new();
        out.insert(k("page_start_offset"), Value::Int(page_start_offset));
        out.insert(k("stream_structver"), Value::Int(stream_structver));
        out.insert(k("flags_raw"), Value::Int(flags_raw));
        out.insert(k("flags"), Value::Array(flags));
        out.insert(k("pcm_abs_position"), pcm_abs);
        out.insert(k("stream_serialno"), serialno);
        out.insert(k("page_seqno"), seqno);
        out.insert(k("page_checksum"), checksum);
        out.insert(k("page_segments"), Value::Int(page_segments));
        out.insert(k("page_length"), Value::Int(page_length));
        if page_segments > 0 {
            out.insert(k("segment_table"), Value::Array(seg_table));
        }
        out.insert(k("header_end_offset"), Value::Int(header_end_offset));
        out.insert(k("page_end_offset"), Value::Int(page_end_offset));
        Ok(Value::Array(out))
    }

    /// `getid3_ogg::ParseVorbisComments()`
    pub fn parse_vorbis_comments(&self, h: &mut GetId3Handler) -> R<bool> {
        let original_offset = h.ftell()?;
        let mut commentdata: Vec<u8>;
        let mut commentdataoffset = 0usize;
        let mut vorbis_comment_page = 1i64;
        let comment_start_offset: i64;

        let dataformat = get_path(&h.host.info, &["audio", "dataformat"])
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();

        match dataformat.as_str() {
            "vorbis" | "speex" | "opus" => {
                let page_val = get_path(&h.host.info, &["ogg", "pageheader"])
                    .and_then(|v| match v {
                        Value::Array(a) => a.get(&Key::Int(vorbis_comment_page)).cloned(),
                        _ => None,
                    })
                    .unwrap_or(Value::Array(PhpArray::new()));
                let (pstart, psegs) = match &page_val {
                    Value::Array(a) => (
                        a.get(&k("page_start_offset"))
                            .map(Value::to_int)
                            .unwrap_or(0),
                        a.get(&k("page_segments")).map(Value::to_int).unwrap_or(0),
                    ),
                    _ => (0, 0),
                };
                comment_start_offset = pstart;
                h.fseek(comment_start_offset, SEEK_SET)?;
                commentdataoffset = (27 + psegs) as usize;
                let seg_len = gmod::ogg_page_segment_length(&page_val, &Value::Int(1))?.to_int();
                commentdata = h.fread(seg_len + commentdataoffset as i64)?;
                if dataformat == "vorbis" {
                    commentdataoffset += 7; // strlen('vorbis') + 1
                } else if dataformat == "opus" {
                    commentdataoffset += 8; // strlen('OpusTags')
                }
            }
            "flac" => {
                comment_start_offset =
                    get_path(&h.host.info, &["flac", "VORBIS_COMMENT", "raw", "offset"])
                        .map(Value::to_int)
                        .unwrap_or(0)
                        + 4;
                let block_len = get_path(
                    &h.host.info,
                    &["flac", "VORBIS_COMMENT", "raw", "block_length"],
                )
                .map(Value::to_int)
                .unwrap_or(0);
                h.fseek(comment_start_offset, SEEK_SET)?;
                commentdata = h.fread(block_len)?;
            }
            _ => return Ok(false),
        }

        let vendor_size = le_int(php_slice(&commentdata, commentdataoffset, 4)).max(0) as usize;
        commentdataoffset += 4;
        let vendor = php_slice(&commentdata, commentdataoffset, vendor_size).to_vec();
        commentdataoffset += vendor_size;
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("vendor")],
            Value::String(vendor),
        );

        let comments_count = le_int(php_slice(&commentdata, commentdataoffset, 4));
        commentdataoffset += 4;
        h.host.info.insert(
            k("avdataoffset"),
            Value::Int(comment_start_offset + commentdataoffset as i64),
        );

        // PHP: $ThisFileInfo_ogg_comments_raw = &$info['ogg']['comments_raw'];
        // Creates `comments_raw` key in $info['ogg'] BEFORE `comments` is populated.
        set_path(
            &mut h.host.info,
            &[k("ogg"), k("comments_raw")],
            Value::Array(PhpArray::new()),
        );
        let mut comments_raw = PhpArray::new();
        for i in 0..comments_count {
            if i >= 10000 {
                let w = format!(
                    "Unexpectedly large number ({comments_count}) of Ogg comments - breaking after reading {i} comments"
                );
                h.warning(w.as_bytes());
                break;
            }
            let dataoffset = comment_start_offset + commentdataoffset as i64;
            if h.ftell()? < dataoffset + 4 {
                let page_v = self.parse_ogg_page_header(h)?;
                if let Value::Array(ref pa) = page_v {
                    let seqno = pa.get(&k("page_seqno")).map(Value::to_int).unwrap_or(0);
                    let psegs =
                        pa.get(&k("page_segments")).map(Value::to_int).unwrap_or(0) as usize;
                    set_path(
                        &mut h.host.info,
                        &[k("ogg"), k("pageheader"), Key::Int(seqno)],
                        page_v.clone(),
                    );
                    vorbis_comment_page += 1;

                    let unused = php_slice_from(&commentdata, commentdataoffset).to_vec();
                    commentdata.truncate(commentdataoffset);
                    let hdr_len = 27 + psegs;
                    commentdata.resize(commentdata.len() + hdr_len, 0u8);
                    commentdataoffset += hdr_len;
                    commentdata.extend_from_slice(&unused);

                    let vcp = get_path(&h.host.info, &["ogg", "pageheader"])
                        .and_then(|v| match v {
                            Value::Array(a) => a.get(&Key::Int(vorbis_comment_page)).cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Array(PhpArray::new()));
                    let read_len = gmod::ogg_page_segment_length(&vcp, &Value::Int(1))?.to_int();
                    let extra = h.fread(read_len)?;
                    commentdata.extend_from_slice(&extra);
                }
            }

            let size = le_int(php_slice(&commentdata, commentdataoffset, 4));
            h.host
                .info
                .insert(k("avdataoffset"), Value::Int(dataoffset + size + 4));
            commentdataoffset += 4;

            let mut abort_all = false;
            while ((commentdata.len() as i64) - (commentdataoffset as i64)) < size {
                let avend = info_i64(&h.host.info, "avdataend");
                if size > avend || size < 0 {
                    let w = format!(
                        "Invalid Ogg comment size (comment #{i}, claims to be {} bytes) - aborting reading comments",
                        php_number_format_int(size)
                    );
                    h.warning(w.as_bytes());
                    abort_all = true;
                    break;
                }
                vorbis_comment_page += 1;
                let page_v = self.parse_ogg_page_header(h)?;
                if let Value::Array(ref pa) = page_v {
                    let seqno = pa.get(&k("page_seqno")).map(Value::to_int).unwrap_or(0);
                    let psegs =
                        pa.get(&k("page_segments")).map(Value::to_int).unwrap_or(0) as usize;
                    set_path(
                        &mut h.host.info,
                        &[k("ogg"), k("pageheader"), Key::Int(seqno)],
                        page_v.clone(),
                    );

                    let unused = php_slice_from(&commentdata, commentdataoffset).to_vec();
                    commentdata.truncate(commentdataoffset);
                    let hdr_len = 27 + psegs;
                    commentdata.resize(commentdata.len() + hdr_len, 0u8);
                    commentdataoffset += hdr_len;
                    commentdata.extend_from_slice(&unused);

                    let vcp =
                        get_path(&h.host.info, &["ogg", "pageheader"]).and_then(|v| match v {
                            Value::Array(a) => a.get(&Key::Int(vorbis_comment_page)).cloned(),
                            _ => None,
                        });
                    let Some(vcp_val) = vcp else {
                        let w = format!(
                            "undefined Vorbis Comment page \"{vorbis_comment_page}\" at offset {}",
                            h.ftell()?
                        );
                        h.warning(w.as_bytes());
                        break;
                    };
                    let read_len =
                        gmod::ogg_page_segment_length(&vcp_val, &Value::Int(1))?.to_int();
                    if read_len <= 0 {
                        let w = format!(
                            "invalid length Vorbis Comment page \"{vorbis_comment_page}\" at offset {}",
                            h.ftell()?
                        );
                        h.warning(w.as_bytes());
                        break;
                    }
                    let extra = h.fread(read_len)?;
                    commentdata.extend_from_slice(&extra);
                } else {
                    let w = format!("failed to ParseOggPageHeader() at offset {}", h.ftell()?);
                    h.warning(w.as_bytes());
                    break;
                }
            }
            if abort_all {
                let mut entry = PhpArray::new();
                entry.insert(k("dataoffset"), Value::Int(dataoffset));
                entry.insert(k("size"), Value::Int(size));
                comments_raw.insert(Key::Int(i), Value::Array(entry));
                break;
            }

            let entry_offset = commentdataoffset as i64;
            let commentstring =
                php_slice(&commentdata, commentdataoffset, size.max(0) as usize).to_vec();
            commentdataoffset += size.max(0) as usize;

            if !php_truthy(&Value::String(commentstring.clone())) {
                let w = format!("Blank Ogg comment [{i}]");
                h.warning(w.as_bytes());
            } else if let Some(eq_pos) = commentstring.iter().position(|&b| b == b'=') {
                let raw_key = &commentstring[..eq_pos];
                let raw_val = &commentstring[eq_pos + 1..];
                let key_upper = raw_key.to_ascii_uppercase();
                if key_upper.as_slice() == b"METADATA_BLOCK_PICTURE" {
                    let decoded = php_base64_decode(raw_val);
                    h.with_child(None, Some(&decoded), |child| {
                        GetId3Flac.parse_picture(child)
                    })?;
                    if let Some(pic0) =
                        get_path(&h.host.info, &["flac", "PICTURE"]).and_then(|v| match v {
                            Value::Array(a) => a.get(&Key::Int(0)).cloned(),
                            _ => None,
                        })
                    {
                        push_path(
                            &mut h.host.info,
                            &[k("ogg"), k("comments"), k("picture")],
                            pic0,
                        );
                    }
                } else if key_upper.as_slice() == b"COVERART" {
                    let data = php_base64_decode(raw_val);
                    h.notice(b"Found deprecated COVERART tag, it should be replaced in honor of METADATA_BLOCK_PICTURE structure");
                    let imageinfo = gextra::get_data_image_size(&data);
                    let mime_opt = match &imageinfo {
                        Value::Array(a) => a
                            .get(&k("mime"))
                            .cloned()
                            .filter(|v| !matches!(v, Value::Null)),
                        _ => None,
                    };
                    let Some(mime_v) = mime_opt else {
                        h.warning(b"COVERART vorbiscomment tag contains invalid image");
                        // PHP `continue;` skips `unset($ThisFileInfo_ogg_comments_raw[$i])`!
                        let mut entry = PhpArray::new();
                        entry.insert(k("dataoffset"), Value::Int(dataoffset));
                        entry.insert(k("size"), Value::Int(size));
                        entry.insert(k("offset"), Value::Int(entry_offset));
                        entry.insert(k("key"), Value::String(key_upper));
                        entry.insert(k("value"), Value::String(raw_val.to_vec()));
                        comments_raw.insert(Key::Int(i), Value::Array(entry));
                        continue;
                    };
                    let (height_v, width_v) = match &imageinfo {
                        Value::Array(a) => (
                            a.get(&k("height")).cloned().unwrap_or(Value::Null),
                            a.get(&k("width")).cloned().unwrap_or(Value::Null),
                        ),
                        _ => (Value::Null, Value::Null),
                    };
                    let data_len = data.len() as i64;
                    let mime_bytes = mime_v.to_string_bytes();
                    let saved = h.with_child(None, Some(&data), |child| {
                        child.save_attachment(b"coverart", 0, data_len, Some(&mime_bytes))
                    })?;
                    let mut pic = PhpArray::new();
                    pic.insert(k("image_mime"), mime_v);
                    pic.insert(k("datalength"), Value::Int(data_len));
                    pic.insert(k("picturetype"), ss("cover art"));
                    pic.insert(k("image_height"), height_v);
                    pic.insert(k("image_width"), width_v);
                    pic.insert(k("data"), saved);
                    push_path(
                        &mut h.host.info,
                        &[k("ogg"), k("comments"), k("picture")],
                        Value::Array(pic),
                    );
                } else {
                    let key_lower = key_upper.to_ascii_lowercase();
                    push_path(
                        &mut h.host.info,
                        &[k("ogg"), k("comments"), Key::from_bytes(key_lower)],
                        Value::String(raw_val.to_vec()),
                    );
                }
            } else {
                let w = format!(
                    "[known problem with CDex >= v1.40, < v1.50b7] Invalid Ogg comment name/value pair [{i}]: {}",
                    String::from_utf8_lossy(&commentstring)
                );
                h.warning(w.as_bytes());
            }
        }
        if !comments_raw.is_empty() {
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("comments_raw")],
                Value::Array(comments_raw),
            );
        } else {
            // PHP assigns &$info['ogg']['comments_raw'] which creates an empty array key on $info['ogg']!
            set_path(
                &mut h.host.info,
                &[k("ogg"), k("comments_raw")],
                Value::Array(PhpArray::new()),
            );
        }

        // Replay Gain Adjustment
        if let Some(Value::Array(comments)) = get_path(&h.host.info, &["ogg", "comments"]).cloned()
        {
            let mut to_remove: Vec<Key> = Vec::new();
            for (idx, val) in comments.iter() {
                let idx_bytes = match idx {
                    Key::String(s) => s.as_slice(),
                    Key::Int(_) => continue,
                };
                let first_f = match val {
                    Value::Array(a) => a.get(&Key::Int(0)).map(Value::to_float).unwrap_or(0.0),
                    _ => 0.0,
                };
                match idx_bytes {
                    b"rg_audiophile" | b"replaygain_album_gain" => {
                        set_path(
                            &mut h.host.info,
                            &[k("replay_gain"), k("album"), k("adjustment")],
                            Value::Float(first_f),
                        );
                        to_remove.push(idx.clone());
                    }
                    b"rg_radio" | b"replaygain_track_gain" => {
                        set_path(
                            &mut h.host.info,
                            &[k("replay_gain"), k("track"), k("adjustment")],
                            Value::Float(first_f),
                        );
                        to_remove.push(idx.clone());
                    }
                    b"replaygain_album_peak" => {
                        set_path(
                            &mut h.host.info,
                            &[k("replay_gain"), k("album"), k("peak")],
                            Value::Float(first_f),
                        );
                        to_remove.push(idx.clone());
                    }
                    b"rg_peak" | b"replaygain_track_peak" => {
                        set_path(
                            &mut h.host.info,
                            &[k("replay_gain"), k("track"), k("peak")],
                            Value::Float(first_f),
                        );
                        to_remove.push(idx.clone());
                    }
                    b"replaygain_reference_loudness" => {
                        set_path(
                            &mut h.host.info,
                            &[k("replay_gain"), k("reference_volume")],
                            Value::Float(first_f),
                        );
                        to_remove.push(idx.clone());
                    }
                    _ => {}
                }
            }
            for rk in to_remove {
                unset_path(&mut h.host.info, &[k("ogg"), k("comments"), rk]);
            }
        }

        h.fseek(original_offset, SEEK_SET)?;
        Ok(true)
    }
}

// ============================================================================
// getid3_flv (wp-includes/ID3/module.audio-video.flv.php)
// ============================================================================

const FLV_TAG_AUDIO: i64 = 8;
const FLV_TAG_VIDEO: i64 = 9;
const FLV_TAG_META: i64 = 18;

const FLV_VIDEO_H263: i64 = 2;
const FLV_VIDEO_VP6FLV_ALPHA: i64 = 5;
const FLV_VIDEO_H264: i64 = 7;

const H264_AVC_SEQUENCE_HEADER: i64 = 0;

/// `getid3_flv` (`wp-includes/ID3/module.audio-video.flv.php`).
#[derive(Debug, Clone)]
pub struct GetId3Flv {
    pub max_frames: i64,
}

impl Default for GetId3Flv {
    fn default() -> Self {
        Self {
            max_frames: 100_000,
        }
    }
}

impl GetId3Flv {
    pub const MAGIC: &'static [u8; 3] = b"FLV";

    /// `getid3_flv::Analyze()`
    pub fn analyze(&self, h: &mut GetId3Handler) -> R<bool> {
        let avdataoffset = info_i64(&h.host.info, "avdataoffset");
        let avdataend = info_i64(&h.host.info, "avdataend");
        h.fseek(avdataoffset, SEEK_SET)?;
        let flv_header = h.fread(5)?;

        h.host.info.insert(k("fileformat"), ss("flv"));
        let sig = php_slice(&flv_header, 0, 3).to_vec();
        let ver = be_int(php_slice(&flv_header, 3, 1));
        let type_flags = be_int(php_slice(&flv_header, 4, 1));
        set_path(
            &mut h.host.info,
            &[k("flv"), k("header"), k("signature")],
            Value::String(sig.clone()),
        );
        set_path(
            &mut h.host.info,
            &[k("flv"), k("header"), k("version")],
            Value::Int(ver),
        );

        if sig.as_slice() != Self::MAGIC {
            let exp = glib::print_hex_bytes(
                &sv(Self::MAGIC),
                &Value::Bool(true),
                &Value::Bool(true),
                &Value::Bool(true),
            )?;
            let fnd = glib::print_hex_bytes(
                &Value::String(sig),
                &Value::Bool(true),
                &Value::Bool(true),
                &Value::Bool(true),
            )?;
            let msg = format!(
                "Expecting \"{}\" at offset {avdataoffset}, found \"{}\"",
                String::from_utf8_lossy(&exp),
                String::from_utf8_lossy(&fnd)
            );
            h.error(msg.as_bytes());
            h.host.info.remove(&k("flv"));
            h.host.info.remove(&k("fileformat"));
            return Ok(false);
        }

        let has_audio = (type_flags & 0x04) != 0;
        let has_video = (type_flags & 0x01) != 0;
        set_path(
            &mut h.host.info,
            &[k("flv"), k("header"), k("hasAudio")],
            Value::Bool(has_audio),
        );
        set_path(
            &mut h.host.info,
            &[k("flv"), k("header"), k("hasVideo")],
            Value::Bool(has_video),
        );

        let frame_size_data_len = be_int(&h.fread(4)?);
        let flv_header_frame_len = 9i64;
        if frame_size_data_len > flv_header_frame_len {
            h.fseek(frame_size_data_len - flv_header_frame_len, SEEK_CUR)?;
        }

        let mut duration = 0i64;
        let mut found_video = false;
        let mut found_audio = false;
        let mut found_meta = false;
        let mut found_valid_meta_playtime = false;
        let mut tag_parse_count = 0i64;
        let mut fc_total = 0i64;
        let mut fc_audio = 0i64;
        let mut fc_video = 0i64;

        {
            let fc = ensure_subarray(ensure_subarray(&mut h.host.info, k("flv")), k("framecount"));
            fc.insert(k("total"), Value::Int(0));
            fc.insert(k("audio"), Value::Int(0));
            fc.insert(k("video"), Value::Int(0));
        }

        while h.ftell()? + 16 < avdataend {
            let cur_count = tag_parse_count;
            tag_parse_count += 1;
            if !(cur_count <= self.max_frames || !found_valid_meta_playtime) {
                break;
            }
            let tag_header = h.fread(16)?;
            let _prev_tag_len = be_int(php_slice(&tag_header, 0, 4));
            let tag_type = be_int(php_slice(&tag_header, 4, 1));
            let data_length = be_int(php_slice(&tag_header, 5, 3));
            let timestamp = be_int(php_slice(&tag_header, 8, 3));
            let last_header_byte = be_int(php_slice(&tag_header, 15, 1));
            let next_offset = h.ftell()? - 1 + data_length;
            if timestamp > duration {
                duration = timestamp;
            }

            fc_total += 1;
            match tag_type {
                FLV_TAG_AUDIO => {
                    fc_audio += 1;
                    if !found_audio {
                        found_audio = true;
                        set_path(
                            &mut h.host.info,
                            &[k("flv"), k("audio"), k("audioFormat")],
                            Value::Int((last_header_byte >> 4) & 0x0F),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("flv"), k("audio"), k("audioRate")],
                            Value::Int((last_header_byte >> 2) & 0x03),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("flv"), k("audio"), k("audioSampleSize")],
                            Value::Int((last_header_byte >> 1) & 0x01),
                        );
                        set_path(
                            &mut h.host.info,
                            &[k("flv"), k("audio"), k("audioType")],
                            Value::Int(last_header_byte & 0x01),
                        );
                    }
                }
                FLV_TAG_VIDEO => {
                    fc_video += 1;
                    if !found_video {
                        found_video = true;
                        let video_codec = last_header_byte & 0x07;
                        set_path(
                            &mut h.host.info,
                            &[k("flv"), k("video"), k("videoCodec")],
                            Value::Int(video_codec),
                        );
                        let flv_video_header = h.fread(11)?;

                        if video_codec == FLV_VIDEO_H264 {
                            let avc_pkt_type = be_int(php_slice(&flv_video_header, 0, 1));
                            if avc_pkt_type == H264_AVC_SEQUENCE_HEADER {
                                let num_sps = be_int(php_slice(&flv_video_header, 8, 1));
                                if (num_sps & 0x1F) != 0 {
                                    let sps_size = le_int(php_slice(&flv_video_header, 9, 2));
                                    let sps = h.fread(sps_size)?;
                                    if sps.len() as i64 == sps_size {
                                        let mut sps_reader = AvcReader::new(sps);
                                        sps_reader.read_data();
                                        set_path(
                                            &mut h.host.info,
                                            &[k("video"), k("resolution_x")],
                                            sps_reader.width,
                                        );
                                        set_path(
                                            &mut h.host.info,
                                            &[k("video"), k("resolution_y")],
                                            sps_reader.height,
                                        );
                                    }
                                }
                            }
                        } else if video_codec == FLV_VIDEO_H263 {
                            let pic_size_type =
                                (be_int(php_slice(&flv_video_header, 3, 2)) >> 7) & 0x0007;
                            set_path(
                                &mut h.host.info,
                                &[k("flv"), k("header"), k("videoSizeType")],
                                Value::Int(pic_size_type),
                            );
                            let (rx, ry) = match pic_size_type {
                                0 => {
                                    let x =
                                        (be_int(php_slice(&flv_video_header, 4, 2)) >> 7) & 0xFF;
                                    let y =
                                        (be_int(php_slice(&flv_video_header, 5, 2)) >> 7) & 0xFF;
                                    (x, y)
                                }
                                1 => {
                                    let x =
                                        (be_int(php_slice(&flv_video_header, 4, 3)) >> 7) & 0xFFFF;
                                    let y =
                                        (be_int(php_slice(&flv_video_header, 6, 3)) >> 7) & 0xFFFF;
                                    (x, y)
                                }
                                2 => (352, 288),
                                3 => (176, 144),
                                4 => (128, 96),
                                5 => (320, 240),
                                6 => (160, 120),
                                _ => (0, 0),
                            };
                            set_path(
                                &mut h.host.info,
                                &[k("video"), k("resolution_x")],
                                Value::Int(rx),
                            );
                            set_path(
                                &mut h.host.info,
                                &[k("video"), k("resolution_y")],
                                Value::Int(ry),
                            );
                        } else if video_codec == FLV_VIDEO_VP6FLV_ALPHA
                            && get_path(&h.host.info, &["video", "resolution_x"])
                                .is_none_or(|v| matches!(v, Value::Null))
                        {
                            let x = (be_int(php_slice(&flv_video_header, 6, 2)) & 0xFF) << 3;
                            let y = (be_int(php_slice(&flv_video_header, 7, 2)) & 0xFF) << 3;
                            set_path(
                                &mut h.host.info,
                                &[k("video"), k("resolution_x")],
                                Value::Int(x),
                            );
                            set_path(
                                &mut h.host.info,
                                &[k("video"), k("resolution_y")],
                                Value::Int(y),
                            );
                        }
                        if let (Some(rx), Some(ry)) = (
                            get_path(&h.host.info, &["video", "resolution_x"]).cloned(),
                            get_path(&h.host.info, &["video", "resolution_y"]).cloned(),
                        ) && php_truthy(&rx)
                            && php_truthy(&ry)
                        {
                            let par = php_div(&rx, &ry);
                            set_path(
                                &mut h.host.info,
                                &[k("video"), k("pixel_aspect_ratio")],
                                par,
                            );
                        }
                    }
                }
                FLV_TAG_META if !found_meta => {
                    found_meta = true;
                    h.fseek(-1, SEEK_CUR)?;
                    let datachunk = h.fread(data_length)?;
                    let stream = AmfStream::new(datachunk);
                    let mut reader = AmfReader::new(stream);
                    let event_name = reader.read_data()?;
                    let event_data = reader.read_data()?;
                    let ev_key = Key::from_bytes(event_name.to_string_bytes());
                    set_path(&mut h.host.info, &[k("flv"), k("meta"), ev_key], event_data);

                    let copykeys = [
                        ("framerate", "frame_rate"),
                        ("width", "resolution_x"),
                        ("height", "resolution_y"),
                        ("audiodatarate", "bitrate"),
                        ("videodatarate", "bitrate"),
                    ];
                    for (src, dst) in copykeys {
                        if let Some(val) =
                            get_path(&h.host.info, &["flv", "meta", "onMetaData", src]).cloned()
                            && !matches!(val, Value::Null)
                        {
                            match src {
                                "width" | "height" => {
                                    let v = php_round_half_away(val.to_float()) as i64;
                                    set_path(
                                        &mut h.host.info,
                                        &[k("video"), k(dst)],
                                        Value::Int(v),
                                    );
                                }
                                "audiodatarate" => {
                                    let r = php_round_half_away(val.to_float() * 1000.0);
                                    let v = glib::cast_as_int(&Value::Float(r));
                                    set_path(&mut h.host.info, &[k("audio"), k(dst)], v);
                                }
                                _ => {
                                    set_path(&mut h.host.info, &[k("video"), k(dst)], val);
                                }
                            }
                        }
                    }
                    if get_path(&h.host.info, &["flv", "meta", "onMetaData", "duration"])
                        .is_some_and(php_truthy)
                    {
                        found_valid_meta_playtime = true;
                    }
                }
                _ => {}
            }
            h.fseek(next_offset, SEEK_SET)?;
        }

        set_path(
            &mut h.host.info,
            &[k("flv"), k("framecount"), k("total")],
            Value::Int(fc_total),
        );
        set_path(
            &mut h.host.info,
            &[k("flv"), k("framecount"), k("audio")],
            Value::Int(fc_audio),
        );
        set_path(
            &mut h.host.info,
            &[k("flv"), k("framecount"), k("video")],
            Value::Int(fc_video),
        );

        let pt = php_div(&Value::Int(duration), &Value::Int(1000));
        h.host.info.insert(k("playtime_seconds"), pt.clone());
        if pt.to_float() > 0.0 {
            let br = php_div(&Value::Int((avdataend - avdataoffset) * 8), &pt);
            h.host.info.insert(k("bitrate"), br);
        }

        if has_audio {
            let af = get_path(&h.host.info, &["flv", "audio", "audioFormat"])
                .cloned()
                .unwrap_or(Value::Null);
            let ar = get_path(&h.host.info, &["flv", "audio", "audioRate"])
                .cloned()
                .unwrap_or(Value::Null);
            let asz = get_path(&h.host.info, &["flv", "audio", "audioSampleSize"])
                .cloned()
                .unwrap_or(Value::Null);
            let at = get_path(&h.host.info, &["flv", "audio", "audioType"])
                .map(Value::to_int)
                .unwrap_or(0);
            set_path(
                &mut h.host.info,
                &[k("audio"), k("codec")],
                gmod::flv_audio_format_lookup(&af)?,
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("sample_rate")],
                gmod::flv_audio_rate_lookup(&ar)?,
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("bits_per_sample")],
                gmod::flv_audio_bit_depth_lookup(&asz)?,
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("channels")],
                Value::Int(at + 1),
            );
            set_path(
                &mut h.host.info,
                &[k("audio"), k("lossless")],
                Value::Bool(!php_truthy(&af)),
            );
            set_path(&mut h.host.info, &[k("audio"), k("dataformat")], ss("flv"));
        }
        if has_video {
            let vc = get_path(&h.host.info, &["flv", "video", "videoCodec"])
                .cloned()
                .unwrap_or(Value::Null);
            set_path(
                &mut h.host.info,
                &[k("video"), k("codec")],
                gmod::flv_video_codec_lookup(&vc)?,
            );
            set_path(&mut h.host.info, &[k("video"), k("dataformat")], ss("flv"));
            set_path(
                &mut h.host.info,
                &[k("video"), k("lossless")],
                Value::Bool(false),
            );
        }

        if let Some(dur) =
            get_path(&h.host.info, &["flv", "meta", "onMetaData", "duration"]).cloned()
            && php_truthy(&dur)
        {
            h.host.info.insert(k("playtime_seconds"), dur.clone());
            let br = php_div(&Value::Int((avdataend - avdataoffset) * 8), &dur);
            h.host.info.insert(k("bitrate"), br);
        }
        if let Some(acid) =
            get_path(&h.host.info, &["flv", "meta", "onMetaData", "audiocodecid"]).cloned()
            && !matches!(acid, Value::Null)
        {
            set_path(
                &mut h.host.info,
                &[k("audio"), k("codec")],
                gmod::flv_audio_format_lookup(&Value::Int(acid.to_int()))?,
            );
        }
        if let Some(vcid) =
            get_path(&h.host.info, &["flv", "meta", "onMetaData", "videocodecid"]).cloned()
            && !matches!(vcid, Value::Null)
        {
            set_path(
                &mut h.host.info,
                &[k("video"), k("codec")],
                gmod::flv_video_codec_lookup(&Value::Int(vcid.to_int()))?,
            );
        }

        let _ = push_array;
        Ok(true)
    }
}
