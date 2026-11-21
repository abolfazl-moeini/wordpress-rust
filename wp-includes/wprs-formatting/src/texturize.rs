//! formatting.php::wptexturize, wptexturize_primes, _wptexturize_pushpop_element,
//! wp_spaces_regexp and the split/shortcode regex builders, with the pinned
//! English translations. `$wp_cockneyreplace` overrides are not ported.
use std::sync::LazyLock;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::pcre::{self, PcreError, SplitFlags};
use wprs_php::{PhpArray, Value};

/// PHP's per-request statics: the run_wptexturize decision and the
/// wp_spaces_regexp value are computed on first use.
#[derive(Debug, Default, Clone)]
pub struct TexturizeState {
    run: Option<bool>,
    spaces: Option<Vec<u8>>,
}

pub trait TexturizeContext: HookContext {
    fn texturize_state(&mut self) -> &mut TexturizeState;
    /// `array_keys($shortcode_tags)` in registration order.
    fn shortcode_tags(&self) -> Vec<Vec<u8>>;
}

/// The core shortcodes registered on a default site, in order.
pub const CORE_SHORTCODES: &[&str] = &[
    "wp_caption",
    "caption",
    "gallery",
    "playlist",
    "audio",
    "video",
    "embed",
];

const OPEN_Q: &[u8] = b"<!--oq-->";
const OPEN_SQ: &[u8] = b"<!--osq-->";
const APOS_FLAG: &[u8] = b"<!--apos-->";
const APOS: &[u8] = b"&#8217;";
const PRIME: &[u8] = b"&#8242;";
const DOUBLE_PRIME: &[u8] = b"&#8243;";
const OPENING_QUOTE: &[u8] = b"&#8220;";
const CLOSING_QUOTE: &[u8] = b"&#8221;";
const OPENING_SINGLE: &[u8] = b"&#8216;";
const CLOSING_SINGLE: &[u8] = b"&#8217;";
const EN_DASH: &[u8] = b"&#8211;";
const EM_DASH: &[u8] = b"&#8212;";
const NO_TEXTURIZE_TAGS: &[&str] = &["pre", "code", "kbd", "style", "script", "tt"];
const NO_TEXTURIZE_SHORTCODES: &[&str] = &["code"];
const COCKNEY: &[&str] = &[
    "'tain't", "'twere", "'twas", "'tis", "'twill", "'til", "'bout", "'nuff", "'round", "'cause",
    "'em",
];
const COCKNEY_REPLACE: &[&str] = &[
    "&#8217;tain&#8217;t",
    "&#8217;twere",
    "&#8217;twas",
    "&#8217;tis",
    "&#8217;twill",
    "&#8217;til",
    "&#8217;bout",
    "&#8217;nuff",
    "&#8217;round",
    "&#8217;cause",
    "&#8217;em",
];
const AMP_PATTERN: &[u8] = b"/&(?!#(?:\\d+|x[a-f0-9]+);|[a-z1-4]{1,8};)/i";
pub(crate) const DEFAULT_SPACES: &[u8] = b"[\\r\\n\\t ]|\\xC2\\xA0|&nbsp;";
static HTML_SPLIT: LazyLock<Vec<u8>> = LazyLock::new(|| split_regex(b""));

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// formatting.php::wp_spaces_regexp.
pub fn spaces_regexp<C: TexturizeContext>(ctx: &mut C) -> Vec<u8> {
    if let Some(spaces) = ctx.texturize_state().spaces.clone() {
        return spaces;
    }
    let value = apply_filters(
        ctx,
        "wp_spaces_regexp",
        Value::String(DEFAULT_SPACES.to_vec()),
        &[],
    );
    let spaces = match value {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    if !spaces.is_empty() && spaces != b"0" {
        ctx.texturize_state().spaces = Some(spaces.clone());
    }
    spaces
}

enum Exclusions {
    Default(&'static [&'static str]),
    Filtered(Vec<Vec<u8>>),
}

impl Exclusions {
    fn contains(&self, tag: &[u8]) -> bool {
        match self {
            Self::Default(tags) => tags.iter().any(|value| value.as_bytes() == tag),
            Self::Filtered(tags) => tags.iter().any(|value| value == tag),
        }
    }
}

