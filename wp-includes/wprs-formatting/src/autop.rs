//! formatting.php::wpautop, wp_replace_in_html_tags, wp_html_split,
//! _autop_newline_preservation_helper and capital_P_dangit, and
//! shortcodes.php::shortcode_unautop, using the source PCRE patterns verbatim.
use crate::texturize::{TexturizeContext, spaces_regexp};
use wprs_hooks::HookContext;
use wprs_php::pcre::{self, PcreError, SplitFlags};

const ALLBLOCKS: &str = "(?:table|thead|tfoot|caption|col|colgroup|tbody|tr|td|th|div|dl|dd|dt|ul|ol|li|pre|form|map|area|blockquote|address|style|p|h[1-6]|hr|fieldset|legend|section|article|aside|hgroup|header|footer|nav|figure|figcaption|details|menu|summary)";

fn replace(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() {
        return text.to_vec();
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
fn find(text: &[u8], needle: &[u8]) -> Option<usize> {
    text.windows(needle.len()).position(|w| w == needle)
}
fn re(text: &[u8], pattern: &str, replacement: &[u8]) -> Result<Vec<u8>, PcreError> {
    Ok(pcre::preg_replace(pattern.as_bytes(), replacement, text, None)?.0)
}

/// formatting.php::get_html_split_regex.
const HTML_SPLIT: &str = "/(<(?(?=!--|!\\[CDATA\\[)(?(?=!-)!(?:-(?!->)[^\\-]*+)*+(?:-->)?|!\\[CDATA\\[[^\\]]*+(?:](?!]>)[^\\]]*+)*+(?:]]>)?)|[^>]*>?))/";

/// formatting.php::wp_html_split.
pub fn html_split(input: &[u8]) -> Result<Vec<Vec<u8>>, PcreError> {
    pcre::preg_split(
        HTML_SPLIT.as_bytes(),
        input,
        SplitFlags {
            no_empty: false,
            delim_capture: true,
            limit: None,
        },
    )
}

/// formatting.php::wp_replace_in_html_tags for a single replacement pair.
pub fn replace_in_html_tags(
    haystack: &[u8],
    needle: &[u8],
    replacement: &[u8],
) -> Result<Vec<u8>, PcreError> {
    let mut parts = html_split(haystack)?;
    let mut changed = false;
    let mut i = 1;
    while i < parts.len() {
        if contains(&parts[i], needle) {
            parts[i] = replace(&parts[i], needle, replacement);
            changed = true;
        }
        i += 2;
    }
    Ok(if changed {
        parts.concat()
    } else {
        haystack.to_vec()
    })
}

/// formatting.php::wpautop.
pub fn wpautop(text: &[u8], br: bool) -> Result<Vec<u8>, PcreError> {
    if text
        .iter()
        .all(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
    {
        return Ok(Vec::new());
    }
    let mut text = [text, b"\n"].concat();
    let mut pre_tags: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    if contains(&text, b"<pre") {
        let mut parts: Vec<Vec<u8>> = Vec::new();
        let mut rest = text.as_slice();
        while let Some(at) = find(rest, b"</pre>") {
            parts.push(rest[..at].to_vec());
            rest = &rest[at + 6..];
        }
        let last = rest.to_vec();
        let mut out = Vec::new();
        for part in &parts {
            let Some(start) = find(part, b"<pre") else {
                out.extend_from_slice(part);
                continue;
            };
            let index = pre_tags.len();
            let name = format!("<pre wp-pre-tag-{index}></pre>").into_bytes();
            pre_tags.push((name.clone(), [&part[start..], b"</pre>"].concat()));
            out.extend_from_slice(&part[..start]);
            out.extend_from_slice(&name);
        }
        out.extend_from_slice(&last);
        text = out;
    }
    text = re(&text, "|<br\\s*/?>\\s*<br\\s*/?>|", b"\n\n")?;
    text = re(&text, &format!("!(<{ALLBLOCKS}[\\s/>])!"), b"\n\n$1")?;
    text = re(&text, &format!("!(</{ALLBLOCKS}>)!"), b"$1\n\n")?;
    text = re(&text, "!(<hr\\s*?/?>)!", b"$1\n\n")?;
    text = replace(&text, b"\r\n", b"\n");
    text = replace(&text, b"\r", b"\n");
    text = replace_in_html_tags(&text, b"\n", b" <!-- wpnl --> ")?;
    if contains(&text, b"<option") {
        text = re(&text, "|\\s*<option|", b"<option")?;
        text = re(&text, "|</option>\\s*|", b"</option>")?;
    }
    if contains(&text, b"</object>") {
        text = re(&text, "|(<object[^>]*>)\\s*|", b"$1")?;
        text = re(&text, "|\\s*</object>|", b"</object>")?;
        text = re(&text, "%\\s*(</?(?:param|embed)[^>]*>)\\s*%", b"$1")?;
    }
    if contains(&text, b"<source") || contains(&text, b"<track") {
        text = re(&text, "%([<\\[](?:audio|video)[^>\\]]*[>\\]])\\s*%", b"$1")?;
        text = re(&text, "%\\s*([<\\[]/(?:audio|video)[>\\]])%", b"$1")?;
        text = re(&text, "%\\s*(<(?:source|track)[^>]*>)\\s*%", b"$1")?;
    }
    if contains(&text, b"<figcaption") {
        text = re(&text, "|\\s*(<figcaption[^>]*>)|", b"$1")?;
        text = re(&text, "|</figcaption>\\s*|", b"</figcaption>")?;
    }
    text = re(&text, "/\n\n+/", b"\n\n")?;
    let paragraphs = pcre::preg_split(
        b"/\\n\\s*\\n/",
        &text,
        SplitFlags {
            no_empty: true,
            delim_capture: false,
            limit: None,
        },
    )?;
    let mut out = Vec::new();
    for paragraph in paragraphs {
        let start = paragraph
            .iter()
            .position(|c| *c != b'\n')
            .unwrap_or(paragraph.len());
        let end = paragraph
            .iter()
            .rposition(|c| *c != b'\n')
            .map_or(start, |i| i + 1);
        out.extend_from_slice(b"<p>");
        out.extend_from_slice(&paragraph[start..end]);
        out.extend_from_slice(b"</p>\n");
    }
    text = out;
    text = re(&text, "|<p>\\s*</p>|", b"")?;
    text = re(
        &text,
        "!<p>([^<]+)</(div|address|form)>!",
        b"<p>$1</p></$2>",
    )?;
    text = re(
        &text,
        &format!("!<p>\\s*(</?{ALLBLOCKS}[^>]*>)\\s*</p>!"),
        b"$1",
    )?;
    text = re(&text, "|<p>(<li.+?)</p>|", b"$1")?;
    text = re(
        &text,
        "!<p><blockquote((?:[^>\"']|\"[^\"]*\"|'[^']*')*)>!i",
        b"<blockquote$1><p>",
    )?;
    text = replace(&text, b"</blockquote></p>", b"</p></blockquote>");
    text = re(&text, &format!("!<p>\\s*(</?{ALLBLOCKS}[^>]*>)!"), b"$1")?;
    text = re(&text, &format!("!(</?{ALLBLOCKS}[^>]*>)\\s*</p>!"), b"$1")?;
    if br {
        text = pcre::preg_replace_callback(
            b"/<(script|style|svg|math).*?<\\/\\1>/s",
            &text,
            None,
            |subject, groups, out| {
                let (s, e) = groups[0].expect("whole match");
                out.extend(replace(&subject[s..e], b"\n", b"<WPPreserveNewline />"));
            },
        )?
        .0;
        text = replace(&text, b"<br>", b"<br />");
        text = replace(&text, b"<br/>", b"<br />");
        text = re(&text, "|(?<!<br />)\\s*\\n|", b"<br />\n")?;
        text = replace(&text, b"<WPPreserveNewline />", b"\n");
    }
    text = re(&text, &format!("!(</?{ALLBLOCKS}[^>]*>)\\s*<br />!"), b"$1")?;
    text = re(
        &text,
        "!<br />(\\s*</?(?:p|li|div|dl|dd|dt|th|pre|td|ul|ol)[^>]*>)!",
        b"$1",
    )?;
    text = re(&text, "|\n</p>$|", b"</p>")?;
    for (name, original) in &pre_tags {
        text = replace(&text, name, original);
    }
    if contains(&text, b"<!-- wpnl -->") {
        text = replace(&text, b" <!-- wpnl --> ", b"\n");
        text = replace(&text, b"<!-- wpnl -->", b"\n");
    }
    Ok(text)
}

/// shortcodes.php::shortcode_unautop.
pub fn shortcode_unautop<C: TexturizeContext>(
    ctx: &mut C,
    text: &[u8],
) -> Result<Vec<u8>, PcreError> {
    let tags = ctx.shortcode_tags();
    if tags.is_empty() {
        return Ok(text.to_vec());
    }
    let tagregexp = tags
        .iter()
        .map(|t| pcre::preg_quote(t, None))
        .collect::<Vec<_>>()
        .join(&b"|"[..]);
    let sp = spaces_regexp(ctx);
    let pattern = [
        b"/<p>(?:".as_slice(),
        &sp,
        b")*+(\\[(",
        &tagregexp,
        b")(?![\\w-])[^\\]\\/]*(?:\\/(?!\\])[^\\]\\/]*)*?(?:\\/\\]|\\](?:[^\\[]*+(?:\\[(?!\\/\\2\\])[^\\[]*+)*+\\[\\/\\2\\])?))(?:",
        &sp,
        b")*+<\\/p>/",
    ]
    .concat();
    Ok(pcre::preg_replace(&pattern, b"$1", text, None)?.0)
}

/// formatting.php::capital_P_dangit.
pub fn capital_p_dangit<C: HookContext>(ctx: &mut C, text: &[u8]) -> Vec<u8> {
    let filter = ctx.hooks().current().map(str::to_string);
    if matches!(filter.as_deref(), Some("the_title" | "wp_title")) {
        return replace(text, b"Wordpress", b"WordPress");
    }
    let mut text = text.to_vec();
    for (from, to) in [
        (b" Wordpress".as_slice(), b" WordPress".as_slice()),
        (b"&#8216;Wordpress", b"&#8216;WordPress"),
        (b"&#8220;Wordpress", b"&#8220;WordPress"),
        (b">Wordpress", b">WordPress"),
        (b"(Wordpress", b"(WordPress"),
    ] {
        text = replace(&text, from, to);
    }
    text
}
