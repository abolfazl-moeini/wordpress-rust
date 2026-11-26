//! Pure static helpers of the getID3 modules (wp-includes/ID3/module.*.php):
//! the AC-3, DTS, FLAC, Ogg, FLV and ID3v1 lookups. The lookup tables are data
//! (`getid3_tables`); the code around them is ported by hand with PHP's
//! weak-typing rules for the arguments.
use crate::getid3_lib::{self as lib, Thrown};
use crate::getid3_tables::{self as tables, K, T};
use std::cmp::Ordering;
use wprs_php::{Key, PhpArray, Value};

type R<T> = Result<T, Thrown>;

fn t_to_value(t: &T) -> Value {
    match t {
        T::I(i) => Value::Int(*i),
        T::F(f) => Value::Float(*f),
        T::B(b) => Value::Bool(*b),
        T::N => Value::Null,
        T::S(s) => Value::String(s.to_vec()),
        T::A(items) => {
            let mut out = PhpArray::new();
            for (k, v) in items.iter() {
                out.insert(k_to_key(k), t_to_value(v));
            }
            Value::Array(out)
        }
    }
}

fn k_to_key(k: &K) -> Key {
    match k {
        K::I(i) => Key::Int(*i),
        K::S(s) => Key::String(s.to_vec()),
    }
}

fn key_value(k: &K) -> Value {
    match k {
        K::I(i) => Value::Int(*i),
        K::S(s) => Value::String(s.to_vec()),
    }
}

/// A PHP array offset: `$array[ $value ]`.
fn offset(value: &Value) -> R<Key> {
    Ok(match value {
        Value::Int(i) => Key::Int(*i),
        Value::String(s) => Key::from_bytes(s.clone()),
        Value::Bool(b) => Key::Int(i64::from(*b)),
        Value::Float(f) => Key::Int(*f as i64),
        Value::Null => Key::String(Vec::new()),
        _ => {
            return Err(Thrown {
                class: "TypeError",
                message: "Cannot access offset of type array in isset or empty".into(),
            });
        }
    })
}

fn find<'a>(table: &'a [(K, T)], key: &Key) -> Option<&'a T> {
    table
        .iter()
        .find(|(k, _)| match (k, key) {
            (K::I(a), Key::Int(b)) => a == b,
            (K::S(a), Key::String(b)) => *a == b.as_slice(),
            _ => false,
        })
        .map(|(_, v)| v)
}

/// `isset( $table[ $key ] ) ? $table[ $key ] : $default`.
fn lookup(table: &'static [(K, T)], key: &Value, default: Value) -> R<Value> {
    Ok(match find(table, &offset(key)?) {
        Some(t) => t_to_value(t),
        None => default,
    })
}

