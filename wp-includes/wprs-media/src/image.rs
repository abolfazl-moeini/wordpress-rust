//! Image sniffing: PHP getimagesize()/exif_imagetype() for the formats the
//! port handles, wp_get_image_mime, and the parts of wp_read_image_metadata
//! that apply to images without EXIF, IPTC or XMP data.
use crate::MediaError;

/// PHP IMAGETYPE_* constants.
pub const IMAGETYPE_GIF: i64 = 1;
pub const IMAGETYPE_JPEG: i64 = 2;
pub const IMAGETYPE_PNG: i64 = 3;
pub const IMAGETYPE_BMP: i64 = 6;
pub const IMAGETYPE_WEBP: i64 = 18;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSize {
    pub width: i64,
    pub height: i64,
    pub image_type: i64,
    pub mime: &'static str,
}

fn be16(b: &[u8], at: usize) -> Option<i64> {
    Some(i64::from(u16::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}
fn le16(b: &[u8], at: usize) -> Option<i64> {
    Some(i64::from(u16::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}
fn be32(b: &[u8], at: usize) -> Option<i64> {
    Some(i64::from(u32::from_be_bytes(
        b.get(at..at + 4)?.try_into().ok()?,
    )))
}
fn le24(b: &[u8], at: usize) -> Option<i64> {
    Some(
        i64::from(*b.get(at)?) | i64::from(*b.get(at + 1)?) << 8 | i64::from(*b.get(at + 2)?) << 16,
    )
}

/// The image type a file's signature names (php_getimagetype), for the
/// formats this port reads. Other recognised signatures refuse.
pub fn image_type(data: &[u8]) -> Result<Option<i64>, MediaError> {
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Ok(Some(IMAGETYPE_GIF));
    }
    if data.starts_with(&[0xff, 0xd8, 0xff]) {
        return Ok(Some(IMAGETYPE_JPEG));
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(Some(IMAGETYPE_PNG));
    }
    if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        return Ok(Some(IMAGETYPE_WEBP));
    }
    if data.starts_with(b"BM")
        || data.starts_with(b"II*\0")
        || data.starts_with(b"MM\0*")
        || data.starts_with(b"8BPS")
        || data.starts_with(b"\0\0\x01\0")
        || data.starts_with(b"FWS")
        || data.starts_with(b"CWS")
        || data.starts_with(b"\xff\x4f\xff\x51")
        || data.get(4..8) == Some(b"ftyp")
    {
        return Err(MediaError::Unsupported(
            "image signatures other than GIF, JPEG, PNG and WebP".into(),
        ));
    }
    Ok(None)
}

/// getimagesize(): width, height, type and MIME type, or None when the data
/// is not a readable image.
pub fn getimagesize(data: &[u8]) -> Result<Option<ImageSize>, MediaError> {
    let Some(kind) = image_type(data)? else {
        return Ok(None);
    };
    let dims = match kind {
        IMAGETYPE_GIF => le16(data, 6).zip(le16(data, 8)),
        IMAGETYPE_PNG => {
            if data.get(12..16) != Some(b"IHDR") {
                None
            } else {
                be32(data, 16).zip(be32(data, 20))
            }
        }
        IMAGETYPE_JPEG => jpeg_dimensions(data),
        IMAGETYPE_WEBP => webp_dimensions(data)?,
        _ => None,
    };
    let Some((width, height)) = dims else {
        return Ok(None);
    };
    let mime = match kind {
        IMAGETYPE_GIF => "image/gif",
        IMAGETYPE_JPEG => "image/jpeg",
        IMAGETYPE_PNG => "image/png",
        _ => "image/webp",
    };
    Ok(Some(ImageSize {
        width,
        height,
        image_type: kind,
        mime,
    }))
}

/// php_handle_jpeg: the first SOFn marker's dimensions.
fn jpeg_dimensions(data: &[u8]) -> Option<(i64, i64)> {
    let mut at = 2;
    loop {
        while *data.get(at)? != 0xff {
            at += 1;
        }
        while *data.get(at)? == 0xff {
            at += 1;
        }
        let marker = *data.get(at)?;
        at += 1;
        match marker {
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                let height = be16(data, at + 3)?;
                let width = be16(data, at + 5)?;
                return Some((width, height));
            }
            0xd9 | 0xda => return None,
            0xd0..=0xd8 | 0x01 => {}
            _ => {
                let length = be16(data, at)? as usize;
                at += length;
            }
        }
    }
}

/// php_handle_webp for the VP8, VP8L and VP8X chunk forms.
fn webp_dimensions(data: &[u8]) -> Result<Option<(i64, i64)>, MediaError> {
    let Some(chunk) = data.get(12..16) else {
        return Ok(None);
    };
    Ok(match chunk {
        b"VP8 " => le16(data, 26)
            .zip(le16(data, 28))
            .map(|(w, h)| (w & 0x3fff, h & 0x3fff)),
        b"VP8L" => {
            let Some(bits) = data.get(21..25) else {
                return Ok(None);
            };
            let v = u32::from_le_bytes(bits.try_into().unwrap_or_default());
            Some((i64::from(v & 0x3fff) + 1, i64::from((v >> 14) & 0x3fff) + 1))
        }
        b"VP8X" => le24(data, 24)
            .zip(le24(data, 27))
            .map(|(w, h)| (w + 1, h + 1)),
        _ => None,
    })
}

/// image_type_to_mime_type for the supported types.
pub fn type_mime(kind: i64) -> &'static str {
    match kind {
        IMAGETYPE_GIF => "image/gif",
        IMAGETYPE_JPEG => "image/jpeg",
        IMAGETYPE_PNG => "image/png",
        IMAGETYPE_WEBP => "image/webp",
        IMAGETYPE_BMP => "image/bmp",
        _ => "application/octet-stream",
    }
}

