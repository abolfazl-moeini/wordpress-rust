//! Attachment readers from pinned `wp-includes/post.php`: `get_attached_file`,
//! `wp_get_attachment_caption`, `wp_get_attachment_metadata` and
//! `wp_attachment_is`.

use wprs_formatting::escaping::EscapeError;
use wprs_hooks::apply_filters;
use wprs_media::mime::{audio_extensions, check_filetype, video_extensions};
use wprs_php::{Key, PhpArray, Value};

use crate::post_read::{PostApiContext, get_post};

/// What the attachment readers need beyond the post readers: the uploads
/// directory (`wp_get_upload_dir()`) and `get_allowed_mime_types()`.
pub trait AttachmentContext: PostApiContext {
    /// `wp_get_upload_dir()`, including its `upload_dir` filter.
    fn wp_get_upload_dir(&mut self) -> PhpArray;
    /// `get_allowed_mime_types()` as `( extension alternation, mime type )` pairs.
    fn allowed_mime_types(&mut self) -> Vec<(String, String)>;
}

type AttResult<C, T> = Result<T, EscapeError<<C as wprs_formatting::utf8::Utf8Context>::Error>>;

const META_ATTACHED_FILE: &[u8] = b"_wp_attached_file";
const META_ATTACHMENT_METADATA: &[u8] = b"_wp_attachment_metadata";

fn text(s: &[u8]) -> Value {
    Value::String(s.to_vec())
}

/// `preg_match( '|^.:\\\|', $file )`: any character but a newline, a colon
/// and a backslash at the start.
fn has_windows_drive(file: &[u8]) -> bool {
    file.len() >= 3 && file[0] != b'\n' && file[1] == b':' && file[2] == b'\\'
}

/// `wp-includes/post.php::get_attached_file( $attachment_id, $unfiltered = false )`.
pub fn get_attached_file<C: AttachmentContext>(
    ctx: &mut C,
    attachment_id: i64,
    unfiltered: bool,
) -> Value {
    // get_post_meta() reads absint( $id ); a zero ID gives false.
    let meta_id = attachment_id.unsigned_abs() as i64;
    let mut file = if meta_id == 0 {
        Value::Bool(false)
    } else {
        ctx.get_post_meta_single(meta_id, META_ATTACHED_FILE)
    };
    if file.to_bool() {
        let bytes = file.to_string_bytes();
        if !bytes.starts_with(b"/") && !has_windows_drive(&bytes) {
            let uploads = ctx.wp_get_upload_dir();
            if matches!(uploads.get_bytes(b"error"), Some(Value::Bool(false))) {
                let mut path = uploads
                    .get_bytes(b"basedir")
                    .map(Value::to_string_bytes)
                    .unwrap_or_default();
                path.push(b'/');
                path.extend_from_slice(&bytes);
                file = Value::String(path);
            }
        }
    }
    if unfiltered {
        return file;
    }
    apply_filters(ctx, "get_attached_file", file, &[Value::Int(attachment_id)])
}

fn property(post: &Value, name: &str) -> Value {
    match post {
        Value::Object { properties, .. } => properties
            .get_bytes(name.as_bytes())
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `wp-includes/post.php::wp_get_attachment_caption( $post_id = 0 )`.
pub fn wp_get_attachment_caption<C: AttachmentContext>(
    ctx: &mut C,
    post_id: i64,
) -> AttResult<C, Value> {
    let Some(post) = get_post(ctx, &Value::Int(post_id))? else {
        return Ok(Value::Bool(false));
    };
    if property(&post, "post_type") != text(b"attachment") {
        return Ok(Value::Bool(false));
    }
    let caption = property(&post, "post_excerpt");
    let id = property(&post, "ID");
    Ok(apply_filters(
        ctx,
        "wp_get_attachment_caption",
        caption,
        &[id],
    ))
}

/// `wp-includes/post.php::wp_get_attachment_metadata( $attachment_id = 0, $unfiltered = false )`.
pub fn wp_get_attachment_metadata<C: AttachmentContext>(
    ctx: &mut C,
    mut attachment_id: i64,
    unfiltered: bool,
) -> AttResult<C, Value> {
    if attachment_id == 0 {
        let Some(post) = get_post(ctx, &Value::Null)? else {
            return Ok(Value::Bool(false));
        };
        attachment_id = property(&post, "ID").to_int();
    }
    let data = ctx.get_post_meta_single(attachment_id, META_ATTACHMENT_METADATA);
    match &data {
        Value::Array(list) if !list.is_empty() => {}
        _ => return Ok(Value::Bool(false)),
    }
    if unfiltered {
        return Ok(data);
    }
    let data = apply_filters(
        ctx,
        "wp_get_attachment_metadata",
        data,
        &[Value::Int(attachment_id)],
    );
    let Value::Array(mut list) = data else {
        return Ok(Value::Bool(false));
    };
    let sizes = Key::from_bytes(b"sizes".to_vec());
    if list
        .get(&sizes)
        .is_some_and(|v| !matches!(v, Value::Array(_)))
    {
        list.insert(sizes, Value::Array(PhpArray::new()));
    }
    Ok(Value::Array(list))
}

fn extension_list<C: AttachmentContext>(
    ctx: &mut C,
    hook: &str,
    defaults: &[&str],
) -> Vec<Vec<u8>> {
    let mut list = PhpArray::new();
    for (i, ext) in defaults.iter().enumerate() {
        list.insert(Key::Int(i as i64), text(ext.as_bytes()));
    }
    match apply_filters(ctx, hook, Value::Array(list), &[]) {
        Value::Array(list) => list.iter().map(|(_, v)| v.to_string_bytes()).collect(),
        _ => Vec::new(),
    }
}

/// `wp-includes/post.php::wp_attachment_is( $type, $post = null )`.
pub fn wp_attachment_is<C: AttachmentContext>(
    ctx: &mut C,
    kind: &[u8],
    post: &Value,
) -> AttResult<C, bool> {
    let Some(post) = get_post(ctx, post)? else {
        return Ok(false);
    };
    let file = get_attached_file(ctx, property(&post, "ID").to_int(), false);
    if !file.to_bool() {
        return Ok(false);
    }
    let mime = property(&post, "post_mime_type").to_string_bytes();
    let mut prefix = kind.to_vec();
    prefix.push(b'/');
    if mime.starts_with(&prefix) {
        return Ok(true);
    }
    let allowed = ctx.allowed_mime_types();
    let pairs: Vec<(&str, &str)> = allowed
        .iter()
        .map(|(ext, mime)| (ext.as_str(), mime.as_str()))
        .collect();
    let Some((ext, _)) = check_filetype(&file.to_string_bytes(), &pairs) else {
        return Ok(false);
    };
    if ext.is_empty() || ext == b"0" {
        return Ok(false);
    }
    if mime != b"import" {
        return Ok(kind == ext.as_slice());
    }
    Ok(match kind {
        b"image" => ["jpg", "jpeg", "jpe", "gif", "png", "webp", "avif", "heic"]
            .iter()
            .any(|e| e.as_bytes() == ext.as_slice()),
        b"audio" => extension_list(ctx, "wp_audio_extensions", audio_extensions()).contains(&ext),
        b"video" => extension_list(ctx, "wp_video_extensions", video_extensions()).contains(&ext),
        _ => kind == ext.as_slice(),
    })
}