fn no() -> Value {
    Value::Bool(false)
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

/// PHP 8 `$value <=> $n` for an int `$n`.
fn compare_int(value: &Value, n: i64) -> Ordering {
    let float_cmp = |f: f64| f.partial_cmp(&(n as f64)).unwrap_or(Ordering::Greater);
    match value {
        Value::Int(i) => i.cmp(&n),
        Value::Float(f) => float_cmp(*f),
        Value::Bool(b) => (*b).cmp(&(n != 0)),
        Value::Null => false.cmp(&(n != 0)),
        Value::String(s) => match value.numeric_value() {
            Some(Value::Int(i)) => i.cmp(&n),
            Some(Value::Float(f)) => float_cmp(f),
            _ => s.as_slice().cmp(n.to_string().as_bytes()),
        },
        _ => Ordering::Greater,
    }
}

// ---- AC-3 (module.audio.ac3.php) ----

pub fn ac3_sample_rate_code_lookup(fscod: &Value) -> R<Value> {
    lookup(tables::AC3_SAMPLE_RATE_CODE, fscod, no())
}

pub fn ac3_sample_rate_code_lookup2(fscod2: &Value) -> R<Value> {
    lookup(tables::AC3_SAMPLE_RATE_CODE2, fscod2, no())
}

pub fn ac3_service_type_lookup(bsmod: &Value, acmod: &Value) -> R<Value> {
    let first = offset(bsmod).map_err(|mut e| {
        e.message = "Cannot access offset of type array on array".into();
        e
    })?;
    let inner = match find(tables::AC3_SERVICE_TYPE, &first) {
        Some(T::A(items)) => *items,
        _ => return Ok(no()),
    };
    lookup(inner, acmod, no())
}

pub fn ac3_audio_coding_mode_lookup(acmod: &Value) -> R<Value> {
    lookup(tables::AC3_AUDIO_CODING_MODE, acmod, no())
}

pub fn ac3_center_mix_level_lookup(cmixlev: &Value) -> R<Value> {
    lookup(tables::AC3_CENTER_MIX, cmixlev, no())
}

pub fn ac3_surround_mix_level_lookup(surmixlev: &Value) -> R<Value> {
    lookup(tables::AC3_SURROUND_MIX, surmixlev, no())
}

pub fn ac3_dolby_surround_mode_lookup(dsurmod: &Value) -> R<Value> {
    lookup(tables::AC3_DOLBY_SURROUND, dsurmod, no())
}

/// `$value & $int`'s operand check: a string must be numeric or start with a number.
fn bitand_operand(value: &Value) -> R<i64> {
    if let Value::String(s) = value {
        let t: Vec<u8> = s
            .iter()
            .copied()
            .skip_while(u8::is_ascii_whitespace)
            .collect();
        let rest = if matches!(t.first(), Some(b'+' | b'-')) {
            &t[1..]
        } else {
            &t[..]
        };
        let digits = rest
            .first()
            .is_some_and(|b| b.is_ascii_digit() || *b == b'.');
        if value.numeric_value().is_none() && !digits {
            return Err(Thrown {
                class: "TypeError",
                message: "Unsupported operand types: string & int".into(),
            });
        }
    }
    if let Value::Array(_) = value {
        return Err(Thrown {
            class: "TypeError",
            message: "Unsupported operand types: array & int".into(),
        });
    }
    Ok(value.to_int())
}

pub fn ac3_channels_enabled_lookup(acmod: &Value, lfeon: &Value) -> R<Value> {
    let loosely = |n: i64| acmod.loose_eq(&Value::Int(n));
    let mut out = PhpArray::new();
    let mut put = |name: &str, v: Value| out.insert(Key::String(name.as_bytes().to_vec()), v);
    put("ch1", Value::Bool(loosely(0)));
    put("ch2", Value::Bool(loosely(0)));
    put(
        "left",
        Value::Bool(compare_int(acmod, 1) == Ordering::Greater),
    );
    put(
        "right",
        Value::Bool(compare_int(acmod, 1) == Ordering::Greater),
    );
    let center = bitand_operand(acmod)? & 1 != 0;
    put("center", Value::Bool(center));
    let (mut mono, mut left, mut right) = (false, false, false);
    if loosely(4) || loosely(5) {
        mono = true;
    } else if loosely(6) || loosely(7) {
        left = true;
        right = true;
    }
    put("surround_mono", Value::Bool(mono));
    put("surround_left", Value::Bool(left));
    put("surround_right", Value::Bool(right));
    put("lfe", lfeon.clone());
    Ok(Value::Array(out))
}

pub fn ac3_heavy_compression(compre: &Value) -> R<Value> {
    let compre = compre.to_int();
    let four = (compre & 0xF0) >> 4;
    let low3 = four & 7;
    let log_gain = if four & 8 != 0 { -8 + low3 } else { low3 };
    let db = lib::rgad_amplitude2db(&Value::Int(2))?.to_float();
    let log_gain = (log_gain + 1) as f64 * db;
    let lin_gain = (16 + (compre & 0x0F)) as f64 / 32.0;
    Ok(Value::Float(log_gain - lin_gain))
}

pub fn ac3_room_type_lookup(roomtyp: &Value) -> R<Value> {
    lookup(tables::AC3_ROOM_TYPE, roomtyp, no())
}

pub fn ac3_frame_size_lookup(frmsizecod: &Value, fscod: &Value) -> R<Value> {
    let code = frmsizecod.to_int();
    let padding = code & 1 != 0;
    let framesizeid = (code & 0x3E) >> 1;
    let padding_bytes = if fscod.loose_eq(&Value::Int(1)) && padding {
        2
    } else {
        0
    };
    let inner = match find(tables::AC3_FRAME_SIZE, &Key::Int(framesizeid)) {
        Some(T::A(items)) => *items,
        _ => return Ok(no()),
    };
    Ok(match find(inner, &offset(fscod)?) {
        Some(T::I(i)) => Value::Int(i + padding_bytes),
        _ => no(),
    })
}

pub fn ac3_bitrate_lookup(frmsizecod: &Value) -> R<Value> {
    let framesizeid = (frmsizecod.to_int() & 0x3E) >> 1;
    lookup(tables::AC3_BITRATE, &Value::Int(framesizeid), no())
}

pub fn ac3_blocks_per_sync_frame(numblkscod: &Value) -> R<Value> {
    lookup(tables::AC3_BLOCKS_PER_SYNC, numblkscod, no())
}

// ---- DTS (module.audio.dts.php) ----

pub fn dts_bitrate_lookup(index: &Value) -> R<Value> {
    lookup(tables::DTS_BITRATE, index, no())
}

pub fn dts_sample_rate_lookup(index: &Value) -> R<Value> {
    lookup(tables::DTS_SAMPLE_RATE, index, no())
}

pub fn dts_bit_per_sample_lookup(index: &Value) -> R<Value> {
    lookup(tables::DTS_BITS_PER_SAMPLE, index, no())
}

pub fn dts_num_channels_lookup(index: &Value) -> Value {
    let hit = |n: i64| index.loose_eq(&Value::Int(n));
    for (cases, channels) in [
        (&[0][..], 1),
        (&[1, 2, 3, 4][..], 2),
        (&[5, 6][..], 3),
        (&[7, 8][..], 4),
        (&[9][..], 5),
        (&[10, 11, 12][..], 6),
        (&[13][..], 7),
        (&[14, 15][..], 8),
    ] {
        if cases.iter().any(|n| hit(*n)) {
            return Value::Int(channels);
        }
    }
    no()
}

pub fn dts_channel_arrangement_lookup(index: &Value) -> R<Value> {
    lookup(tables::DTS_CHANNEL_ARRANGEMENT, index, text("user-defined"))
}

fn php_sub(a: i64, b: &Value) -> R<Value> {
    let b = match b {
        Value::Array(_) | Value::Object { .. } => {
            return Err(Thrown {
                class: "TypeError",
                message: "Unsupported operand types: int - array".into(),
            });
        }
        other => other.to_number(),
    };
    Ok(match b {
        Value::Int(i) => match a.checked_sub(i) {
            Some(r) => Value::Int(r),
            None => Value::Float(a as f64 - i as f64),
        },
        other => Value::Float(a as f64 - other.to_float()),
    })
}

pub fn dts_dialog_normalization(index: &Value, version: &Value) -> R<Value> {
    if version.loose_eq(&Value::Int(7)) {
        return php_sub(0, index);
    }
    if version.loose_eq(&Value::Int(6)) {
        return php_sub(-16, index);
    }
    Ok(no())
}

// ---- FLAC (module.audio.flac.php) ----

pub fn flac_meta_block_type_lookup(blocktype: &Value) -> R<Value> {
    lookup(tables::FLAC_META_BLOCK_TYPE, blocktype, text("reserved"))
}

pub fn flac_application_id_lookup(applicationid: &Value) -> R<Value> {
    lookup(tables::FLAC_APPLICATION_ID, applicationid, text("reserved"))
}

pub fn flac_picture_type_lookup(type_id: &Value) -> R<Value> {
    lookup(tables::FLAC_PICTURE_TYPE, type_id, text("reserved"))
}

// ---- Ogg (module.audio.ogg.php) ----

pub fn ogg_speex_band_mode_lookup(mode: &Value) -> R<Value> {
    lookup(tables::OGG_SPEEX_BAND_MODE, mode, Value::Null)
}

pub fn ogg_theora_color_space(id: &Value) -> R<Value> {
    lookup(tables::OGG_THEORA_COLOR_SPACE, id, Value::Null)
}

pub fn ogg_theora_pixel_format(id: &Value) -> R<Value> {
    lookup(tables::OGG_THEORA_PIXEL_FORMAT, id, Value::Null)
}

/// `getid3_ogg::OggPageSegmentLength( $OggInfoArray, $SegmentNumber )`.
pub fn ogg_page_segment_length(info: &Value, segment_number: &Value) -> R<Value> {
    let count = segment_number.to_int();
    let table = match info {
        Value::Array(a) => a.get_bytes(b"segment_table").cloned(),
        _ => None,
    };
    let mut segmentlength = Value::Int(0);
    let mut i = 0;
    while i < count {
        segmentlength = Value::Int(0);
        if let Some(Value::Array(items)) = &table {
            for (_, value) in items.iter() {
                segmentlength = add_values(&segmentlength, value)?;
                if compare_int(value, 255) == Ordering::Less {
                    break;
                }
            }
        }
        i += 1;
    }
    Ok(segmentlength)
}

fn add_values(a: &Value, b: &Value) -> R<Value> {
    let (a, b) = (a.to_number(), b.to_number());
    Ok(match (a, b) {
        (Value::Int(x), Value::Int(y)) => match x.checked_add(y) {
            Some(r) => Value::Int(r),
            None => Value::Float(x as f64 + y as f64),
        },
        (x, y) => Value::Float(x.to_float() + y.to_float()),
    })
}

/// `getid3_ogg::get_quality_from_nominal_bitrate( $nominal_bitrate )`.
pub fn ogg_get_quality_from_nominal_bitrate(nominal: &Value) -> R<Value> {
    let rate = nominal.to_number().to_float() / 1000.0;
    let qval = if rate < 128.0 {
        (rate - 64.0) / 16.0
    } else if rate < 256.0 {
        rate / 32.0
    } else if rate < 320.0 {
        (rate + 256.0) / 64.0
    } else {
        (rate + 1300.0) / 180.0
    };
    Ok(Value::Float(wprs_php::functions::round(qval, 1)))
}

// ---- FLV (module.audio-video.flv.php) ----

pub fn flv_audio_format_lookup(id: &Value) -> R<Value> {
    lookup(tables::FLV_AUDIO_FORMAT, id, no())
}

pub fn flv_audio_rate_lookup(id: &Value) -> R<Value> {
    lookup(tables::FLV_AUDIO_RATE, id, no())
}

pub fn flv_audio_bit_depth_lookup(id: &Value) -> R<Value> {
    lookup(tables::FLV_AUDIO_BIT_DEPTH, id, no())
}

pub fn flv_video_codec_lookup(id: &Value) -> R<Value> {
    lookup(tables::FLV_VIDEO_CODEC, id, no())
}

// ---- ID3v1 (module.tag.id3v1.php) ----

fn php_trim(bytes: &[u8]) -> Vec<u8> {
    let strip = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes.iter().position(|c| !strip(c)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|c| !strip(c))
        .map_or(start, |i| i + 1);
    bytes[start..end].to_vec()
}

fn substr(bytes: &[u8], len: usize) -> &[u8] {
    &bytes[..len.min(bytes.len())]
}

/// `getid3_id3v1::cutfield( $str )`.
pub fn id3v1_cutfield(string: &Value) -> R<Vec<u8>> {
    let bytes = string_arg("strcspn", 1, "string", string)?;
    let cut = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    Ok(php_trim(&bytes[..cut]))
}

/// `getid3_id3v1::ArrayOfGenres( $allowSCMPXextended )`.
pub fn id3v1_array_of_genres(allow_scmpx: &Value) -> Value {
    let table = if allow_scmpx.to_bool() {
        tables::ID3V1_GENRES_SCMPX
    } else {
        tables::ID3V1_GENRES
    };
    t_to_value(&T::A(table))
}

fn genre_table(allow_scmpx: bool) -> &'static [(K, T)] {
    if allow_scmpx {
        tables::ID3V1_GENRES_SCMPX
    } else {
        tables::ID3V1_GENRES
    }
}

