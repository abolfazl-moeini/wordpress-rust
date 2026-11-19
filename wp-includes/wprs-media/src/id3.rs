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
pub fn read_audio_metadata(data: &[u8]) -> Result<Vec<(&'static str, AudioValue)>, MediaError> {
    if data.len() < 170 {
        // getID3's trailing-tag probes seek to 170 bytes before the end; on
        // a shorter file that throws, analyze() records only the error, and
        // only the file size survives.
        if data.is_empty() {
            return unsupported("empty files");
        }
        return Ok(vec![("filesize", AudioValue::Int(data.len() as i64))]);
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
    Ok(vec![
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
        ("filesize", AudioValue::Int(data.len() as i64)),
        ("mime_type", AudioValue::Text("audio/mpeg".into())),
        ("length", AudioValue::Int(playtime.round() as i64)),
        (
            "length_formatted",
            AudioValue::Text(playtime_string(playtime)),
        ),
    ])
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
