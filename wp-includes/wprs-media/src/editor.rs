//! The image editor operations wp_create_image_subsizes uses: the
//! dimension arithmetic (image_resize_dimensions, wp_constrain_dimensions)
//! is exact; pixels are resampled with the `image` crate, so the bytes of
//! generated files differ from Imagick's (SPEC §2.3).
use crate::MediaError;
use crate::filename::{extension, filename_stem};
use std::path::{Path, PathBuf};

/// Horizontal crop alignment in `image_resize_dimensions()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XCrop {
    Left,
    Center,
    Right,
}

impl XCrop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

/// Vertical crop alignment in `image_resize_dimensions()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YCrop {
    Top,
    Center,
    Bottom,
}

impl YCrop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Bottom => "bottom",
        }
    }
}

/// The `$crop` argument to `image_resize_dimensions()` / `add_image_size()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crop {
    None,
    Center,
    Position(XCrop, YCrop),
}

impl Crop {
    pub fn from_bool(crop: bool) -> Self {
        if crop { Self::Center } else { Self::None }
    }

    pub fn is_cropped(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// One registered intermediate size (wp_get_registered_image_subsizes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubSize {
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub crop: Crop,
}

/// wp_constrain_dimensions without its filter.
pub fn constrain_dimensions(
    width: i64,
    height: i64,
    max_width: i64,
    max_height: i64,
) -> (i64, i64) {
    if max_width == 0 && max_height == 0 {
        return (width, height);
    }
    let (mut width_ratio, mut height_ratio) = (1.0_f64, 1.0_f64);
    let (mut did_width, mut did_height) = (false, false);
    if max_width > 0 && width > 0 && width > max_width {
        width_ratio = max_width as f64 / width as f64;
        did_width = true;
    }
    if max_height > 0 && height > 0 && height > max_height {
        height_ratio = max_height as f64 / height as f64;
        did_height = true;
    }
    let smaller = width_ratio.min(height_ratio);
    let larger = width_ratio.max(height_ratio);
    let ratio = if (width as f64 * larger).round() as i64 > max_width
        || (height as f64 * larger).round() as i64 > max_height
    {
        smaller
    } else {
        larger
    };
    let mut w = ((width as f64 * ratio).round() as i64).max(1);
    let mut h = ((height as f64 * ratio).round() as i64).max(1);
    if did_width && w == max_width - 1 {
        w = max_width;
    }
    if did_height && h == max_height - 1 {
        h = max_height;
    }
    (w, h)
}

/// `wp_expand_dimensions( $example_width, $example_height, $max_width, $max_height )`.
pub fn wp_expand_dimensions(
    example_width: i64,
    example_height: i64,
    max_width: i64,
    max_height: i64,
) -> (i64, i64) {
    constrain_dimensions(
        example_width.saturating_mul(1_000_000),
        example_height.saturating_mul(1_000_000),
        max_width,
        max_height,
    )
}

/// The result of image_resize_dimensions: source origin and crop size, and
/// the destination size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimensions {
    pub src_x: i64,
    pub src_y: i64,
    pub dst_w: i64,
    pub dst_h: i64,
    pub src_w: i64,
    pub src_h: i64,
}

/// image_resize_dimensions with a boolean (centre) crop and no filters.
pub fn resize_dimensions(
    orig_w: i64,
    orig_h: i64,
    dest_w: i64,
    dest_h: i64,
    crop: bool,
) -> Option<Dimensions> {
    resize_dimensions_crop(orig_w, orig_h, dest_w, dest_h, Crop::from_bool(crop))
}

