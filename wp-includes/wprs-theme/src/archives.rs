//! blocks/archives.php: render_block_core_archives and
//! block_core_archives_build_dropdown_script, with the monthly and yearly
//! branches of general-template.php::wp_get_archives and get_archives_link.
//! Daily, weekly, post-by-post and alphabetical archives, filtered arguments
//! and localized month names refuse.
use crate::blocks::{escaped, wrap, wrapper};
use crate::comments::{esc_html, field, filter_string, option_bytes, require_unhooked, text};
use crate::widget_blocks::attr;
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_php::{Key, Value};

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn pcre(error: impl std::fmt::Debug) -> ThemeError {
    ThemeError::Unsupported(format!("regular expression failure: {error:?}"))
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `(string) $value` for a query variable.
fn strval(value: &Value) -> Result<Vec<u8>, ThemeError> {
    Ok(match value {
        Value::String(s) => s.clone(),
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        Value::Bool(false) | Value::Null => Vec::new(),
        _ => return unsupported("non-scalar archive query variable"),
    })
}

/// get_archives_link( $url, $text, $format, $before, $after, $selected ) for
/// the 'html' and 'option' formats.
fn archives_link<C: ThemeContext>(
    ctx: &mut C,
    url: &[u8],
    label: &[u8],
    option: bool,
    after: &[u8],
    selected: bool,
) -> Result<Vec<u8>, ThemeError> {
    let label = wprs_formatting::texturize::wptexturize(ctx, label).map_err(pcre)?;
    let url = content::esc_url(ctx, url)?;
    let format: &[u8] = if option { b"option" } else { b"html" };
    let html = if option {
        let selected_attr: &[u8] = if selected {
            b" selected='selected'"
        } else {
            b""
        };
        [
            b"\t<option value='".as_slice(),
            &url,
            b"'",
            selected_attr,
            b"> ",
            &label,
            b" ",
            after,
            b"</option>\n",
        ]
        .concat()
    } else {
        let aria: &[u8] = if selected {
            b" aria-current=\"page\""
        } else {
            b""
        };
        [
            b"\t<li><a href='".as_slice(),
            &url,
            b"'",
            aria,
            b">",
            &label,
            b"</a>",
            after,
            b"</li>\n",
        ]
        .concat()
    };
    filter_string(
        ctx,
        "get_archives_link",
        &html,
        &[
            text(&url),
            text(&label),
            text(format),
            text(b""),
            text(after),
            Value::Bool(selected),
        ],
    )
}

/// wp_get_archives( array( 'type' => $type, 'show_post_count' => $count,
/// 'echo' => 0 [, 'format' => 'option'] ) ).
fn wp_get_archives<C: ThemeContext>(
    ctx: &mut C,
    archive_type: &Value,
    show_post_count: bool,
    option: bool,
) -> Result<Vec<u8>, ThemeError> {
    require_unhooked(
        ctx,
        &[
            "wp_get_archives_args",
            "is_post_type_viewable",
            "getarchives_where",
            "getarchives_join",
        ],
    )?;
    let Some((is_archive, year, monthnum)) = ctx.theme_state().main.as_ref().map(|main| {
        let var = |name: &str| {
            main.vars
                .get(&Key::from_bytes(name.as_bytes().to_vec()))
                .cloned()
                .unwrap_or(Value::String(Vec::new()))
        };
        (main.flags.is_archive, var("year"), var("monthnum"))
    }) else {
        return unsupported("wp_get_archives without the main query");
    };
    let (year, monthnum) = (strval(&year)?, strval(&monthnum)?);
    let archive_type: &[u8] = match archive_type {
        Value::String(s) if s.is_empty() => b"monthly",
        Value::String(s) => s,
        _ => return unsupported("non-string archives type"),
    };
    let prefix = ctx.table_prefix();
    let where_ = "WHERE post_type = 'post' AND post_status = 'publish'";
    let mut output = Vec::new();
    match archive_type {
        b"monthly" => {
            let rows = ctx.query_rows(&format!(
                "SELECT YEAR(post_date) AS `year`, MONTH(post_date) AS `month`, count(ID) as posts FROM {prefix}posts  {where_} GROUP BY YEAR(post_date), MONTH(post_date) ORDER BY post_date DESC "
            ))?;
            for row in &rows {
                let (row_year, row_month) = (field(row, "year"), field(row, "month"));
                let month = crate::comments::int(&row_month);
                let url = wprs_feeds::permalinks::get_month_link(
                    ctx,
                    &String::from_utf8_lossy(&row_year),
                    month,
                )?;
                let Some(name) = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m)) else {
                    return unsupported("archive month outside 1-12");
                };
                let label = format!("{name} {}", crate::comments::int(&row_year)).into_bytes();
                let after = if show_post_count {
                    [b"&nbsp;(".as_slice(), &field(row, "posts"), b")"].concat()
                } else {
                    Vec::new()
                };
                let selected = is_archive && year == row_year && monthnum == row_month;
                output.extend(archives_link(ctx, &url, &label, option, &after, selected)?);
            }
        }
        b"yearly" => {
            let rows = ctx.query_rows(&format!(
                "SELECT YEAR(post_date) AS `year`, count(ID) as posts FROM {prefix}posts  {where_} GROUP BY YEAR(post_date) ORDER BY post_date DESC "
            ))?;
            for row in &rows {
                let row_year = field(row, "year");
                let url = wprs_feeds::permalinks::get_year_link(
                    ctx,
                    &String::from_utf8_lossy(&row_year),
                )?;
                let label = crate::comments::int(&row_year).to_string().into_bytes();
                let after = if show_post_count {
                    [b"&nbsp;(".as_slice(), &field(row, "posts"), b")"].concat()
                } else {
                    Vec::new()
                };
                let selected = is_archive && year == row_year;
                output.extend(archives_link(ctx, &url, &label, option, &after, selected)?);
            }
        }
        b"daily" | b"weekly" | b"postbypost" | b"alpha" => {
            return unsupported("daily, weekly, post-by-post and alphabetical archives");
        }
        _ => {}
    }
    Ok(output)
}