/// `getid3_id3v1::LookupGenreName( $genreid, $allowSCMPXextended )`.
pub fn id3v1_lookup_genre_name(genreid: &Value, allow_scmpx: &Value) -> R<Value> {
    let mut id = genreid.clone();
    let is_special = genreid.loose_eq(&text("RX")) || genreid.loose_eq(&text("CR"));
    if !is_special {
        let numeric = matches!(genreid, Value::Int(_) | Value::Float(_))
            || (matches!(genreid, Value::String(_)) && genreid.numeric_value().is_some());
        if !numeric {
            return Ok(no());
        }
        id = Value::Int(genreid.to_int());
    }
    let table = genre_table(allow_scmpx.to_bool());
    Ok(match find(table, &offset(&id)?) {
        Some(t) => t_to_value(t),
        None => no(),
    })
}

fn lower_no_space(value: &[u8]) -> Vec<u8> {
    value
        .iter()
        .filter(|b| **b != b' ')
        .map(u8::to_ascii_lowercase)
        .collect()
}

/// `getid3_id3v1::LookupGenreID( $genre, $allowSCMPXextended )`.
pub fn id3v1_lookup_genre_id(genre: &Value, allow_scmpx: &Value) -> R<Value> {
    if let Value::Array(_) = genre {
        return Err(Thrown {
            class: "TypeError",
            message: "strtolower(): Argument #1 ($string) must be of type string, array given"
                .into(),
        });
    }
    let needle = Value::String(lower_no_space(&genre.to_string_bytes()));
    for (key, value) in genre_table(allow_scmpx.to_bool()).iter() {
        let T::S(name) = value else { continue };
        if Value::String(lower_no_space(name)).loose_eq(&needle) {
            return Ok(key_value(key));
        }
    }
    Ok(no())
}