/// image_resize_dimensions with boolean or positional crop and no filters.
pub fn resize_dimensions_crop(
    orig_w: i64,
    orig_h: i64,
    dest_w: i64,
    dest_h: i64,
    crop: Crop,
) -> Option<Dimensions> {
    if orig_w <= 0 || orig_h <= 0 || (dest_w <= 0 && dest_h <= 0) {
        return None;
    }
    if dest_h == 0 {
        if orig_w < dest_w {
            return None;
        }
    } else if dest_w == 0 {
        if orig_h < dest_h {
            return None;
        }
    } else if orig_w < dest_w && orig_h < dest_h {
        return None;
    }
    let (new_w, new_h, crop_w, crop_h, s_x, s_y);
    match crop {
        Crop::None => {
            crop_w = orig_w;
            crop_h = orig_h;
            s_x = 0;
            s_y = 0;
            (new_w, new_h) = constrain_dimensions(orig_w, orig_h, dest_w, dest_h);
        }
        Crop::Center | Crop::Position(_, _) => {
            let aspect = orig_w as f64 / orig_h as f64;
            let mut w = dest_w.min(orig_w);
            let mut h = dest_h.min(orig_h);
            if w == 0 {
                w = (h as f64 * aspect).round() as i64;
            }
            if h == 0 {
                h = (w as f64 / aspect).round() as i64;
            }
            let size_ratio = (w as f64 / orig_w as f64).max(h as f64 / orig_h as f64);
            let cw = (w as f64 / size_ratio).round();
            let ch = (h as f64 / size_ratio).round();
            new_w = w;
            new_h = h;
            crop_w = cw as i64;
            crop_h = ch as i64;
            let (x_pos, y_pos) = match crop {
                Crop::Position(x, y) => (x, y),
                _ => (XCrop::Center, YCrop::Center),
            };
            s_x = match x_pos {
                XCrop::Left => 0,
                XCrop::Right => orig_w - crop_w,
                XCrop::Center => ((orig_w as f64 - cw) / 2.0).floor() as i64,
            };
            s_y = match y_pos {
                YCrop::Top => 0,
                YCrop::Bottom => orig_h - crop_h,
                YCrop::Center => ((orig_h as f64 - ch) / 2.0).floor() as i64,
            };
        }
    }
    // wp_fuzzy_number_match with a precision of 1.
    if (new_w - orig_w).abs() <= 1 && (new_h - orig_h).abs() <= 1 {
        return None;
    }
    Some(Dimensions {
        src_x: s_x,
        src_y: s_y,
        dst_w: new_w,
        dst_h: new_h,
        src_w: crop_w,
        src_h: crop_h,
    })
}

/// image_make_intermediate_size( $file, $width, $height, $crop ): resizes
/// an image file on disk and writes the generated sub-size beside it.
/// Returns `Ok(None)` when `$width` and `$height` are zero, the source file
/// cannot be loaded as a supported image, or `image_resize_dimensions`
/// refuses the target dimensions.
pub fn image_make_intermediate_size(
    file: &Path,
    width: i64,
    height: i64,
    crop: Crop,
) -> Result<Option<Saved>, MediaError> {
    if width == 0 && height == 0 {
        return Ok(None);
    }
    let Ok(data) = std::fs::read(file) else {
        return Ok(None);
    };
    let Ok(Some(size)) = crate::image::getimagesize(&data) else {
        return Ok(None);
    };
    let Ok(editor) = Editor::load(file, &data, size.mime) else {
        return Ok(None);
    };
    let Some(dims) = resize_dimensions_crop(editor.width(), editor.height(), width, height, crop)
    else {
        return Ok(None);
    };
    let image = editor.resized(dims);
    let path = editor.generate_filename(&format!("{}x{}", dims.dst_w, dims.dst_h));
    editor.save(&image, &path).map(Some)
}

/// A loaded image (WP_Image_Editor for one attached file).
pub struct Editor {
    file: PathBuf,
    mime: &'static str,
    image: ::image::DynamicImage,
}

/// The metadata make_subsize returns ( file, width, height, mime-type,
/// filesize ).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub path: PathBuf,
    pub file: Vec<u8>,
    pub width: i64,
    pub height: i64,
    pub mime: &'static str,
    pub filesize: i64,
}

/// `wp_image_editor_supports( array( 'mime_type' => $mime ) )` /
/// `_wp_image_editor_choose()` / `WP_Image_Editor::supports_mime_type()`.
pub fn supports_mime_type(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
    )
}

