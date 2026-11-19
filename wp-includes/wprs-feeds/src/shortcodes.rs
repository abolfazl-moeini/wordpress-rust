//! wp-includes/shortcodes.php and the supported media.php callbacks.
//! Registered callbacks without a faithful port fail explicitly.
use super::{bytes, esc_attr, esc_url, field, text};
use crate::{FeedContext, FeedError, unsupported};
use std::collections::HashMap;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value, pcre};

#[derive(Debug, Default)]
pub struct State {
    pub prefixed_ids: HashMap<Vec<u8>, i64>,
    /// gallery_shortcode()'s `static $instance`.
    pub gallery_instance: i64,
    /// wp_audio_shortcode()'s `static $instance`.
    pub audio_instance: i64,
}
fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}
fn group<'a>(s: &'a [u8], g: &pcre::Groups, i: usize) -> &'a [u8] {
    g.get(i).copied().flatten().map_or(b"", |(a, b)| &s[a..b])
}
fn trim(s: &[u8]) -> Vec<u8> {
    let whitespace = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 11);
    let a = s.iter().position(|b| !whitespace(b)).unwrap_or(s.len());
    let b = s.iter().rposition(|b| !whitespace(b)).map_or(a, |i| i + 1);
    s[a..b].to_vec()
}
/// get_shortcode_regex: the six source capture groups, including the
/// intentionally non-recursive enclosing-shortcode expression.
pub fn get_shortcode_regex(tags: &[Vec<u8>]) -> Vec<u8> {
    let tags = tags
        .iter()
        .map(|s| pcre::preg_quote(s, Some(b'~')))
        .collect::<Vec<_>>()
        .join(&b"|"[..]);
    [br"~\[(\[?)(".as_slice(), &tags, br")(?![\w-])([^\]\/]*(?:\/(?!\])[^\]\/]*)*?)(?:(\/)\]|\](?:([^\[]*+(?:\[(?!\/\2\])[^\[]*+)*+)\[\/\2\])?)(\]?)~"].concat()
}
fn present<C: FeedContext>(ctx: &C, input: &[u8]) -> Result<Vec<Vec<u8>>, FeedError> {
    let found = pcre::preg_match_all(br"@\[([^<>&/\[\]\x00-\x20=]++)@", input)?;
    Ok(
        wprs_formatting::texturize::TexturizeContext::shortcode_tags(ctx)
            .into_iter()
            .filter(|t| found.iter().any(|g| group(input, g, 1) == t))
            .collect(),
    )
}
/// PHP stripcslashes(), including octal, hex and unknown escapes.
fn stripcslashes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' || i + 1 == s.len() {
            out.push(s[i]);
            i += 1;
            continue;
        }
        i += 1;
        let c = s[i];
        if (b'0'..=b'7').contains(&c) {
            let mut n = 0u16;
            let mut count = 0;
            while i < s.len() && count < 3 && (b'0'..=b'7').contains(&s[i]) {
                n = n * 8 + u16::from(s[i] - b'0');
                i += 1;
                count += 1;
            }
            out.push(n as u8);
            continue;
        }
        if c == b'x' {
            let mut n = 0;
            let mut count = 0;
            while i + 1 < s.len() && count < 2 && s[i + 1].is_ascii_hexdigit() {
                i += 1;
                n = n * 16 + (s[i] as char).to_digit(16).unwrap() as u8;
                count += 1;
            }
            if count > 0 {
                out.push(n);
                i += 1;
                continue;
            }
        }
        out.push(match c {
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'a' => 7,
            b'b' => 8,
            b'f' => 12,
            b'v' => 11,
            _ => c,
        });
        i += 1;
    }
    out
}
pub fn shortcode_parse_atts(input: &[u8]) -> Result<PhpArray, FeedError> {
    let input = pcre::preg_replace(br"/[\x{00a0}\x{200b}]+/u", b" ", input, None)?.0;
    let pattern=br#"/([\w-]+)\s*=\s*"([^"]*)"(?:\s|$)|([\w-]+)\s*=\s*'([^']*)'(?:\s|$)|([\w-]+)\s*=\s*([^\s'"]+)(?:\s|$)|"([^"]*)"(?:\s|$)|'([^']*)'(?:\s|$)|(\S+)(?:\s|$)/"#;
    let mut atts = PhpArray::new();
    let mut next = 0;
    for g in pcre::preg_match_all(pattern, &input)? {
        let named = [1, 3, 5]
            .into_iter()
            .find(|&i| !group(&input, &g, i).is_empty() && group(&input, &g, i) != b"0");
        let (k, v) = if let Some(i) = named {
            (
                Key::from_bytes(group(&input, &g, i).to_ascii_lowercase()),
                group(&input, &g, i + 1),
            )
        } else {
            let i = if !group(&input, &g, 7).is_empty() {
                7
            } else if !group(&input, &g, 8).is_empty() {
                8
            } else if g.get(9).is_some_and(Option::is_some) {
                9
            } else {
                continue;
            };
            let k = Key::Int(next);
            next += 1;
            (k, group(&input, &g, i))
        };
        let mut v = stripcslashes(v);
        if v.contains(&b'<') && pcre::preg_match(br"/^[^<]*+(?:<[^>]*+>[^<]*+)*+$/", &v)?.is_none()
        {
            v.clear();
        }
        atts.insert(k, text(&v));
    }
    Ok(atts)
}
pub fn shortcode_atts<C: FeedContext>(
    ctx: &mut C,
    pairs: PhpArray,
    atts: &PhpArray,
    shortcode: &str,
) -> Result<PhpArray, FeedError> {
    let mut out = PhpArray::new();
    for (k, v) in pairs.iter() {
        out.insert(k.clone(), atts.get(k).unwrap_or(v).clone());
    }
    let out = if shortcode.is_empty() {
        Value::Array(out)
    } else {
        apply_filters(
            ctx,
            &format!("shortcode_atts_{shortcode}"),
            Value::Array(out),
            &[
                Value::Array(pairs),
                Value::Array(atts.clone()),
                text(shortcode.as_bytes()),
            ],
        )
    };
    match out {
        Value::Array(a) => Ok(a),
        _ => unsupported("non-array shortcode_atts filter result"),
    }
}
fn matches<C: FeedContext>(
    ctx: &mut C,
    input: &[u8],
    tags: &[Vec<u8>],
    strip: bool,
    state: &mut Option<&mut State>,
) -> Result<Vec<u8>, FeedError> {
    let mut out = Vec::new();
    let mut last = 0;
    for g in pcre::preg_match_all(&get_shortcode_regex(tags), input)? {
        let (start, end) = g[0].unwrap();
        out.extend(&input[last..start]);
        last = end;
        if group(input, &g, 1) == b"[" && group(input, &g, 6) == b"]" {
            out.extend(&input[start + 1..end - 1]);
            continue;
        }
        if strip {
            out.extend(group(input, &g, 1));
            out.extend(group(input, &g, 6));
            continue;
        }
        let tag = group(input, &g, 2);
        let atts = shortcode_parse_atts(group(input, &g, 3))?;
        let mut captures = PhpArray::new();
        let last_group = g.iter().rposition(Option::is_some).unwrap_or(0);
        for i in 0..=last_group {
            captures.insert(Key::Int(i as i64), text(group(input, &g, i)));
        }
        let args = [
            text(tag),
            Value::Array(atts.clone()),
            Value::Array(captures),
        ];
        let pre = apply_filters(ctx, "pre_do_shortcode_tag", Value::Bool(false), &args);
        if pre != Value::Bool(false) {
            out.extend(callback_output(&pre)?);
            continue;
        }
        let content = g.get(5).copied().flatten().map(|(a, b)| &input[a..b]);
        let rendered = match tag {
            b"caption" | b"wp_caption" => {
                img_caption_shortcode(ctx, atts, content.unwrap_or(b""), state)?
            }
            b"gallery" => match gallery(ctx, &atts, state) {
                Some(rendered) => rendered?,
                None => {
                    return unsupported(
                        "gallery shortcode: attachment-image/link helpers are theme-owned",
                    );
                }
            },
            b"audio" => audio_shortcode(ctx, &atts, content, state)?,
            b"video" => video_shortcode(ctx, &atts)?,
            _ => {
                return unsupported(format!(
                    "[{}] shortcode callback",
                    String::from_utf8_lossy(tag)
                ));
            }
        };
        let output = [group(input, &g, 1), &rendered, group(input, &g, 6)].concat();
        out.extend(callback_output(&apply_filters(
            ctx,
            "do_shortcode_tag",
            text(&output),
            &args,
        ))?);
    }
    out.extend(&input[last..]);
    Ok(out)
}
/// HTML placeholders use exactly the source's two-stage entity normalization.
/// KSES for quoted shortcode attributes is deliberately not approximated.
pub fn do_shortcodes_in_html_tags<C: FeedContext>(
    _ctx: &mut C,
    input: &[u8],
    ignore_html: bool,
    tags: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    let input = super::replace(
        &super::replace(input, b"&#91;", b"&#091;"),
        b"&#93;",
        b"&#093;",
    );
    let mut parts = wprs_formatting::autop::html_split(&input)?;
    for part in &mut parts {
        if part.first() != Some(&b'<') {
            continue;
        }
        let open = part.contains(&b'[');
        let close = part.contains(&b']');
        if !open && !close {
            continue;
        }
        if open
            && close
            && !ignore_html
            && !part.starts_with(b"<!--")
            && !part.starts_with(b"<![CDATA[")
            && !pcre::preg_match_all(&get_shortcode_regex(tags), part)?.is_empty()
        {
            return unsupported(
                "shortcodes in HTML attributes: wp_kses_attr_parse/wp_kses_one_attr",
            );
        }
        *part = super::replace(&super::replace(part, b"[", b"&#91;"), b"]", b"&#93;");
    }
    Ok(parts.concat())
}
pub fn unescape_invalid_shortcodes(input: &[u8]) -> Vec<u8> {
    super::replace(&super::replace(input, b"&#91;", b"["), b"&#93;", b"]")
}
/// gallery_shortcode() through the host, with its `static $instance`
/// kept in the request's shortcode state.
fn gallery<C: FeedContext>(
    ctx: &mut C,
    atts: &PhpArray,
    state: &mut Option<&mut State>,
) -> Option<Result<Vec<u8>, FeedError>> {
    let instance = match state {
        Some(state) => {
            state.gallery_instance += 1;
            state.gallery_instance
        }
        None => {
            ctx.feed_state().shortcodes.gallery_instance += 1;
            ctx.feed_state().shortcodes.gallery_instance
        }
    };
    ctx.gallery_shortcode(atts, instance)
}