/// `getid3_id3v1::StandardiseID3v1GenreName( $OriginalGenre )`.
pub fn id3v1_standardise_genre_name(original: &Value) -> R<Value> {
    let id = id3v1_lookup_genre_id(original, &Value::Bool(false))?;
    if !matches!(id, Value::Bool(false)) {
        return id3v1_lookup_genre_name(&id, &Value::Bool(true));
    }
    Ok(original.clone())
}

fn pad(mut bytes: Vec<u8>, len: usize, left: bool) -> Vec<u8> {
    if bytes.len() < len {
        let fill = vec![0u8; len - bytes.len()];
        if left {
            let mut out = fill;
            out.append(&mut bytes);
            return out;
        }
        bytes.extend(fill);
    }
    bytes
}

fn string_arg(builtin: &str, position: usize, name: &str, v: &Value) -> R<Vec<u8>> {
    match v {
        Value::Array(_) => Err(Thrown {
            class: "TypeError",
            message: format!(
                "{builtin}(): Argument #{position} (${name}) must be of type string, array given"
            ),
        }),
        other => Ok(other.to_string_bytes()),
    }
}

/// `getid3_id3v1::GenerateID3v1Tag(...)`.
pub fn id3v1_generate_tag(
    title: &Value,
    artist: &Value,
    album: &Value,
    year: &Value,
    genreid: &Value,
    comment: &Value,
    track: &Value,
) -> R<Vec<u8>> {
    let field = |v: &Value, name: &str, width: usize, left: bool| -> R<Vec<u8>> {
        let bytes = string_arg("substr", 1, "string", v)?;
        let _ = name;
        Ok(pad(php_trim(substr(&bytes, width)), width, left))
    };
    let mut tag = b"TAG".to_vec();
    tag.extend(field(title, "title", 30, false)?);
    tag.extend(field(artist, "artist", 30, false)?);
    tag.extend(field(album, "album", 30, false)?);
    tag.extend(field(year, "year", 4, true)?);
    let track_ok = track.to_bool()
        && compare_int(track, 0) == Ordering::Greater
        && compare_int(track, 255) != Ordering::Greater;
    if track_ok {
        tag.extend(field(comment, "comment", 28, false)?);
        tag.push(0);
        let n = match track {
            Value::String(_) => Value::Int(track.to_int()),
            other => other.clone(),
        };
        tag.push((n.to_int() & 0xff) as u8);
    } else {
        tag.extend(field(comment, "comment", 30, false)?);
    }
    let mut genre = genreid.clone();
    if compare_int(&genre, 0) == Ordering::Less || compare_int(&genre, 147) == Ordering::Greater {
        genre = Value::Int(255);
    }
    match genre {
        Value::String(_) | Value::Int(_) => tag.push((genre.to_int() & 0xff) as u8),
        _ => tag.push(255),
    }
    Ok(tag)
}
