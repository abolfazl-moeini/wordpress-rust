//! wp-admin/includes/media.php::wp_read_audio_metadata over getID3 1.9
//! (wp-includes/ID3) for the one shape this port reads: a constant-bitrate
//! MPEG-1 Layer III stream whose frames all carry the same header, have no
//! padding or CRC, and tile the rest of the file, after an optional ID3v2
//! tag of common text frames (id3v2()). Anything else (other ID3v2 frames,
//! ID3v1/APE/Lyrics tags, Xing/Info/VBRI/LAME headers, free format, other
//! layers or versions, variable frames) refuses; so does the minimal MP4
//! shape read_video_metadata() reads.
use crate::MediaError;

/// One value of the audio metadata array.
#[derive(Clone, Debug, PartialEq)]
pub enum AudioValue {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
}

fn unsupported<T>(what: &str) -> Result<T, MediaError> {
    Err(MediaError::Unsupported(format!(
        "getID3 analysis of {what}"
    )))
}

/// MPEG-1 Layer III bitrates (kbps) by index; 0 is free format.
const BITRATES: [i64; 15] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
/// MPEG-1 sample rates by index.
const SAMPLE_RATES: [i64; 3] = [44100, 48000, 32000];

/// The decoded header of the stream's frames.
struct Frame {
    bitrate: i64,
    sample_rate: i64,
    channels: i64,
    channelmode: &'static str,
    length: usize,
}

/// Whether `data` starts like the frames read_audio_metadata accepts, for
/// fileinfo's "MPEG ADTS, layer III, v1" (audio/mpeg).
pub fn is_mpeg1_layer3(data: &[u8]) -> bool {
    data.len() >= 4 && data[0] == 0xff && data[1] == 0xfb
}

fn frame(header: &[u8]) -> Result<Frame, MediaError> {
    if !is_mpeg1_layer3(header) {
        return unsupported("streams other than MPEG-1 Layer III without CRC");
    }
    let bitrate_index = usize::from(header[2] >> 4);
    let rate_index = usize::from((header[2] >> 2) & 0x03);
    let padding = (header[2] >> 1) & 0x01;
    if bitrate_index == 0 || bitrate_index == 15 || rate_index == 3 {
        return unsupported("free-format or invalid MPEG headers");
    }
    if padding != 0 {
        return unsupported("padded MPEG frames");
    }
    let (channels, channelmode) = match header[3] >> 6 {
        0 => (2, "stereo"),
        1 => (2, "joint stereo"),
        2 => (2, "dual channel"),
        _ => (1, "mono"),
    };
    let bitrate = BITRATES[bitrate_index] * 1000;
    let sample_rate = SAMPLE_RATES[rate_index];
    // Layer III: 144 * bitrate / sample_rate (+ padding).
    let length = (144 * bitrate / sample_rate) as usize;
    Ok(Frame {
        bitrate,
        sample_rate,
        channels,
        channelmode,
        length,
    })
}

/// getid3_lib::PlaytimeString.
fn playtime_string(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "-" } else { "" };
    let seconds = seconds.abs().round();
    let h = (seconds / 3600.0).floor() as i64;
    let m = ((seconds - 3600.0 * h as f64) / 60.0).floor() as i64;
    let s = (seconds - 3600.0 * h as f64 - 60.0 * m as f64).round() as i64;
    if h != 0 {
        format!("{sign}{h}:{m:02}:{s:02}")
    } else {
        format!("{sign}{m}:{s:02}")
    }
}

/// wp_read_audio_metadata( $file ) without the `wp_read_audio_metadata`
/// filter (callers refuse when it is hooked), in getID3's key order.
/// The text frames this port reads from an ID3v2 tag, with getID3's
/// comment names.
const TEXT_FRAMES: &[(&[u8; 4], &str)] = &[
    (b"TIT2", "title"),
    (b"TPE1", "artist"),
    (b"TALB", "album"),
    (b"TYER", "year"),
    (b"TRCK", "track_number"),
    (b"TCON", "genre"),
];