/// `wp_get_image_editor( $path )`: reads the file, detects its MIME type,
/// and loads an `Editor`.
pub fn open(path: &Path) -> Result<Editor, MediaError> {
    let data = std::fs::read(path).map_err(|e| MediaError::Io(e.to_string()))?;
    let Some(size) = crate::image::getimagesize(&data)? else {
        return Err(MediaError::Io("image_no_editor".into()));
    };
    if !supports_mime_type(size.mime) {
        return Err(MediaError::Io("image_no_editor".into()));
    }
    Editor::load(path, &data, size.mime)
}

impl Editor {
    pub fn load(file: &Path, data: &[u8], mime: &'static str) -> Result<Self, MediaError> {
        let image = ::image::load_from_memory(data).map_err(|e| MediaError::Io(e.to_string()))?;
        Ok(Self {
            file: file.to_path_buf(),
            mime,
            image,
        })
    }

    pub fn width(&self) -> i64 {
        i64::from(self.image.width())
    }

    pub fn height(&self) -> i64 {
        i64::from(self.image.height())
    }

    pub fn mime(&self) -> &'static str {
        self.mime
    }

    /// WP_Image_Editor::generate_filename( $suffix ) in the file's directory.
    pub fn generate_filename(&self, suffix: &str) -> PathBuf {
        let raw = self.file.to_string_lossy().into_owned().into_bytes();
        let ext = extension(&raw).to_ascii_lowercase();
        let name = filename_stem(&raw);
        let dir = self.file.parent().unwrap_or(Path::new("."));
        let mut out = name.to_vec();
        out.push(b'-');
        out.extend_from_slice(suffix.as_bytes());
        out.push(b'.');
        out.extend_from_slice(&ext);
        dir.join(String::from_utf8_lossy(&out).into_owned())
    }

    fn resized(&self, dims: Dimensions) -> ::image::DynamicImage {
        let cropped = self.image.crop_imm(
            dims.src_x as u32,
            dims.src_y as u32,
            dims.src_w as u32,
            dims.src_h as u32,
        );
        cropped.resize_exact(
            dims.dst_w as u32,
            dims.dst_h as u32,
            ::image::imageops::FilterType::Triangle,
        )
    }

    /// Encode the given image into bytes for the target MIME type.
    fn encode_image(
        image: &::image::DynamicImage,
        mime: &'static str,
    ) -> Result<Vec<u8>, MediaError> {
        let io = |e: &dyn std::fmt::Display| MediaError::Io(e.to_string());
        let mut bytes = Vec::new();
        let cursor = &mut std::io::Cursor::new(&mut bytes);
        match mime {
            "image/jpeg" => {
                let encoder = ::image::codecs::jpeg::JpegEncoder::new_with_quality(cursor, 82);
                image
                    .to_rgb8()
                    .write_with_encoder(encoder)
                    .map_err(|e| io(&e))?;
            }
            "image/png" => image
                .write_to(cursor, ::image::ImageFormat::Png)
                .map_err(|e| io(&e))?,
            "image/gif" => image
                .write_to(cursor, ::image::ImageFormat::Gif)
                .map_err(|e| io(&e))?,
            "image/webp" => image
                .to_rgba8()
                .write_to(cursor, ::image::ImageFormat::WebP)
                .map_err(|e| io(&e))?,
            other => return Err(MediaError::Unsupported(format!("saving {other} images"))),
        }
        Ok(bytes)
    }

    fn save(&self, image: &::image::DynamicImage, path: &Path) -> Result<Saved, MediaError> {
        let io = |e: &dyn std::fmt::Display| MediaError::Io(e.to_string());
        let bytes = Self::encode_image(image, self.mime)?;
        std::fs::write(path, &bytes).map_err(|e| io(&e))?;
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        Ok(Saved {
            path: path.to_path_buf(),
            file,
            width: i64::from(image.width()),
            height: i64::from(image.height()),
            mime: self.mime,
            filesize: bytes.len() as i64,
        })
    }

    /// WP_Image_Editor::stream( $mime_type ): returns `(mime_type, bytes)`.
    pub fn stream(&self, mime_type: Option<&str>) -> Result<(&'static str, Vec<u8>), MediaError> {
        let mime = match mime_type {
            Some("image/jpeg") => "image/jpeg",
            Some("image/png") => "image/png",
            Some("image/gif") => "image/gif",
            Some("image/webp") => "image/webp",
            Some(_) | None => self.mime,
        };
        let bytes = Self::encode_image(&self.image, mime)?;
        Ok((mime, bytes))
    }

    /// WP_Image_Editor::resize( $max_w, $max_h, $crop ).
    pub fn resize(&mut self, max_w: i64, max_h: i64, crop: Crop) -> Result<(), MediaError> {
        if self.width() == max_w && self.height() == max_h {
            return Ok(());
        }
        let Some(dims) = resize_dimensions_crop(self.width(), self.height(), max_w, max_h, crop)
        else {
            return Err(MediaError::Io(
                "Could not calculate resized image dimensions".into(),
            ));
        };
        self.image = self.resized(dims);
        Ok(())
    }

    /// WP_Image_Editor::rotate( $angle ): counter-clockwise by `$angle` degrees.
    pub fn rotate(&mut self, angle: i64) -> Result<(), MediaError> {
        let cw = (-angle).rem_euclid(360);
        self.image = match cw {
            0 => return Ok(()),
            90 => self.image.rotate90(),
            180 => self.image.rotate180(),
            270 => self.image.rotate270(),
            _ => {
                return Err(MediaError::Unsupported(
                    "rotations by angles other than multiples of 90".into(),
                ));
            }
        };
        Ok(())
    }

    /// WP_Image_Editor::flip( $horz, $vert ): flip along horizontal axis
    /// (vertical mirror) for `horz`, along vertical axis (horizontal mirror)
    /// for `vert`.
    pub fn flip(&mut self, horz: bool, vert: bool) {
        if horz {
            self.image = self.image.flipv();
        }
        if vert {
            self.image = self.image.fliph();
        }
    }

    /// WP_Image_Editor::crop( $src_x, $src_y, $src_w, $src_h, $dst_w, $dst_h, $src_abs ).
    #[allow(clippy::too_many_arguments)]
    pub fn crop(
        &mut self,
        src_x: i64,
        src_y: i64,
        mut src_w: i64,
        mut src_h: i64,
        dst_w: Option<i64>,
        dst_h: Option<i64>,
        src_abs: bool,
    ) -> Result<(), MediaError> {
        if src_abs {
            src_w -= src_x;
            src_h -= src_y;
        }
        if src_x < 0
            || src_y < 0
            || src_w <= 0
            || src_h <= 0
            || src_x + src_w > self.width()
            || src_y + src_h > self.height()
        {
            return Err(MediaError::Io("image_crop_error".into()));
        }
        let mut image = self
            .image
            .crop_imm(src_x as u32, src_y as u32, src_w as u32, src_h as u32);
        if dst_w.is_some_and(|w| w > 0) || dst_h.is_some_and(|h| h > 0) {
            let dw = dst_w.filter(|&w| w > 0).unwrap_or(src_w);
            let dh = dst_h.filter(|&h| h > 0).unwrap_or(src_h);
            image = image.resize_exact(
                dw as u32,
                dh as u32,
                ::image::imageops::FilterType::Triangle,
            );
        }
        self.image = image;
        Ok(())
    }

    /// WP_Image_Editor::save( $destfilename ): writes the file and updates
    /// `self.file` so subsequent `multi_resize` derives filenames from it.
    pub fn save_in_place(&mut self, path: &Path) -> Result<Saved, MediaError> {
        let saved = self.save(&self.image, path)?;
        self.file = saved.path.clone();
        Ok(saved)
    }

    /// WP_Image_Editor::multi_resize( $sizes ): generates each sub-size from
    /// the current image without mutating it.
    pub fn multi_resize(&self, sizes: &[SubSize]) -> Result<Vec<(String, Saved)>, MediaError> {
        let mut out = Vec::new();
        for size in sizes {
            if let Some(saved) = self.make_subsize(size)? {
                out.push((size.name.clone(), saved));
            }
        }
        Ok(out)
    }

    /// WP_Image_Editor_Imagick::make_subsize: None is the WP_Error of a size
    /// that needs no resizing.
    pub fn make_subsize(&self, size: &SubSize) -> Result<Option<Saved>, MediaError> {
        if self.width() == size.width && self.height() == size.height {
            return Ok(None);
        }
        let Some(dims) = resize_dimensions_crop(
            self.width(),
            self.height(),
            size.width,
            size.height,
            size.crop,
        ) else {
            return Ok(None);
        };
        let image = self.resized(dims);
        let path = self.generate_filename(&format!("{}x{}", dims.dst_w, dims.dst_h));
        self.save(&image, &path).map(Some)
    }

    /// WP_Image_Editor::maybe_exif_rotate() with WP_Image_Editor_Imagick's
    /// flip( $horz, $vert ) (flipImage, then flopImage) and rotate( $angle )
    /// (counter-clockwise): the editor for the re-oriented image, or None
    /// for no orientation, orientation 1 or a non-JPEG (exif_read_data()
    /// reads JPEG files only).
    pub fn exif_rotated(&self, orientation: i64) -> Option<Editor> {
        if self.mime != "image/jpeg" {
            return None;
        }
        // rotate( 90 ): 90 degrees counter-clockwise.
        let ccw90 = |i: &::image::DynamicImage| i.rotate270();
        let image = match orientation {
            2 => self.image.fliph(),
            3 => self.image.flipv().fliph(),
            4 => self.image.flipv(),
            5 => ccw90(&self.image).flipv(),
            6 => self.image.rotate90(),
            7 => ccw90(&self.image).fliph(),
            8 => ccw90(&self.image),
            _ => return None,
        };
        Some(Editor {
            file: self.file.clone(),
            mime: self.mime,
            image,
        })
    }

    /// WP_Image_Editor_Imagick::flip( $horz, $vert ): flipImage() (top to
    /// bottom) for `horz`, then flopImage() (left to right) for `vert`.
    pub fn flipped(self, horz: bool, vert: bool) -> Editor {
        let mut image = self.image;
        if horz {
            image = image.flipv();
        }
        if vert {
            image = image.fliph();
        }
        Editor { image, ..self }
    }

    /// WP_Image_Editor_Imagick::rotate( -$degrees ): rotateImage( 360 +
    /// $degrees ), clockwise, for multiples of 90 (others refuse: Imagick
    /// grows the canvas with a transparent background).
    pub fn rotated_clockwise(self, degrees: i64) -> Result<Editor, MediaError> {
        let image = match degrees.rem_euclid(360) {
            0 => self.image,
            90 => self.image.rotate90(),
            180 => self.image.rotate180(),
            270 => self.image.rotate270(),
            _ => {
                return Err(MediaError::Unsupported(
                    "rotations by angles other than multiples of 90".into(),
                ));
            }
        };
        Ok(Editor { image, ..self })
    }

    /// WP_Image_Editor_Imagick::crop( $x, $y, $w, $h ) without a
    /// destination size, inside the image.
    pub fn cropped(self, x: i64, y: i64, w: i64, h: i64) -> Result<Editor, MediaError> {
        if x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > self.width() || y + h > self.height() {
            return Err(MediaError::Unsupported("crops outside the image".into()));
        }
        let image = self.image.crop_imm(x as u32, y as u32, w as u32, h as u32);
        Ok(Editor { image, ..self })
    }

    /// save( $path ) of the current image.
    pub fn save_as(&self, path: &Path) -> Result<Saved, MediaError> {
        self.save(&self.image, path)
    }

    /// save( generate_filename( 'rotated' ) ) of a re-oriented image.
    pub fn save_rotated(&self) -> Result<Saved, MediaError> {
        let path = self.generate_filename("rotated");
        self.save(&self.image, &path)
    }

    /// The big-image threshold step: resize( $threshold, $threshold ) and
    /// save as `-scaled`. None when no resize is needed.
    /// After the resize, maybe_exif_rotate() turns the resized image by the
    /// EXIF orientation; the flag says whether it rotated.
    pub fn scale_down(
        &self,
        threshold: i64,
        orientation: i64,
    ) -> Result<Option<(Saved, bool)>, MediaError> {
        let Some(dims) =
            resize_dimensions(self.width(), self.height(), threshold, threshold, false)
        else {
            return Ok(None);
        };
        let resized = Editor {
            file: self.file.clone(),
            mime: self.mime,
            image: self.resized(dims),
        };
        let (image, rotated) = match resized.exif_rotated(orientation) {
            Some(turned) => (turned.image, true),
            None => (resized.image, false),
        };
        let path = self.generate_filename("scaled");
        self.save(&image, &path).map(|saved| Some((saved, rotated)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions() {
        assert_eq!(resize_dimensions(100, 100, 150, 150, true), None);
        let d = resize_dimensions(800, 600, 150, 150, true).unwrap();
        assert_eq!(
            (d.dst_w, d.dst_h, d.src_x, d.src_y, d.src_w, d.src_h),
            (150, 150, 100, 0, 600, 600)
        );
        let d = resize_dimensions(800, 600, 300, 300, false).unwrap();
        assert_eq!((d.dst_w, d.dst_h), (300, 225));
        assert_eq!(resize_dimensions(800, 600, 1024, 1024, false), None);
        let d = resize_dimensions(800, 600, 768, 0, false).unwrap();
        assert_eq!((d.dst_w, d.dst_h), (768, 576));
        let left_top =
            resize_dimensions_crop(800, 600, 150, 150, Crop::Position(XCrop::Left, YCrop::Top))
                .unwrap();
        assert_eq!(
            (
                left_top.src_x,
                left_top.src_y,
                left_top.src_w,
                left_top.src_h
            ),
            (0, 0, 600, 600)
        );
        let right_bottom = resize_dimensions_crop(
            800,
            600,
            150,
            150,
            Crop::Position(XCrop::Right, YCrop::Bottom),
        )
        .unwrap();
        assert_eq!(
            (
                right_bottom.src_x,
                right_bottom.src_y,
                right_bottom.src_w,
                right_bottom.src_h
            ),
            (200, 0, 600, 600)
        );
        let portrait_bottom = resize_dimensions_crop(
            600,
            800,
            150,
            150,
            Crop::Position(XCrop::Center, YCrop::Bottom),
        )
        .unwrap();
        assert_eq!(
            (
                portrait_bottom.src_x,
                portrait_bottom.src_y,
                portrait_bottom.src_w,
                portrait_bottom.src_h
            ),
            (0, 200, 600, 600)
        );
    }

    #[test]
    fn editor_operations() {
        let img = ::image::DynamicImage::new_rgb8(800, 600);
        let bytes = Editor::encode_image(&img, "image/png").unwrap();
        let dir = std::env::temp_dir().join(format!("wprs-editor-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("sample.png");
        std::fs::write(&src, &bytes).unwrap();

        let mut editor = Editor::load(&src, &bytes, "image/png").unwrap();
        assert_eq!((editor.width(), editor.height()), (800, 600));
        editor.rotate(90).unwrap();
        assert_eq!((editor.width(), editor.height()), (600, 800));
        editor.flip(true, true);
        assert_eq!((editor.width(), editor.height()), (600, 800));
        editor.crop(10, 20, 400, 300, None, None, false).unwrap();
        assert_eq!((editor.width(), editor.height()), (400, 300));
        editor.resize(200, 150, Crop::None).unwrap();
        assert_eq!((editor.width(), editor.height()), (200, 150));
        // Same-size resize is a no-op returning Ok(()).
        editor.resize(200, 150, Crop::None).unwrap();
        let (mime, streamed) = editor.stream(Some("image/jpeg")).unwrap();
        assert_eq!(mime, "image/jpeg");
        let streamed_info = crate::image::getimagesize(&streamed).unwrap().unwrap();
        assert_eq!((streamed_info.width, streamed_info.height), (200, 150));

        let edited = dir.join("sample-e1234567890123.png");
        let saved = editor.save_in_place(&edited).unwrap();
        assert_eq!((saved.width, saved.height), (200, 150));
        let subs = editor
            .multi_resize(&[SubSize {
                name: "thumbnail".into(),
                width: 100,
                height: 100,
                crop: Crop::Center,
            }])
            .unwrap();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].0, "thumbnail");
        assert_eq!(subs[0].1.file, b"sample-e1234567890123-100x100.png");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
