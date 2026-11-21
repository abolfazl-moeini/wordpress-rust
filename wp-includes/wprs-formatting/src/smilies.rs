//! functions.php::smilies_init and formatting.php::convert_smilies and
//! translate_smiley. The `$wpsmiliestrans`/`$wp_smiliessearch` globals are
//! request state built on first use.
use crate::texturize::{DEFAULT_SPACES, TexturizeContext, spaces_regexp};
use std::sync::{Arc, LazyLock};
use wprs_hooks::apply_filters;
use wprs_php::pcre::{self, PcreError, SplitFlags};
use wprs_php::{Key, PhpArray, Value};

#[path = "smilies_table.rs"]
mod smilies_table;

#[derive(Debug, Default, Clone)]
pub struct SmiliesState {
    initialized: bool,
    data: Option<Arc<Smilies>>,
}

#[derive(Debug)]
struct Smilies {
    trans: Vec<(Vec<u8>, Vec<u8>)>,
    search: Vec<u8>,
}

static DEFAULT_SMILIES: LazyLock<Arc<Smilies>> =
    LazyLock::new(|| Arc::new(build(default_trans(), DEFAULT_SPACES)));

fn default_trans() -> Vec<(Vec<u8>, Vec<u8>)> {
    smilies_table::SMILIES
        .iter()
        .map(|(key, value)| (key.as_bytes().to_vec(), value.as_bytes().to_vec()))
        .collect()
}

pub trait SmiliesContext:
    TexturizeContext + crate::url::UrlContext + crate::escaping::EscapeContext
{
    fn smilies_state(&mut self) -> &mut SmiliesState;
    fn use_smilies(&mut self) -> bool;
    /// site_url(), for the `smilies_src` filter's third argument.
    fn site_url(&mut self) -> Vec<u8>;
    /// includes_url($path).
    fn includes_url(&mut self, path: &[u8]) -> Vec<u8>;
}

/// functions.php::smilies_init (run lazily, once per request).
fn init<C: SmiliesContext>(ctx: &mut C) {
    if ctx.smilies_state().initialized {
        return;
    }
    ctx.smilies_state().initialized = true;
    if !ctx.use_smilies() {
        return;
    }
    if !ctx.hooks().observes_filter("smilies") {
        ctx.hooks().record_unobserved_filter("smilies");
        let spaces = spaces_regexp(ctx);
        ctx.smilies_state().data = Some(if spaces == DEFAULT_SPACES {
            Arc::clone(&DEFAULT_SMILIES)
        } else {
            Arc::new(build(default_trans(), &spaces))
        });
        return;
    }
    let mut table = PhpArray::new();
    for (k, v) in smilies_table::SMILIES {
        table.insert(
            Key::from_bytes(k.as_bytes().to_vec()),
            Value::String(v.as_bytes().to_vec()),
        );
    }
    let Value::Array(table) = apply_filters(ctx, "smilies", Value::Array(table), &[]) else {
        return;
    };
    let trans: Vec<(Vec<u8>, Vec<u8>)> = table
        .iter()
        .map(|(k, v)| {
            let k = match k {
                Key::String(s) => s.clone(),
                Key::Int(n) => n.to_string().into_bytes(),
            };
            let v = match v {
                Value::String(s) => s.clone(),
                other => wprs_php::encode_stored(other).unwrap_or_default(),
            };
            (k, v)
        })
        .collect();
    if trans.is_empty() {
        return;
    }
    let spaces = spaces_regexp(ctx);
    ctx.smilies_state().data = Some(Arc::new(build(trans, &spaces)));
}

fn build(mut trans: Vec<(Vec<u8>, Vec<u8>)>, sp: &[u8]) -> Smilies {
    // krsort with string keys: descending byte order.
    trans.sort_by(|a, b| b.0.cmp(&a.0));
    let mut search = [b"/(?<=".as_slice(), sp, b"|^)"].concat();
    let mut subchar: Option<u8> = None;
    for (smiley, _) in &trans {
        let first = smiley.first().copied().unwrap_or_default();
        let rest = smiley.get(1..).unwrap_or_default();
        if subchar != Some(first) {
            if subchar.is_some() {
                search.extend_from_slice(&[b")(?=".as_slice(), sp, b"|$)"].concat());
                search.extend_from_slice(&[b"|(?<=".as_slice(), sp, b"|^)"].concat());
            }
            subchar = Some(first);
            search.extend(pcre::preg_quote(&[first], Some(b'/')));
            search.extend_from_slice(b"(?:");
        } else {
            search.push(b'|');
        }
        search.extend(pcre::preg_quote(rest, Some(b'/')));
    }
    search.extend_from_slice(&[b")(?=".as_slice(), sp, b"|$)/m"].concat());
    Smilies { trans, search }
}