/// getID3's module.tag.id3v2 for an ID3v2.3/2.4 tag without flags or an
/// extended header and with only the text frames above (any of the four
/// text encodings, see text_values()): the tag length and the first value
/// of each $info['id3v2']['comments'] list in frame order, TCON through
/// ParseID3v2GenreString, a TRCK "n/total" split into track_number and a
/// trailing totaltracks. Anything else refuses.
/// ID3v2 comments: (getID3 name, first value).
pub type Tags = Vec<(&'static str, String)>;

fn id3v2(data: &[u8]) -> Result<(usize, Tags), MediaError> {
    if !data.starts_with(b"ID3") {
        return Ok((0, Vec::new()));
    }
    let header = data.get(..10).unwrap_or_default();
    if header.len() < 10 || !matches!(header[3], 3 | 4) || header[4] != 0 || header[5] != 0 {
        return unsupported("ID3v2 tags other than flagless 2.3 and 2.4");
    }
    if header[6..10].iter().any(|b| b & 0x80 != 0) {
        return unsupported("invalid ID3v2 sizes");
    }
    let size = header[6..10]
        .iter()
        .fold(0usize, |acc, b| (acc << 7) | usize::from(*b));
    let Some(body) = data.get(10..10 + size) else {
        return unsupported("truncated ID3v2 tags");
    };
    let version = header[3];
    let mut comments: Tags = Vec::new();
    let mut total = None;
    let mut genres: Vec<String> = Vec::new();
    let mut at = 0;
    while at + 10 <= body.len() {
        let id = &body[at..at + 4];
        if id == [0, 0, 0, 0] {
            // Padding.
            if body[at..].iter().any(|b| *b != 0) {
                return unsupported("data after ID3v2 padding");
            }
            break;
        }
        let raw = [body[at + 4], body[at + 5], body[at + 6], body[at + 7]];
        let length = if version == 4 {
            if raw.iter().any(|b| b & 0x80 != 0) {
                return unsupported("invalid ID3v2.4 frame sizes");
            }
            raw.iter()
                .fold(0usize, |acc, b| (acc << 7) | usize::from(*b))
        } else {
            u32::from_be_bytes(raw) as usize
        };
        if body[at + 8] != 0 || body[at + 9] != 0 {
            return unsupported("ID3v2 frame flags");
        }
        let Some(frame) = body.get(at + 10..at + 10 + length) else {
            return unsupported("truncated ID3v2 frames");
        };
        let Some((_, name)) = TEXT_FRAMES.iter().find(|(fid, _)| fid.as_slice() == id) else {
            return unsupported("ID3v2 frames other than the common text frames");
        };
        let Some((&encoding, text)) = frame.split_first() else {
            return unsupported("empty ID3v2 text frames");
        };
        for value in text_values(encoding, text)? {
            // wp_kses_post() leaves other text as it is.
            if value.contains(['<', '&', '>']) || (*name == "genre" && value.contains('(')) {
                return unsupported("ID3v2 text with genre references or markup");
            }
            if *name == "genre" {
                genres.extend(parse_genre(version, &value)?);
            }
            if *name == "track_number"
                && let Some((track, of)) = value.split_once('/')
            {
                // explode('/') into list(track_number, totaltracks).
                let of = of.split('/').next().unwrap_or_default().to_string();
                if !comments.iter().any(|(n, _)| *n == "track_number") {
                    comments.push((name, track.to_string()));
                }
                total.get_or_insert(of);
            } else if !comments.iter().any(|(n, _)| n == name) {
                // $comments[$name][] = $value; reset() reads the first.
                comments.push((name, value));
            }
        }
        at += 10 + length;
    }
    // $comments['genre'] = array_unique( $genres ): its key keeps the place of
    // the first TCON value; an empty list is skipped by wp_add_id3_tag_data().
    if let Some(at) = comments.iter().position(|(n, _)| *n == "genre") {
        match genres.into_iter().next() {
            Some(first) => comments[at].1 = first,
            None => {
                comments.remove(at);
            }
        }
    }
    if let Some(total) = total {
        comments.push(("totaltracks", total));
    }
    Ok((10 + size, comments))
}

/// getid3_id3v2::ParseID3v2GenreString for one TCON value without
/// parentheses: ID3v2.3's "/" and ";" separators (keeping the slashed
/// genre names it lists), trimmed, falsy elements dropped. Numeric genre
/// references refuse.
fn parse_genre(version: u8, value: &str) -> Result<Vec<String>, MediaError> {
    let mut genre = value.to_string();
    if version == 3 {
        if genre.contains('/') {
            genre = genre.replace('/', "\0");
            for slashed in ["Pop/Funk", "Cut-up/DJ", "RnB/Swing", "Funk / Soul"] {
                genre = replace_ascii_ci(&genre, &slashed.replace('/', "\0"), slashed);
            }
        }
        genre = genre.replace(';', "\0");
    }
    let mut out = Vec::new();
    for element in genre.split('\0') {
        let element = element.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']);
        if element.is_empty() || element == "0" {
            continue;
        }
        if element.len() <= 3 && element.bytes().all(|b| b.is_ascii_digit()) {
            return unsupported("numeric ID3v2 genre references");
        }
        out.push(element.to_string());
    }
    Ok(out)
}

/// str_ireplace( $search, $replace, $subject ) for an ASCII search string.
fn replace_ascii_ci(subject: &str, search: &str, replace: &str) -> String {
    let lower = subject.to_ascii_lowercase();
    let needle = search.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find(&needle) {
        out.push_str(&subject[at..at + found]);
        out.push_str(replace);
        at += found + needle.len();
    }
    out.push_str(&subject[at..]);
    out
}

/// getID3 module.tag.id3v2 for a T??? frame body after its encoding byte:
/// RemoveStringTerminator, the split into null-separated values, each
/// converted with getid3_lib::iconv_fallback (the mbstring branch) to
/// UTF-8, and the `!empty( $string )` filter. Encodings above 3 and any
/// conversion mbstring would substitute characters for refuse.
fn text_values(encoding: u8, text: &[u8]) -> Result<Vec<String>, MediaError> {
    let wide = matches!(encoding, 1 | 2);
    let terminator: &[u8] = if wide { &[0, 0] } else { &[0] };
    if encoding > 3 {
        return unsupported("ID3v2 text encodings other than 0 to 3");
    }
    let text = text.strip_suffix(terminator).unwrap_or(text);
    // if ( ! empty( $parsedFrame['data'] ) )
    if text.is_empty() || text == b"0" {
        return Ok(Vec::new());
    }
    let size = if wide { 2 } else { 1 };
    let mut elements = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        if text.len() - i >= size && text[i..i + size].iter().all(|b| *b == 0) {
            elements.push(&text[start..i]);
            start = i + size;
        }
        i += size;
    }
    elements.push(&text[start.min(text.len())..]);
    let mut values = Vec::new();
    for element in elements {
        let value = match encoding {
            0 => element.iter().map(|b| char::from(*b)).collect::<String>(),
            // iconv_fallback() returns UTF-8 input as it is.
            3 => match std::str::from_utf8(element) {
                Ok(t) => t.to_string(),
                Err(_) => return unsupported("invalid UTF-8 ID3v2 text"),
            },
            _ => utf16(encoding, element)?,
        };
        if !value.is_empty() && value != "0" {
            values.push(value);
        }
    }
    Ok(values)
}