/// wp_get_image_mime: exif_imagetype() first, then the WebP/AVIF/HEIC magic.
pub fn wp_get_image_mime(data: &[u8]) -> Result<Option<&'static str>, MediaError> {
    Ok(image_type(data)?.map(type_mime))
}

/// Whether any EXIF, IPTC or XMP metadata is present that
/// wp_read_image_metadata would read; such images refuse.
fn has_embedded_metadata(data: &[u8], kind: i64) -> bool {
    if data.windows(10).any(|w| w == b"<x:xmpmeta") {
        return true;
    }
    match kind {
        IMAGETYPE_JPEG => {
            // APP1 (EXIF/XMP) or APP13 (IPTC) segments before the scan.
            let mut at = 2;
            while at + 4 <= data.len() && data[at] == 0xff {
                let marker = data[at + 1];
                if marker == 0xe1 || marker == 0xed {
                    return true;
                }
                if marker == 0xda || marker == 0xd9 {
                    return false;
                }
                let Some(length) = be16(data, at + 2) else {
                    return true;
                };
                at += 2 + length as usize;
            }
            false
        }
        IMAGETYPE_PNG => data.windows(4).any(|w| w == b"eXIf"),
        IMAGETYPE_WEBP => data.windows(4).any(|w| w == b"EXIF"),
        _ => false,
    }
}

/// wp_read_image_metadata( $file ) for an image without embedded EXIF, IPTC
/// or XMP data: the default meta array after wp_kses_post_deep (every
/// scalar becomes a string), in PHP key order. JPEG files without EXIF also
/// go through exif_read_data, which finds no tags.
pub fn default_image_meta(
    data: &[u8],
    size: &ImageSize,
) -> Result<Vec<(&'static str, MetaValue)>, MediaError> {
    if has_embedded_metadata(data, size.image_type) {
        return Err(MediaError::Unsupported(
            "images with EXIF, IPTC or XMP metadata".into(),
        ));
    }
    Ok(vec![
        ("aperture", MetaValue::Text("0".into())),
        ("credit", MetaValue::Text(String::new())),
        ("camera", MetaValue::Text(String::new())),
        ("caption", MetaValue::Text(String::new())),
        ("created_timestamp", MetaValue::Text("0".into())),
        ("copyright", MetaValue::Text(String::new())),
        ("focal_length", MetaValue::Text("0".into())),
        ("iso", MetaValue::Text("0".into())),
        ("shutter_speed", MetaValue::Text("0".into())),
        ("title", MetaValue::Text(String::new())),
        ("orientation", MetaValue::Text("0".into())),
        ("keywords", MetaValue::List(Vec::new())),
        ("alt", MetaValue::Text(String::new())),
    ])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaValue {
    Text(String),
    List(Vec<String>),
}

/// file_is_displayable_image's type list (GIF, JPEG, PNG, BMP, ICO, WebP,
/// AVIF), for the types getimagesize() reads here.
pub fn is_displayable(size: &ImageSize) -> bool {
    matches!(
        size.image_type,
        IMAGETYPE_GIF | IMAGETYPE_JPEG | IMAGETYPE_PNG | IMAGETYPE_BMP | IMAGETYPE_WEBP
    )
}