/// formatting.php::convert_smilies.
pub fn convert_smilies<C: SmiliesContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, PcreError> {
    init(ctx);
    if !ctx.use_smilies() {
        return Ok(text.to_vec());
    }
    let Some(data) = ctx.smilies_state().data.clone() else {
        return Ok(text.to_vec());
    };
    let parts = pcre::preg_split(
        b"/(<[^>]*>)/U",
        text,
        SplitFlags {
            no_empty: false,
            delim_capture: true,
            limit: None,
        },
    )?;
    let mut ignore: Vec<u8> = Vec::new();
    let mut output = Vec::new();
    for content in parts {
        let mut content = content;
        if ignore.is_empty()
            && let Some(groups) =
                pcre::preg_match(b"/^<(code|pre|style|script|textarea)[^>]*>/", &content)?
            && let Some(Some((s, e))) = groups.get(1)
        {
            ignore = content[*s..*e].to_vec();
        }
        if ignore.is_empty() && !content.is_empty() && content[0] != b'<' {
            let mut replacements: Vec<Vec<u8>> = Vec::new();
            let (_, _) = pcre::preg_replace_callback(
                &data.search,
                &content,
                None,
                |subject, groups, out| {
                    let (s, e) = groups[0].expect("whole match");
                    out.extend_from_slice(&subject[s..e]);
                    replacements.push(subject[s..e].to_vec());
                },
            )?;
            // translate_smiley needs the request context; rebuild with results.
            let mut index = 0;
            let mut translated = Vec::new();
            for matched in &replacements {
                translated.push(translate(ctx, &data.trans, matched)?);
            }
            content = pcre::preg_replace_callback(&data.search, &content, None, |_, _, out| {
                out.extend_from_slice(&translated[index]);
                index += 1;
            })?
            .0;
        }
        if !ignore.is_empty() && content == [b"</".as_slice(), &ignore, b">"].concat() {
            ignore.clear();
        }
        output.extend_from_slice(&content);
    }
    Ok(output)
}

/// formatting.php::translate_smiley.
fn translate<C: SmiliesContext>(
    ctx: &mut C,
    trans: &[(Vec<u8>, Vec<u8>)],
    matched: &[u8],
) -> Result<Vec<u8>, PcreError> {
    let start = matched
        .iter()
        .position(|c| !b" \t\n\r\0\x0b".contains(c))
        .unwrap_or(matched.len());
    let end = matched
        .iter()
        .rposition(|c| !b" \t\n\r\0\x0b".contains(c))
        .map_or(start, |i| i + 1);
    let smiley = &matched[start..end];
    let img = trans
        .iter()
        .find(|(k, _)| k == smiley)
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    let ext = pcre::preg_match(b"/\\.([^.]+)$/", &img)?
        .and_then(|g| g.get(1).copied().flatten())
        .map(|(s, e)| img[s..e].to_ascii_lowercase());
    let image = ext.is_some_and(|e| {
        [
            b"jpg".as_slice(),
            b"jpeg",
            b"jpe",
            b"gif",
            b"png",
            b"webp",
            b"avif",
        ]
        .contains(&e.as_slice())
    });
    if !image {
        return Ok(img);
    }
    let path = [b"images/smilies/".as_slice(), &img].concat();
    let src = ctx.includes_url(&path);
    let site = ctx.site_url();
    let src = match apply_filters(
        ctx,
        "smilies_src",
        Value::String(src),
        &[Value::String(img.clone()), Value::String(site)],
    ) {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    let src = match crate::url::esc_url(
        ctx,
        Value::String(src),
        Value::Null,
        Value::String(b"display".to_vec()),
    ) {
        Ok(Value::String(s)) => s,
        _ => return Err(PcreError::Match("esc_url".into())),
    };
    let alt = match crate::escaping::esc_attr(ctx, smiley) {
        Ok(Value::String(s)) => s,
        _ => return Err(PcreError::Match("esc_attr".into())),
    };
    Ok([
        b"<img src=\"".as_slice(),
        &src,
        b"\" alt=\"",
        &alt,
        b"\" class=\"wp-smiley\" style=\"height: 1em; max-height: 1em;\" />",
    ]
    .concat())
}