fn str_list<C: HookContext>(ctx: &mut C, hook: &str, defaults: &'static [&str]) -> Exclusions {
    if !ctx.hooks().observes_filter(hook) {
        ctx.hooks().record_unobserved_filter(hook);
        return Exclusions::Default(defaults);
    }
    let mut list = PhpArray::new();
    for (i, d) in defaults.iter().enumerate() {
        list.insert(
            wprs_php::Key::Int(i as i64),
            Value::String(d.as_bytes().to_vec()),
        );
    }
    Exclusions::Filtered(match apply_filters(ctx, hook, Value::Array(list), &[]) {
        Value::Array(list) => list
            .iter()
            .filter_map(|(_, v)| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    })
}

fn replace_str(text: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() || !text.windows(from.len()).any(|w| w == from) {
        return text;
    }
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}
fn contains(text: &[u8], needle: &[u8]) -> bool {
    text.windows(needle.len()).any(|w| w == needle)
}

type Replacement = (Vec<u8>, Vec<u8>);

struct Patterns {
    apos: [Replacement; 6],
    quote: [Replacement; 2],
    dash: [Replacement; 4],
}

static DEFAULT_PATTERNS: LazyLock<Patterns> = LazyLock::new(|| patterns(DEFAULT_SPACES));

fn patterns(sp: &[u8]) -> Patterns {
    let apos = [
        (
            cat(&[b"/'(\\d\\d)'(?=\\Z|[.,:;!?)}\\-\\]]|&gt;|", sp, b")/"]),
            cat(&[APOS_FLAG, b"$1", CLOSING_SINGLE]),
        ),
        (
            cat(&[b"/'(\\d\\d)\"(?=\\Z|[.,:;!?)}\\-\\]]|&gt;|", sp, b")/"]),
            cat(&[APOS_FLAG, b"$1", CLOSING_QUOTE]),
        ),
        (
            b"/'(?=\\d\\d(?:\\Z|(?![%\\d]|[.,]\\d)))/".to_vec(),
            APOS_FLAG.to_vec(),
        ),
        (
            cat(&[b"/(?<=\\A|", sp, b")'(\\d[.,\\d]*)'/"]),
            cat(&[OPEN_SQ, b"$1", CLOSING_SINGLE]),
        ),
        (
            cat(&[b"/(?<=\\A|[([{\"\\-]|&lt;|", sp, b")'/"]),
            OPEN_SQ.to_vec(),
        ),
        (
            cat(&[
                b"/(?<!",
                sp,
                b")'(?!\\Z|[.,:;!?\"'(){}[\\]\\-]|&[lg]t;|",
                sp,
                b")/",
            ]),
            APOS_FLAG.to_vec(),
        ),
    ];
    let quote = [
        (
            cat(&[b"/(?<=\\A|", sp, b")\"(\\d[.,\\d]*)\"/"]),
            cat(&[OPEN_Q, b"$1", CLOSING_QUOTE]),
        ),
        (
            cat(&[b"/(?<=\\A|[([{\\-]|&lt;|", sp, b")\"(?!", sp, b")/"]),
            OPEN_Q.to_vec(),
        ),
    ];
    let dash = [
        (b"/---/".to_vec(), EM_DASH.to_vec()),
        (
            cat(&[b"/(?<=^|", sp, b")--(?=$|", sp, b")/"]),
            EM_DASH.to_vec(),
        ),
        (b"/(?<!xn)--/".to_vec(), EN_DASH.to_vec()),
        (
            cat(&[b"/(?<=^|", sp, b")-(?=$|", sp, b")/"]),
            EN_DASH.to_vec(),
        ),
    ];
    Patterns { apos, quote, dash }
}

/// formatting.php::wptexturize (no `$reset`).
pub fn wptexturize<C: TexturizeContext>(ctx: &mut C, text: &[u8]) -> Result<Vec<u8>, PcreError> {
    if text.is_empty() || text == b"0" || ctx.texturize_state().run == Some(false) {
        return Ok(text.to_vec());
    }
    if ctx.texturize_state().run.is_none() {
        let run = apply_filters(ctx, "run_wptexturize", Value::Bool(true), &[]).to_bool();
        ctx.texturize_state().run = Some(run);
        if !run {
            return Ok(text.to_vec());
        }
    }
    let sp = spaces_regexp(ctx);
    let custom;
    let patterns = if sp == DEFAULT_SPACES {
        &*DEFAULT_PATTERNS
    } else {
        custom = patterns(&sp);
        &custom
    };
    let no_tags = str_list(ctx, "no_texturize_tags", NO_TEXTURIZE_TAGS);
    let no_shortcodes = str_list(ctx, "no_texturize_shortcodes", NO_TEXTURIZE_SHORTCODES);
    let mut tags_stack: Vec<Vec<u8>> = Vec::new();
    let mut shortcodes_stack: Vec<Vec<u8>> = Vec::new();

    let names: Vec<Vec<u8>> = pcre::preg_match_all(b"@\\[/?([^<>&/\\[\\]\\x00-\\x20=]++)@", text)?
        .into_iter()
        .filter_map(|g| {
            g.get(1)
                .copied()
                .flatten()
                .map(|(s, e)| text[s..e].to_vec())
        })
        .collect();
    let tagnames: Vec<Vec<u8>> = ctx
        .shortcode_tags()
        .into_iter()
        .filter(|t| names.contains(t))
        .collect();
    let found_shortcodes = !tagnames.is_empty();
    let shortcode_regex = if found_shortcodes {
        shortcode_split_regex(&tagnames)
    } else {
        Vec::new()
    };
    let custom_split;
    let regex = if found_shortcodes {
        custom_split = split_regex(&shortcode_regex);
        &custom_split
    } else {
        &*HTML_SPLIT
    };
    let mut parts = pcre::preg_split(
        regex,
        text,
        SplitFlags {
            no_empty: true,
            delim_capture: true,
            limit: None,
        },
    )?;
    let static_from = [b"...".as_slice(), b"``", b"''", b" (tm)"]
        .into_iter()
        .chain(COCKNEY.iter().map(|s| s.as_bytes()));
    let static_to = [
        b"&#8230;".as_slice(),
        OPENING_QUOTE,
        CLOSING_QUOTE,
        b" &#8482;",
    ]
    .into_iter()
    .chain(COCKNEY_REPLACE.iter().map(|s| s.as_bytes()));
    let static_replacements = static_from.zip(static_to);
    for curl in parts.iter_mut() {
        let first = curl[0];
        if first == b'<' {
            if curl.starts_with(b"<!--") {
                continue;
            }
            *curl = pcre::preg_replace(AMP_PATTERN, b"&#038;", curl, None)?.0;
            pushpop(curl, &mut tags_stack, &no_tags);
        } else if curl
            .iter()
            .all(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
        {
            continue;
        } else if first == b'['
            && found_shortcodes
            && pcre::preg_match(&cat(&[b"/^", &shortcode_regex, b"$/"]), curl)?.is_some()
        {
            if !curl.starts_with(b"[[") && !curl.ends_with(b"]]") {
                pushpop(curl, &mut shortcodes_stack, &no_shortcodes);
            } else {
                continue;
            }
        } else if shortcodes_stack.is_empty() && tags_stack.is_empty() {
            let mut text = std::mem::take(curl);
            for (from, to) in static_replacements.clone() {
                text = replace_str(text, from, to);
            }
            if text.contains(&b'\'') {
                for (pattern, replacement) in &patterns.apos {
                    text = pcre::preg_replace(pattern, replacement, &text, None)?.0;
                }
                text = primes(ctx, &text, b"'", PRIME, OPEN_SQ, CLOSING_SINGLE)?;
                text = replace_str(text, APOS_FLAG, APOS);
                text = replace_str(text, OPEN_SQ, OPENING_SINGLE);
            }
            if text.contains(&b'"') {
                for (pattern, replacement) in &patterns.quote {
                    text = pcre::preg_replace(pattern, replacement, &text, None)?.0;
                }
                text = primes(ctx, &text, b"\"", DOUBLE_PRIME, OPEN_Q, CLOSING_QUOTE)?;
                text = replace_str(text, OPEN_Q, OPENING_QUOTE);
            }
            if text.contains(&b'-') {
                for (pattern, replacement) in &patterns.dash {
                    text = pcre::preg_replace(pattern, replacement, &text, None)?.0;
                }
            }
            if pcre::preg_match(b"/(?<=\\d)x\\d/", &text)?.is_some() {
                text = pcre::preg_replace(
                    b"/\\b(\\d(?(?<=0)[\\d\\.,]+|[\\d\\.,]*))x(\\d[\\d\\.,]*)\\b/",
                    b"$1&#215;$2",
                    &text,
                    None,
                )?
                .0;
            }
            *curl = pcre::preg_replace(AMP_PATTERN, b"&#038;", &text, None)?.0;
        }
    }
    Ok(parts.concat())
}

/// formatting.php::wptexturize_primes.
fn primes<C: TexturizeContext>(
    ctx: &mut C,
    haystack: &[u8],
    needle: &[u8],
    prime: &[u8],
    open_quote: &[u8],
    close_quote: &[u8],
) -> Result<Vec<u8>, PcreError> {
    let sp = spaces_regexp(ctx);
    let flag: &[u8] = b"<!--wp-prime-or-quote-->";
    let quote_pattern = cat(&[b"/", needle, b"(?=\\Z|[.,:;!?)}\\-\\]]|&gt;|", &sp, b")/"]);
    let prime_pattern = cat(&[b"/(?<=\\d)", needle, b"/"]);
    let flag_after_digit = cat(&[b"/(?<=\\d)", flag, b"/"]);
    let flag_no_digit = cat(&[b"/(?<!\\d)", flag, b"/"]);
    let mut sentences = split_str(haystack, open_quote);
    for (key, sentence) in sentences.iter_mut().enumerate() {
        if !contains(sentence, needle) {
            continue;
        }
        if key != 0 && !contains(sentence, close_quote) {
            let (replaced, count) = pcre::preg_replace(&quote_pattern, flag, sentence, None)?;
            *sentence = replaced;
            if count > 1 {
                let (replaced, count2) =
                    pcre::preg_replace(&flag_no_digit, close_quote, sentence, None)?;
                *sentence = replaced;
                if count2 == 0 {
                    let dotted = cat(&[flag, b"."]);
                    let pos = rfind(sentence, &dotted).or_else(|| rfind(sentence, flag));
                    if let Some(pos) = pos {
                        sentence.splice(pos..pos + flag.len(), close_quote.iter().copied());
                    }
                }
                *sentence = pcre::preg_replace(&prime_pattern, prime, sentence, None)?.0;
                *sentence = pcre::preg_replace(&flag_after_digit, prime, sentence, None)?.0;
                *sentence = replace_str(std::mem::take(sentence), flag, close_quote);
            } else if count == 1 {
                *sentence = replace_str(std::mem::take(sentence), flag, close_quote);
                *sentence = pcre::preg_replace(&prime_pattern, prime, sentence, None)?.0;
            } else {
                *sentence = pcre::preg_replace(&prime_pattern, prime, sentence, None)?.0;
            }
        } else {
            *sentence = pcre::preg_replace(&prime_pattern, prime, sentence, None)?.0;
            *sentence = pcre::preg_replace(&quote_pattern, close_quote, sentence, None)?.0;
        }
        if needle == b"\"" && sentence.contains(&b'"') {
            *sentence = replace_str(std::mem::take(sentence), b"\"", close_quote);
        }
    }
    Ok(sentences.join(open_quote))
}

fn split_str(text: &[u8], separator: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i + separator.len() <= text.len() {
        if &text[i..i + separator.len()] == separator {
            out.push(text[start..i].to_vec());
            i += separator.len();
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(text[start..].to_vec());
    out
}
fn rfind(text: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > text.len() {
        return None;
    }
    (0..=text.len() - needle.len())
        .rev()
        .find(|&i| &text[i..i + needle.len()] == needle)
}

/// formatting.php::_wptexturize_pushpop_element.
fn pushpop(text: &[u8], stack: &mut Vec<Vec<u8>>, disabled: &Exclusions) {
    let (opening, offset) = if text.len() > 1 && text[1] != b'/' {
        (true, 1usize)
    } else if stack.is_empty() {
        return;
    } else {
        (false, 2usize)
    };
    // substr($text, $offset, $space - $offset) or substr($text, $offset, -1).
    let end = match text.iter().position(|c| *c == b' ') {
        Some(space) => {
            let length = space as isize - offset as isize;
            if length < 0 {
                (text.len() as isize + length).max(offset as isize) as usize
            } else {
                offset + length as usize
            }
        }
        None => text.len().saturating_sub(1).max(offset),
    };
    let tag = text.get(offset..end.min(text.len())).unwrap_or_default();
    if disabled.contains(tag) {
        if opening {
            stack.push(tag.to_vec());
        } else if stack.last().is_some_and(|open| open == tag) {
            stack.pop();
        }
    }
}

/// formatting.php::_get_wptexturize_split_regex.
fn split_regex(shortcode_regex: &[u8]) -> Vec<u8> {
    let comment = b"!(?:-(?!->)[^\\-]*+)*+(?:-->)?".as_slice();
    let html = cat(&[b"<(?(?=!--)", comment, b"|[^>]*>?)"]);
    if shortcode_regex.is_empty() {
        cat(&[b"/(", &html, b")/"])
    } else {
        cat(&[b"/(", &html, b"|", shortcode_regex, b")/"])
    }
}

/// formatting.php::_get_wptexturize_shortcode_regex.
fn shortcode_split_regex(tagnames: &[Vec<u8>]) -> Vec<u8> {
    let quoted: Vec<Vec<u8>> = tagnames.iter().map(|t| pcre::preg_quote(t, None)).collect();
    let tags = cat(&[b"(?:", &quoted.join(&b"|"[..]), b")(?=[\\s\\]\\/])"]);
    cat(&[
        b"\\[[\\/\\[]?",
        &tags,
        b"(?:[^\\[\\]<>]+|<[^\\[\\]>]*>)*+\\]\\]?",
    ])
}
