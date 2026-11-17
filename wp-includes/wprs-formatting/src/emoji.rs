//! formatting.php::wp_encode_emoji and wp_staticize_emoji.
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::Value;
use wprs_php::pcre::{self, PcreError, SplitFlags};

#[path = "emoji_list.rs"]
mod emoji_list;

#[derive(Debug)]
pub enum EmojiError {
    Pcre(PcreError),
    Unsupported(&'static str),
}

impl From<PcreError> for EmojiError {
    fn from(e: PcreError) -> Self {
        Self::Pcre(e)
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// PHP str_replace for one search/replace pair.
fn str_replace(search: &[u8], replace: &[u8], subject: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// html_entity_decode( $emojum ) for a `_wp_emoji_list` entry. Every entry is
/// a run of `&#xHEX;` references to code points that HTML 4.01 decoding
/// allows (checked against the pinned PHP when emoji_list.rs was generated),
/// so decoding is each code point's UTF-8 encoding.
fn decode(entry: &str) -> Vec<u8> {
    let mut out = String::new();
    for part in entry.split(';').filter(|p| !p.is_empty()) {
        let hex = part.strip_prefix("&#x").expect("generated emoji entity");
        let cp = u32::from_str_radix(hex, 16).expect("generated emoji entity");
        out.push(char::from_u32(cp).expect("generated emoji entity"));
    }
    out.into_bytes()
}

/// formatting.php::wp_encode_emoji. Every partial decodes to bytes >= 0x80
/// only (checked when emoji_list.rs was generated), so the unanchored
/// `preg_replace( "/$emoji_char/", ... )` without the u modifier is a plain
/// byte-literal replace-all.
pub fn wp_encode_emoji(content: &[u8]) -> Vec<u8> {
    let mut content = content.to_vec();
    for emojum in emoji_list::PARTIALS {
        let emoji_char = decode(emojum);
        if contains(&content, &emoji_char) {
            content = str_replace(&emoji_char, emojum.as_bytes(), &content);
        }
    }
    content
}

fn filtered_string<C: HookContext>(
    ctx: &mut C,
    name: &str,
    default: &[u8],
) -> Result<Vec<u8>, EmojiError> {
    match apply_filters(ctx, name, Value::String(default.to_vec()), &[]) {
        Value::String(s) => Ok(s),
        _ => Err(EmojiError::Unsupported(
            "non-string emoji_url or emoji_ext filter result",
        )),
    }
}

/// formatting.php::wp_staticize_emoji.
pub fn wp_staticize_emoji<C: HookContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, EmojiError> {
    let mut text = text.to_vec();
    if !contains(&text, b"&#x") {
        // mb_check_encoding( $text, 'ASCII' ) || ! preg_match( '/[^\x00-\x7F]/', $text ).
        if text.is_ascii() {
            return Ok(text);
        }
        let encoded_text = wp_encode_emoji(&text);
        if encoded_text == text {
            return Ok(encoded_text);
        }
        text = encoded_text;
    }

    // $possible_emoji keeps the ENTITIES order; the entries are unique.
    let possible_emoji: Vec<(&str, Vec<u8>)> = emoji_list::ENTITIES
        .iter()
        .filter(|e| contains(&text, e.as_bytes()))
        .map(|e| (*e, decode(e)))
        .collect();
    if possible_emoji.is_empty() {
        return Ok(text);
    }

    let cdn_url = filtered_string(
        ctx,
        "emoji_url",
        b"https://s.w.org/images/core/emoji/17.0.2/72x72/",
    )?;
    let ext = filtered_string(ctx, "emoji_ext", b".png")?;

    let textarr = pcre::preg_split(
        b"/(<.*>)/U",
        &text,
        SplitFlags {
            no_empty: false,
            delim_capture: true,
            limit: None,
        },
    )?;

    let mut ignore_block_element: Vec<u8> = Vec::new();
    let mut output = Vec::new();
    for content in textarr {
        let mut content = content;
        if ignore_block_element.is_empty()
            && let Some(groups) =
                pcre::preg_match(b"/^<(code|pre|style|script|textarea)>/", &content)?
            && let Some(Some((s, e))) = groups.get(1)
        {
            ignore_block_element = content[*s..*e].to_vec();
        }

        if ignore_block_element.is_empty()
            && !content.is_empty()
            && content[0] != b'<'
            && contains(&content, b"&#x")
        {
            for (emojum, emoji_char) in &possible_emoji {
                if !contains(&content, emojum.as_bytes()) {
                    continue;
                }
                let file = str_replace(b";&#x", b"-", emojum.as_bytes());
                let file = str_replace(b"&#x", b"", &file);
                let file = str_replace(b";", b"", &file);

                let mut entity = b"<img src=\"".to_vec();
                entity.extend_from_slice(&cdn_url);
                entity.extend_from_slice(&file);
                entity.extend_from_slice(&ext);
                entity.extend_from_slice(b"\" alt=\"");
                entity.extend_from_slice(emoji_char);
                entity.extend_from_slice(
                    b"\" class=\"wp-smiley\" style=\"height: 1em; max-height: 1em;\" />",
                );

                content = str_replace(emojum.as_bytes(), &entity, &content);
            }
        }

        if !ignore_block_element.is_empty() {
            let mut close = b"</".to_vec();
            close.extend_from_slice(&ignore_block_element);
            close.push(b'>');
            if content == close {
                ignore_block_element.clear();
            }
        }

        output.extend_from_slice(&content);
    }

    Ok(str_replace(b"&#xfe0f;", b"", &output))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values produced by the pinned PHP wp_encode_emoji.
    #[test]
    fn encode_matches_pinned_php() {
        assert_eq!(
            wp_encode_emoji("café 😀 x ❤\u{fe0f} 👨\u{200d}👩".as_bytes()),
            b"caf\xc3\xa9 &#x1f600; x &#x2764;&#xfe0f; &#x1f468;&#x200d;&#x1f469;".to_vec()
        );
        assert_eq!(
            wp_encode_emoji("© 2026 🇦🇺".as_bytes()),
            "© 2026 &#x1f1e6;&#x1f1fa;".as_bytes().to_vec()
        );
    }

    #[test]
    fn decode_entry() {
        assert_eq!(decode("&#x2764;&#xfe0f;"), "❤\u{fe0f}".as_bytes().to_vec());
    }
}
