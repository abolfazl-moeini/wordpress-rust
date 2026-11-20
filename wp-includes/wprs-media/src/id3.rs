//! wp-admin/includes/media.php::wp_read_audio_metadata over getID3 1.9
//! (wp-includes/ID3) for the one shape this port reads: an untagged
//! constant-bitrate MPEG-1 Layer III stream whose frames all carry the same
//! header, have no padding or CRC, and tile the whole file. Anything else
//! (ID3/APE/Lyrics tags, Xing/Info/VBRI/LAME headers, free format, other
//! layers or versions, variable frames) refuses.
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
/// extended header and with only the text frames above in ISO-8859-1 (or
/// UTF-8 in 2.4): the tag length and $info['id3v2']['comments'] in frame
/// order, a TRCK "n/total" split into track_number and a trailing
/// totaltracks. Anything else refuses.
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
        let text = text.strip_suffix(&[0]).unwrap_or(text);
        let text = match encoding {
            0 => text.iter().map(|b| char::from(*b)).collect::<String>(),
            3 if version == 4 => match std::str::from_utf8(text) {
                Ok(t) => t.to_string(),
                Err(_) => return unsupported("invalid UTF-8 ID3v2 text"),
            },
            _ => return unsupported("ID3v2 text in UTF-16"),
        };
        if text.contains('\0') || text.contains(['(', '<', '&', '>']) {
            return unsupported("ID3v2 text with lists, genre references or markup");
        }
        if *name == "track_number"
            && let Some((track, of)) = text.split_once('/')
        {
            comments.push((name, track.to_string()));
            total = Some(of.to_string());
        } else {
            comments.push((name, text));
        }
        at += 10 + length;
    }
    if let Some(total) = total {
        comments.push(("totaltracks", total));
    }
    Ok((10 + size, comments))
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
}