/// mb_convert_encoding( $element, 'UTF-8', 'UTF-16' | 'UTF-16BE' ) as
/// iconv_fallback() calls it: UTF-16 without a byte order mark gets
/// "\xFF\xFE" prepended (so it reads little-endian) and a bare mark is ''.
fn utf16(encoding: u8, element: &[u8]) -> Result<String, MediaError> {
    let (little, body) = if encoding == 1 {
        match element {
            [0xff, 0xfe, rest @ ..] => (true, rest),
            [0xfe, 0xff, rest @ ..] => (false, rest),
            _ => (true, element),
        }
    } else {
        (false, element)
    };
    if body.len() % 2 != 0 {
        return unsupported("ID3v2 UTF-16 text of odd length");
    }
    let units = body.as_chunks::<2>().0.iter().map(|c| {
        if little {
            u16::from_le_bytes(*c)
        } else {
            u16::from_be_bytes(*c)
        }
    });
    let mut out = String::new();
    for unit in char::decode_utf16(units) {
        match unit {
            Ok('\u{feff}') | Err(_) => {
                return unsupported(
                    "ID3v2 UTF-16 text with byte order marks or unpaired surrogates",
                );
            }
            Ok(c) => out.push(c),
        }
    }
    Ok(out)
}

/// The ID3v2 comments of an MP3 the reader accepts, for
/// media_handle_upload()'s title and description.
pub fn audio_tags(data: &[u8]) -> Result<Tags, MediaError> {
    Ok(id3v2(data)?.1)
}