pub fn do_shortcode<C: FeedContext>(
    ctx: &mut C,
    input: &[u8],
    ignore_html: bool,
) -> Result<Vec<u8>, FeedError> {
    do_shortcode_inner(ctx, input, ignore_html, &mut None)
}
/// Host integration supplies the same request-owned state for every content
/// filter invocation, including query-loop posts and nested captions.
pub fn do_shortcode_with_state<C: FeedContext>(
    ctx: &mut C,
    input: &[u8],
    ignore_html: bool,
    state: &mut State,
) -> Result<Vec<u8>, FeedError> {
    do_shortcode_inner(ctx, input, ignore_html, &mut Some(state))
}
fn do_shortcode_inner<C: FeedContext>(
    ctx: &mut C,
    input: &[u8],
    ignore_html: bool,
    state: &mut Option<&mut State>,
) -> Result<Vec<u8>, FeedError> {
    if !input.contains(&b'[') {
        return Ok(input.to_vec());
    }
    let tags = present(ctx, input)?;
    if tags.is_empty() {
        return Ok(input.to_vec());
    }
    let input = do_shortcodes_in_html_tags(ctx, input, ignore_html, &tags)?;
    Ok(unescape_invalid_shortcodes(&matches(
        ctx, &input, &tags, false, state,
    )?))
}
pub fn strip_shortcodes<C: FeedContext>(ctx: &mut C, input: &[u8]) -> Result<Vec<u8>, FeedError> {
    if !input.contains(&b'[') {
        return Ok(input.to_vec());
    }
    let registered = wprs_formatting::texturize::TexturizeContext::shortcode_tags(ctx);
    if registered.is_empty() {
        return Ok(input.to_vec());
    }
    let mut names = PhpArray::new();
    for (i, name) in registered.iter().enumerate() {
        names.insert(Key::Int(i as i64), text(name));
    }
    let Value::Array(names) = apply_filters(
        ctx,
        "strip_shortcodes_tagnames",
        Value::Array(names),
        &[text(input)],
    ) else {
        return unsupported("non-array strip_shortcodes_tagnames filter result");
    };
    let found = pcre::preg_match_all(br"@\[([^<>&/\[\]\x00-\x20=]++)@", input)?;
    let tags = names
        .iter()
        .map(|(_, v)| bytes(v))
        .filter(|t| found.iter().any(|g| group(input, g, 1) == t))
        .collect::<Vec<_>>();
    if tags.is_empty() {
        return Ok(input.to_vec());
    }
    let input = do_shortcodes_in_html_tags(ctx, input, true, &tags)?;
    Ok(unescape_invalid_shortcodes(&matches(
        ctx, &input, &tags, true, &mut None,
    )?))
}
fn class<C: FeedContext>(ctx: &mut C, input: &[u8]) -> Result<Vec<u8>, FeedError> {
    let s = pcre::preg_replace(br"/%[a-fA-F0-9]{2}/", b"", input, None)?.0;
    let s = pcre::preg_replace(br"/[^A-Za-z0-9_-]/", b"", &s, None)?.0;
    Ok(bytes(&apply_filters(
        ctx,
        "sanitize_html_class",
        text(&s),
        &[text(input), text(b"")],
    )))
}
fn img_caption_shortcode<C: FeedContext>(
    ctx: &mut C,
    mut attr: PhpArray,
    content: &[u8],
    state: &mut Option<&mut State>,
) -> Result<Vec<u8>, FeedError> {
    let mut content = content.to_vec();
    if !attr
        .get(&key("caption"))
        .is_some_and(|v| !matches!(v, Value::Null))
    {
        if let Some(g) = pcre::preg_match(
            br"#((?:<a [^>]+>\s*)?<img [^>]+>(?:\s*</a>)?)(.*)#is",
            &content,
        )? {
            attr.insert(key("caption"), text(&trim(group(&content, &g, 2))));
            content = group(&content, &g, 1).to_vec();
        }
    } else if attr
        .get(&key("caption"))
        .is_some_and(|v| bytes(v).contains(&b'<'))
    {
        return unsupported("caption attribute HTML: wp_kses post policy");
    }
    let output = apply_filters(
        ctx,
        "img_caption_shortcode",
        text(b""),
        &[Value::Array(attr.clone()), text(&content)],
    );
    if output.to_bool() {
        return callback_output(&output);
    }
    let mut defaults = PhpArray::new();
    for (k, v) in [
        ("id", b"".as_slice()),
        ("caption_id", b""),
        ("align", b"alignnone"),
        ("width", b""),
        ("caption", b""),
        ("class", b""),
    ] {
        defaults.insert(key(k), text(v));
    }
    let mut atts = shortcode_atts(ctx, defaults, &attr, "caption")?;
    let width = atts.get(&key("width")).map_or(0, Value::to_int);
    atts.insert(key("width"), Value::Int(width));
    let caption = atts.get(&key("caption")).cloned().unwrap_or(Value::Null);
    if width < 1 || !caption.to_bool() {
        return Ok(content);
    }
    let mut id = Vec::new();
    let mut caption_id = Vec::new();
    let mut describedby = Vec::new();
    let mut unique = Vec::new();
    if atts.get(&key("id")).is_some_and(Value::to_bool) {
        let value = class(ctx, &bytes(atts.get(&key("id")).unwrap()))?;
        atts.insert(key("id"), text(&value));
        unique = unique_id(state, &value)?;
        id = [b"id=\"".as_slice(), &esc_attr(ctx, &unique)?, b"\" "].concat();
    }
    let caption_value = if atts.get(&key("caption_id")).is_some_and(Value::to_bool) {
        let value = class(ctx, &bytes(atts.get(&key("caption_id")).unwrap()))?;
        atts.insert(key("caption_id"), text(&value));
        unique_id(state, &value)?
    } else if !unique.is_empty() {
        [b"caption-".as_slice(), &super::replace(&unique, b"_", b"-")].concat()
    } else {
        Vec::new()
    };
    if !caption_value.is_empty() && caption_value != b"0" {
        let escaped = esc_attr(ctx, &caption_value)?;
        caption_id = [b"id=\"".as_slice(), &escaped, b"\" "].concat();
        describedby = [b"aria-describedby=\"".as_slice(), &escaped, b"\" "].concat();
    }
    if ctx
        .hooks()
        .has("current_theme_supports-html5", None, None)
        .to_bool()
    {
        return unsupported("current_theme_supports-html5 callbacks");
    }
    if !ctx.is_block_theme() {
        return unsupported("classic theme caption HTML5 support");
    }
    let classes = trim(
        &[
            b"wp-caption ".as_slice(),
            &bytes(atts.get(&key("align")).unwrap()),
            b" ",
            &bytes(atts.get(&key("class")).unwrap()),
        ]
        .concat(),
    );
    let width = apply_filters(
        ctx,
        "img_caption_shortcode_width",
        Value::Int(width),
        &[Value::Array(atts.clone()), text(&content)],
    );
    let style = if width.to_bool() {
        format!("style=\"width: {}px\" ", width.to_int()).into_bytes()
    } else {
        Vec::new()
    };
    let content = do_shortcode_inner(ctx, &content, false, state)?;
    Ok([
        b"<figure ".as_slice(),
        &id,
        &describedby,
        &style,
        b"class=\"",
        &esc_attr(ctx, &classes)?,
        b"\">",
        &content,
        b"<figcaption ",
        &caption_id,
        b"class=\"wp-caption-text\">",
        &bytes(&caption),
        b"</figcaption></figure>",
    ]
    .concat())
}
/// wp_video_shortcode() without named attributes: no source, so the
/// post's attached video; none means null output. Rendering an attached
/// video (mediaelement) refuses.
fn video_shortcode<C: FeedContext>(ctx: &mut C, atts: &PhpArray) -> Result<Vec<u8>, FeedError> {
    if atts
        .iter()
        .any(|(k, v)| matches!(k, Key::String(_)) && v.to_bool())
    {
        return unsupported("video shortcode named attributes/mediaelement rendering");
    }
    for hook in ["wp_video_shortcode_override", "shortcode_atts_video"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let id = ctx
        .feed_state()
        .post
        .as_ref()
        .map_or(0, |p| Value::String(field(p, "ID")).to_int());
    let prefix = ctx.table_prefix();
    let rows = ctx.query_rows(&format!("SELECT ID FROM {prefix}posts WHERE post_parent = {id} AND post_type = 'attachment' AND post_status = 'inherit' AND post_mime_type LIKE 'video/%' LIMIT 1"))?;
    if rows.is_empty() {
        Ok(Vec::new())
    } else {
        unsupported("video shortcode attached-media/mediaelement rendering")
    }
}

/// wp_audio_shortcode( $attr, $content ). A source of an audio type renders
/// the mediaelement markup and enqueues its assets through the host;
/// rendering the post's attached audio refuses.
fn audio_shortcode<C: FeedContext>(
    ctx: &mut C,
    attr: &PhpArray,
    _content: Option<&[u8]>,
    state: &mut Option<&mut State>,
) -> Result<Vec<u8>, FeedError> {
    let post_id = ctx
        .feed_state()
        .post
        .as_ref()
        .map_or(0, |p| Value::String(field(p, "ID")).to_int());
    let instance = match state {
        Some(state) => {
            state.audio_instance += 1;
            state.audio_instance
        }
        None => {
            ctx.feed_state().shortcodes.audio_instance += 1;
            ctx.feed_state().shortcodes.audio_instance
        }
    };
    for hook in [
        "wp_audio_shortcode_override",
        "wp_audio_extensions",
        "mime_types",
        "wp_audio_shortcode_library",
        "wp_audio_shortcode_class",
        "wp_mediaelement_fallback",
        "wp_audio_shortcode",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let types = ["mp3", "ogg", "flac", "m4a", "wav"];
    let mut defaults = PhpArray::new();
    for (name, value) in [
        ("src", ""),
        ("loop", ""),
        ("autoplay", ""),
        ("muted", "false"),
        ("preload", "none"),
        ("class", "wp-audio-shortcode"),
        ("style", "width: 100%;"),
    ] {
        defaults.insert(key(name), text(value.as_bytes()));
    }
    for ext in types {
        defaults.insert(key(ext), text(b""));
    }
    let atts = shortcode_atts(ctx, defaults, attr, "audio")?;
    let get = |name: &str| atts.get(&key(name)).cloned().unwrap_or(Value::Null);
    let filetype =
        |value: &[u8]| wprs_media::mime::check_filetype(value, wprs_media::mime::MIME_TYPES);
    let mut sources: Vec<&str> = types.to_vec();
    let mut primary = false;
    let src = get("src");
    if src.to_bool() {
        let src = bytes(&src);
        let ext = filetype(&src).map(|(e, _)| e.to_ascii_lowercase());
        if !ext.is_some_and(|e| types.iter().any(|t| t.as_bytes() == e)) {
            let href = esc_url(ctx, &src)?;
            let label = match wprs_formatting::escaping::esc_html(ctx, &src) {
                Ok(v) => bytes(&v),
                Err(e) => return unsupported(e.to_string()),
            };
            return Ok([
                b"<a class=\"wp-embedded-audio\" href=\"".as_slice(),
                &href,
                b"\">",
                &label,
                b"</a>",
            ]
            .concat());
        }
        primary = true;
        sources.insert(0, "src");
    } else {
        for ext in types {
            let value = get(ext);
            if value.to_bool()
                && filetype(&bytes(&value))
                    .is_some_and(|(e, _)| e.to_ascii_lowercase() == ext.as_bytes())
            {
                primary = true;
            }
        }
    }
    if !primary {
        let prefix = ctx.table_prefix();
        let rows = ctx.query_rows(&format!("SELECT ID FROM {prefix}posts WHERE post_parent = {post_id} AND post_type = 'attachment' AND post_status = 'inherit' AND post_mime_type LIKE 'audio/%' LIMIT 1"))?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        return unsupported("audio shortcode for attached audio");
    }
    // 'mediaelement' === $library && did_action( 'init' ).
    ctx.enqueue_mediaelement()?;
    let validate = |value: &Value| match value {
        Value::String(s) if s.eq_ignore_ascii_case(b"false") => false,
        other => other.to_bool(),
    };
    let mut attrs: Vec<Vec<u8>> = Vec::new();
    attrs.push(
        [
            b"class=\"".as_slice(),
            &esc_attr(ctx, &bytes(&get("class")))?,
            b"\"",
        ]
        .concat(),
    );
    let id = format!("audio-{post_id}-{instance}");
    attrs.push([b"id=\"".as_slice(), &esc_attr(ctx, id.as_bytes())?, b"\""].concat());
    for name in ["loop", "autoplay", "muted"] {
        if validate(&get(name)) {
            attrs.push(name.as_bytes().to_vec());
        }
    }
    let preload = get("preload");
    if preload.to_bool() {
        let preload = bytes(&preload);
        if matches!(preload.as_slice(), b"none" | b"metadata" | b"auto") {
            attrs.push([b"preload=\"".as_slice(), &esc_attr(ctx, &preload)?, b"\""].concat());
        }
    }
    attrs.push(
        [
            b"style=\"".as_slice(),
            &esc_attr(ctx, &bytes(&get("style")))?,
            b"\"",
        ]
        .concat(),
    );
    let mut html = [
        b"<audio ".as_slice(),
        &attrs.join(&b' '),
        b" controls=\"controls\">",
    ]
    .concat();
    let mut fileurl = Vec::new();
    for fallback in sources {
        let value = get(fallback);
        if !value.to_bool() {
            continue;
        }
        let value = bytes(&value);
        if fileurl.is_empty() || fileurl == b"0" {
            fileurl = value.clone();
        }
        let mime = filetype(&value).map_or("", |(_, t)| t);
        let url = match wprs_formatting::query_arg::add_query_arg(
            ctx,
            &[(b"_".to_vec(), Value::Int(instance))],
            &value,
        ) {
            Ok(url) => url,
            Err(e) => return unsupported(e.to_string()),
        };
        let url = esc_url(ctx, &url)?;
        html.extend(b"<source type=\"");
        html.extend(mime.as_bytes());
        html.extend(b"\" src=\"");
        html.extend(&url);
        html.extend(b"\" />");
    }
    // wp_mediaelement_fallback( $fileurl ).
    let fallback = esc_url(ctx, &fileurl)?;
    html.extend(b"<a href=\"");
    html.extend(&fallback);
    html.extend(b"\">");
    html.extend(&fallback);
    html.extend(b"</a></audio>");
    Ok(html)
}

fn unique_id(state: &mut Option<&mut State>, prefix: &[u8]) -> Result<Vec<u8>, FeedError> {
    let Some(state) = state.as_deref_mut() else {
        return unsupported("caption unique IDs: host must supply request-owned shortcode State");
    };
    let count = state.prefixed_ids.entry(prefix.to_vec()).or_default();
    *count += 1;
    if *count == 1 {
        Ok(prefix.to_vec())
    } else {
        Ok([prefix, b"-", count.to_string().as_bytes()].concat())
    }
}

fn callback_output(value: &Value) -> Result<Vec<u8>, FeedError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        _ => unsupported("shortcode callback output requiring PHP string coercion"),
    }
}