/// wp_json_encode( $value, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES ) for a string.
fn json_string(value: &[u8]) -> Result<String, ThemeError> {
    let value = std::str::from_utf8(value)
        .map_err(|_| ThemeError::Unsupported("non-UTF-8 archives dropdown data".into()))?;
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    Ok(out)
}

const DROPDOWN_SCRIPT: &str = "( ( [ dropdownId, homeUrl ] ) => {
\t\tconst dropdown = document.getElementById( dropdownId );
\t\tfunction onSelectChange() {
\t\t\tsetTimeout( () => {
\t\t\t\tif ( 'escape' === dropdown.dataset.lastkey ) {
\t\t\t\t\treturn;
\t\t\t\t}
\t\t\t\tif ( dropdown.value ) {
\t\t\t\t\tlocation.href = dropdown.value;
\t\t\t\t}
\t\t\t}, 250 );
\t\t}
\t\tfunction onKeyUp( event ) {
\t\t\tif ( 'Escape' === event.key ) {
\t\t\t\tdropdown.dataset.lastkey = 'escape';
\t\t\t} else {
\t\t\t\tdelete dropdown.dataset.lastkey;
\t\t\t}
\t\t}
\t\tfunction onClick() {
\t\t\tdelete dropdown.dataset.lastkey;
\t\t}
\t\tdropdown.addEventListener( 'keyup', onKeyUp );
\t\tdropdown.addEventListener( 'click', onClick );
\t\tdropdown.addEventListener( 'change', onSelectChange );
\t} )( ";

/// block_core_archives_build_dropdown_script( $dropdown_id ).
fn dropdown_script<C: ThemeContext>(ctx: &mut C, dropdown_id: &str) -> Result<Vec<u8>, ThemeError> {
    let home = content::home_url(ctx, b"")?;
    let exports = format!(
        "[{},{}]",
        json_string(dropdown_id.as_bytes())?,
        json_string(&home)?
    );
    // The buffered markup minus its <script> tags, trimmed, plus sourceURL.
    let data = format!(
        "{DROPDOWN_SCRIPT}{exports} );\n//# sourceURL=block_core_archives_build_dropdown_script"
    );
    // wp_get_inline_script_tag( $data ) with no attributes.
    require_unhooked(ctx, &["wp_inline_script_attributes"])?;
    if data.contains('<') {
        return unsupported("archives dropdown script needing script-tag escaping");
    }
    Ok(format!("<script>\n{data}\n</script>\n").into_bytes())
}

/// render_block_core_archives.
pub(crate) fn render<C: ThemeContext>(ctx: &mut C, block: &Block) -> Result<Vec<u8>, ThemeError> {
    let locale = option_bytes(ctx, "WPLANG")?;
    if !locale.is_empty() && locale != b"en_US" {
        return unsupported("localized archives strings");
    }
    let show_post_count = attr(block, "showPostCounts").is_some_and(|v| v.to_bool());
    let archive_type = match attr(block, "type") {
        Some(value) if !matches!(value, Value::Null) => value,
        _ => Value::String(b"monthly".to_vec()),
    };
    if attr(block, "displayAsDropdown").is_some_and(|v| v.to_bool()) {
        ctx.theme_state().unique_id += 1;
        let dropdown_id = format!("wp-block-archives-{}", ctx.theme_state().unique_id);
        require_unhooked(ctx, &["widget_archives_dropdown_args"])?;
        let archives = wp_get_archives(ctx, &archive_type, show_post_count, true)?;
        let attributes = wrapper(ctx, block, b"wp-block-archives-dropdown")?;
        let label: &[u8] = match &archive_type {
            Value::String(s) => match s.as_slice() {
                b"yearly" => b"Select Year",
                b"monthly" => b"Select Month",
                b"daily" => b"Select Day",
                b"weekly" => b"Select Week",
                _ => b"Select Post",
            },
            _ => return unsupported("non-string archives type"),
        };
        let show_label: &[u8] = if attr(block, "showLabel").is_some_and(|v| v.to_bool()) {
            b""
        } else {
            b" screen-reader-text"
        };
        let mut body = [
            b"<label for=\"".as_slice(),
            dropdown_id.as_bytes(),
            b"\" class=\"wp-block-archives__label",
            show_label,
            b"\">",
            &esc_html(ctx, b"Archives")?,
            b"</label>\n\t\t<select id=\"",
            &escaped(ctx, dropdown_id.as_bytes())?,
            b"\" name=\"archive-dropdown\">\n\t\t<option value=\"\">",
            &esc_html(ctx, label)?,
            b"</option>",
            &archives,
            b"</select>",
        ]
        .concat();
        body.extend(dropdown_script(ctx, &dropdown_id)?);
        return Ok(wrap("div", &attributes, &body));
    }
    require_unhooked(ctx, &["widget_archives_args"])?;
    let archives = wp_get_archives(ctx, &archive_type, show_post_count, false)?;
    let attributes = wrapper(ctx, block, b"wp-block-archives-list")?;
    if archives.is_empty() || archives == b"0" {
        return Ok(wrap("div", &attributes, b"No archives to show."));
    }
    Ok(wrap("ul", &attributes, &archives))
}