pub fn read_audio_metadata(data: &[u8]) -> Result<Vec<(&'static str, AudioValue)>, MediaError> {
    let (offset, comments) = id3v2(data)?;
    let full = data;
    let data = &data[offset..];
    if full.len() < 170 {
        // getID3's trailing-tag probes seek to 170 bytes before the end; on
        // a shorter file that throws, analyze() records only the error, and
        // only the file size survives.
        if data.is_empty() {
            return unsupported("empty files");
        }
        return Ok(vec![("filesize", AudioValue::Int(full.len() as i64))]);
    }
    let header = data.get(..4).unwrap_or_default();
    let first = frame(header)?;
    if first.length == 0 || !data.len().is_multiple_of(first.length) {
        return unsupported("streams whose frames do not tile the file");
    }
    for chunk in data.chunks(first.length) {
        if chunk[..4] != data[..4] {
            return unsupported("streams with differing frame headers");
        }
    }
    // The Xing/Info or VBRI header follows the side information.
    let side_info = if first.channels == 1 { 17 } else { 32 };
    for (offset, tags) in [(4 + side_info, ["Xing", "Info"]), (36, ["VBRI", "VBRI"])] {
        let marker = data.get(offset..offset + 4).unwrap_or_default();
        if tags.iter().any(|t| t.as_bytes() == marker) {
            return unsupported("VBR headers");
        }
    }
    if data
        .windows(4)
        .any(|w| w == b"LAME" || w == b"TAG+" || w == b"APET")
        || data.len() >= 128 && &data[data.len() - 128..data.len() - 125] == b"TAG"
    {
        return unsupported("tags and encoder headers");
    }
    let bitrate = first.bitrate;
    // ( avdataend - avdataoffset ) * 8 / bitrate.
    let playtime = (data.len() as f64) * 8.0 / bitrate as f64;
    let compression_ratio = bitrate as f64 / (first.channels * first.sample_rate * 16) as f64;
    let mut out = vec![
        ("dataformat", AudioValue::Text("mp3".into())),
        ("channels", AudioValue::Int(first.channels)),
        ("sample_rate", AudioValue::Int(first.sample_rate)),
        ("bitrate", AudioValue::Int(bitrate)),
        ("channelmode", AudioValue::Text(first.channelmode.into())),
        ("bitrate_mode", AudioValue::Text("cbr".into())),
        ("lossless", AudioValue::Bool(false)),
        (
            "encoder_options",
            AudioValue::Text(format!("CBR{}", (bitrate as f64 / 1000.0).ceil() as i64)),
        ),
        ("compression_ratio", AudioValue::Float(compression_ratio)),
        ("fileformat", AudioValue::Text("mp3".into())),
        ("filesize", AudioValue::Int(full.len() as i64)),
        ("mime_type", AudioValue::Text("audio/mpeg".into())),
        ("length", AudioValue::Int(playtime.round() as i64)),
        (
            "length_formatted",
            AudioValue::Text(playtime_string(playtime)),
        ),
    ];
    // wp_add_id3_tag_data(): the id3v2 comments (first value of each).
    for (name, value) in comments {
        if !value.is_empty() && value != "0" {
            out.push((name, AudioValue::Text(value)));
        }
    }
    Ok(out)
}

/// An MP4 atom: its type and payload.
type Atom<'a> = ([u8; 4], &'a [u8]);

/// The atoms of an MP4 file: (type, payload) pairs.
fn atoms(data: &[u8]) -> Result<Vec<Atom<'_>>, MediaError> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let Some(head) = data.get(at..at + 8) else {
            return unsupported("truncated MP4 atoms");
        };
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        if size < 8 || at + size > data.len() {
            return unsupported("MP4 atoms with extended or invalid sizes");
        }
        out.push((
            [head[4], head[5], head[6], head[7]],
            &data[at + 8..at + size],
        ));
        at += size;
    }
    Ok(out)
}

fn be32(data: &[u8], at: usize) -> Result<u32, MediaError> {
    match data.get(at..at + 4) {
        Some(b) => Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        None => unsupported("truncated MP4 headers"),
    }
}

/// Exactly the atoms `allowed` (each at most once, `required` present).
fn children<'a>(
    data: &'a [u8],
    allowed: &[&str],
    required: &[&str],
) -> Result<Vec<Atom<'a>>, MediaError> {
    let list = atoms(data)?;
    for (kind, _) in &list {
        let name = std::str::from_utf8(kind).unwrap_or("");
        if !allowed.contains(&name) || list.iter().filter(|(k, _)| k == kind).count() > 1 {
            return unsupported("MP4 files with other atom layouts");
        }
    }
    for name in required {
        if !list.iter().any(|(k, _)| k == name.as_bytes()) {
            return unsupported("MP4 files with other atom layouts");
        }
    }
    Ok(list)
}

fn child<'a>(list: &[Atom<'a>], name: &str) -> Option<&'a [u8]> {
    list.iter()
        .find(|(k, _)| k == name.as_bytes())
        .map(|(_, payload)| *payload)
}

