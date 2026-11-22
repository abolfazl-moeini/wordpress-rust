//! Image sniffing: PHP getimagesize()/exif_imagetype() for the formats the
//! port handles, wp_get_image_mime, and the parts of wp_read_image_metadata
//! (crate::exif reads the embedded EXIF, IPTC and XMP data).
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
        || (data.get(4..8) == Some(b"ftyp") && ftyp_may_be_image(data))
    {
        return Err(MediaError::Unsupported(
            "image signatures other than GIF, JPEG, PNG and WebP".into(),
        ));
    }
    Ok(None)
}

/// Whether an ISO Base Media file's major or compatible brands name an
/// AVIF or HEIF image (which getimagesize() may read); MP4 video brands
/// such as isom/avc1/mp41 do not.
fn ftyp_may_be_image(data: &[u8]) -> bool {
    let size = data
        .get(0..4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .min(data.len());
    let brands = data.get(8..size).unwrap_or_default();
    brands.chunks(4).any(|brand| {
        matches!(
            brand,
            b"avif"
                | b"avis"
                | b"heic"
                | b"heix"
                | b"heim"
                | b"heis"
                | b"hevc"
                | b"hevx"
                | b"mif1"
                | b"msf1"
        )
    }) || size < 16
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

/// wp_is_heic_image_mime_type: whether a MIME type is for a HEIC/HEIF image.
pub fn wp_is_heic_image_mime_type(mime_type: &str) -> bool {
    matches!(
        mime_type,
        "image/heic" | "image/heif" | "image/heic-sequence" | "image/heif-sequence"
    )
}

/// HEIC/HEIF/AVIF MIME from an ISO BMFF `ftyp` box, matching `wp_get_image_mime()`'s
/// magic-byte and finfo fallback for `ftyp` images.
fn ftyp_image_mime(data: &[u8]) -> Option<&'static str> {
    if data.get(4..8) != Some(b"ftyp") {
        return None;
    }
    match data.get(8..12) {
        Some(b"avif" | b"avis") => return Some("image/avif"),
        Some(b"heic") => return Some("image/heic"),
        Some(b"heif") => return Some("image/heif"),
        _ => {}
    }
    // Fallback for mif1/msf1/heix/hevc/hevx major brands (PHP finfo_file + wp_is_heic_image_mime_type).
    let size = data
        .get(0..4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .min(data.len());
    let brands = data.get(8..size).unwrap_or_default();
    if brands
        .chunks(4)
        .any(|b| matches!(b, b"heic" | b"heix" | b"hevc" | b"hevx"))
    {
        return Some("image/heic");
    }
    if brands.chunks(4).any(|b| matches!(b, b"msf1")) {
        return Some("image/heif-sequence");
    }
    if brands.chunks(4).any(|b| matches!(b, b"heif" | b"mif1")) {
        return Some("image/heif");
    }
    if brands.chunks(4).any(|b| matches!(b, b"avif" | b"avis")) {
        return Some("image/avif");
    }
    None
}

/// wp_get_image_mime: exif_imagetype() first, then the WebP/AVIF/HEIC magic.
pub fn wp_get_image_mime(data: &[u8]) -> Result<Option<&'static str>, MediaError> {
    if let Some(mime) = ftyp_image_mime(data) {
        return Ok(Some(mime));
    }
    Ok(image_type(data)?.map(type_mime))
}

/// wp_read_image_metadata( $file ): see crate::exif.
pub fn default_image_meta(
    data: &[u8],
    size: &ImageSize,
) -> Result<Vec<(&'static str, MetaValue)>, MediaError> {
    crate::exif::read_image_metadata(data, size)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wp_get_image_mime_detects_heic_heif_and_avif() {
        let heic = b"\x00\x00\x00\x1cftypheic\x00\x00\x00\x00mif1heicmiaf";
        assert_eq!(wp_get_image_mime(heic).unwrap(), Some("image/heic"));

        let heif = b"\x00\x00\x00\x18ftypheif\x00\x00\x00\x00mif1heif";
        assert_eq!(wp_get_image_mime(heif).unwrap(), Some("image/heif"));

        let mif1_heic = b"\x00\x00\x00\x18ftypmif1\x00\x00\x00\x00mif1heic";
        assert_eq!(wp_get_image_mime(mif1_heic).unwrap(), Some("image/heic"));

        let msf1 = b"\x00\x00\x00\x14ftypmsf1\x00\x00\x00\x00msf1";
        assert_eq!(
            wp_get_image_mime(msf1).unwrap(),
            Some("image/heif-sequence")
        );

        let avif = b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00avifmif1";
        assert_eq!(wp_get_image_mime(avif).unwrap(), Some("image/avif"));
    }

    #[test]
    fn heic_mime_type_check_matches_wp() {
        assert!(wp_is_heic_image_mime_type("image/heic"));
        assert!(wp_is_heic_image_mime_type("image/heif"));
        assert!(wp_is_heic_image_mime_type("image/heic-sequence"));
        assert!(wp_is_heic_image_mime_type("image/heif-sequence"));
        assert!(!wp_is_heic_image_mime_type("image/avif"));
        assert!(!wp_is_heic_image_mime_type("image/jpeg"));
    }
}