/// Whether `data` starts like the MP4 files read_video_metadata accepts,
/// for fileinfo's "ISO Media, MP4 Base Media v1" (video/mp4).
pub fn is_isom_mp4(data: &[u8]) -> bool {
    data.get(4..12) == Some(b"ftypisom")
}

/// wp_read_video_metadata( $file ) without its filter, for an untagged
/// ISO Base Media (isom) file with one H.264 video track and no audio, as
/// getID3's quicktime module reads it: playtime from the movie header,
/// the bitrate from the media data size, the track's dimensions and the
/// movie header's creation time.
pub fn read_video_metadata(data: &[u8]) -> Result<Vec<(&'static str, AudioValue)>, MediaError> {
    if !is_isom_mp4(data) {
        return unsupported("video files other than isom MP4");
    }
    let top = atoms(data)?;
    let names: Vec<&[u8]> = top.iter().map(|(k, _)| k.as_slice()).collect();
    let layout_ok = matches!(
        names.as_slice(),
        [b"ftyp", b"moov", b"mdat"] | [b"ftyp", b"moov", b"free", b"mdat"]
    );
    if !layout_ok {
        return unsupported("MP4 files with other top-level layouts");
    }
    let moov = child(&top, "moov").unwrap_or_default();
    let mdat = child(&top, "mdat").unwrap_or_default();
    let movie = children(moov, &["mvhd", "trak", "udta"], &["mvhd", "trak"])?;
    if let Some(udta) = child(&movie, "udta") {
        // Only an empty iTunes metadata box (an mdir handler, no items).
        let meta = children(udta, &["meta"], &["meta"])?;
        let meta = child(&meta, "meta").unwrap_or_default();
        let inner = children(
            meta.get(4..).unwrap_or_default(),
            &["hdlr", "ilst"],
            &["hdlr"],
        )?;
        if child(&inner, "hdlr").and_then(|h| h.get(8..12)) != Some(b"mdir")
            || child(&inner, "ilst").is_some_and(|items| !items.is_empty())
        {
            return unsupported("MP4 user data");
        }
    }
    let mvhd = child(&movie, "mvhd").unwrap_or_default();
    if mvhd.first() != Some(&0) {
        return unsupported("version 1 movie headers");
    }
    let creation = i64::from(be32(mvhd, 4)?);
    let time_scale = be32(mvhd, 12)?;
    let duration = be32(mvhd, 16)?;
    if time_scale == 0 || duration == 0 {
        return unsupported("MP4 files without a duration");
    }
    let trak = children(
        child(&movie, "trak").unwrap_or_default(),
        &["tkhd", "edts", "mdia"],
        &["tkhd", "mdia"],
    )?;
    let tkhd = child(&trak, "tkhd").unwrap_or_default();
    if tkhd.first() != Some(&0) {
        return unsupported("version 1 track headers");
    }
    let mdia = children(
        child(&trak, "mdia").unwrap_or_default(),
        &["mdhd", "hdlr", "minf"],
        &["mdhd", "hdlr", "minf"],
    )?;
    if child(&mdia, "hdlr").and_then(|h| h.get(8..12)) != Some(b"vide") {
        return unsupported("MP4 tracks other than video");
    }
    let minf = children(
        child(&mdia, "minf").unwrap_or_default(),
        &["vmhd", "dinf", "stbl"],
        &["vmhd", "stbl"],
    )?;
    let stbl = children(
        child(&minf, "stbl").unwrap_or_default(),
        &["stsd", "stts", "stss", "ctts", "stsc", "stsz", "stco"],
        &["stsd", "stts", "stsc", "stsz", "stco"],
    )?;
    let stsd = child(&stbl, "stsd").unwrap_or_default();
    // One sample entry: size, 'avc1', then the visual sample entry fields.
    if be32(stsd, 4)? != 1 || stsd.get(12..16) != Some(b"avc1") {
        return unsupported("MP4 tracks other than one H.264 sample entry");
    }
    let entry_width = i64::from(u16::from_be_bytes([stsd[40], stsd[41]]));
    let entry_height = i64::from(u16::from_be_bytes([stsd[42], stsd[43]]));
    // tkhd (version 0): width and height as 16.16 fixed point at 76/80.
    let width = i64::from(be32(tkhd, 76)? >> 16);
    let height = i64::from(be32(tkhd, 80)? >> 16);
    if (width, height) != (entry_width, entry_height) || width == 0 || height == 0 {
        return unsupported("MP4 tracks whose header and sample sizes differ");
    }
    // The matrix (36..72 of tkhd) must be the identity: no rotation.
    let identity: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
    for (i, expected) in identity.iter().enumerate() {
        if be32(tkhd, 40 + i * 4)? != *expected {
            return unsupported("rotated MP4 tracks");
        }
    }
    let playtime = f64::from(duration) / f64::from(time_scale);
    // ( avdataend - avdataoffset ) * 8 / playtime_seconds, cast to int.
    let bitrate = (mdat.len() as f64 * 8.0 / playtime) as i64;
    let mut out = Vec::new();
    if bitrate != 0 {
        out.push(("bitrate", AudioValue::Int(bitrate)));
    }
    out.push(("filesize", AudioValue::Int(data.len() as i64)));
    out.push(("mime_type", AudioValue::Text("video/quicktime".into())));
    out.push(("length", AudioValue::Int(playtime.round() as i64)));
    out.push((
        "length_formatted",
        AudioValue::Text(playtime_string(playtime)),
    ));
    out.push(("width", AudioValue::Int(width)));
    out.push(("height", AudioValue::Int(height)));
    out.push(("fileformat", AudioValue::Text("mp4".into())));
    out.push(("dataformat", AudioValue::Text("quicktime".into())));
    out.push(("codec", AudioValue::Text("H.264/MPEG-4 AVC".into())));
    // wp_get_media_creation_timestamp(): the Mac-epoch creation time.
    out.push((
        "created_timestamp",
        AudioValue::Int(creation - 2_082_844_800),
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playtime_strings() {
        assert_eq!(playtime_string(0.990375), "0:01");
        assert_eq!(playtime_string(61.4), "1:01");
        assert_eq!(playtime_string(3725.0), "1:02:05");
    }

    #[test]
    fn cbr_stream() {
        let data = [&[0xff, 0xfb, 0x90, 0x00][..], &[0; 413]]
            .concat()
            .repeat(38);
        let meta = read_audio_metadata(&data).unwrap();
        assert_eq!(meta[3], ("bitrate", AudioValue::Int(128_000)));
        assert_eq!(
            meta[13],
            ("length_formatted", AudioValue::Text("0:01".into()))
        );
        assert!(read_audio_metadata(&data[..data.len() - 1]).is_err());
        let short = read_audio_metadata(&data[..144]).unwrap();
        assert_eq!(short, vec![("filesize", AudioValue::Int(144))]);
    }

    fn tag(version: u8, frames: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, data) in frames {
            body.extend_from_slice(*id);
            body.extend_from_slice(&(data.len() as u32).to_be_bytes());
            body.extend_from_slice(&[0, 0]);
            body.extend_from_slice(data);
        }
        let n = body.len();
        let size = [
            (n >> 21) as u8 & 0x7f,
            (n >> 14) as u8 & 0x7f,
            (n >> 7) as u8 & 0x7f,
            n as u8 & 0x7f,
        ];
        [b"ID3".as_slice(), &[version, 0, 0], &size, &body].concat()
    }

    #[test]
    fn utf16_values_and_genres() {
        let le = |s: &str| {
            let mut v = vec![1, 0xff, 0xfe];
            v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
            v.extend([0, 0]);
            v
        };
        let mut be = vec![2];
        be.extend("Caf\u{e9}".encode_utf16().flat_map(u16::to_be_bytes));
        let data = tag(
            3,
            &[
                (b"TIT2", le("Song (Remix)")),
                (b"TPE1", be),
                (b"TCON", [&[0u8][..], b"Rock/pop/funk; Jazz"].concat()),
                (b"TRCK", [&[0u8][..], b"0\x003/12"].concat()),
                (b"TALB", vec![0, b'0']),
            ],
        );
        let tags = audio_tags(&data).unwrap();
        assert_eq!(
            tags,
            vec![
                ("title", "Song (Remix)".to_string()),
                ("artist", "Caf\u{e9}".to_string()),
                ("genre", "Rock".to_string()),
                ("track_number", "3".to_string()),
                ("totaltracks", "12".to_string()),
            ]
        );
        assert_eq!(
            parse_genre(3, "rock/pop/funk").unwrap(),
            ["rock", "Pop/Funk"]
        );
        assert_eq!(parse_genre(4, "A/B").unwrap(), ["A/B"]);
        assert!(parse_genre(3, "17").is_err());
        assert!(audio_tags(&tag(3, &[(b"TIT2", vec![1, 0xff, 0xfe, 0x00, 0xd8])])).is_err());
    }
}
