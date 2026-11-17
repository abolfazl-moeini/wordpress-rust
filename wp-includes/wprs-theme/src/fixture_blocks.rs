use crate::blocks::{attribute, boolean, string, wrap, wrapper};
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_feeds::content;
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};
use wprs_php::{Key, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn require_unhooked<C: ThemeContext>(ctx: &mut C, name: &str) -> Result<(), ThemeError> {
    if ctx.hooks().has(name, None, None).to_bool() {
        return Err(ThemeError::Unsupported(format!("{name} callbacks")));
    }
    Ok(())
}

fn query(tag: &[u8]) -> Query {
    Query {
        tag_name: Some(tag.to_vec()),
        class_name: None,
        match_offset: 1,
        visit_closers: false,
    }
}

pub(crate) fn video<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if !inner.windows(6).any(|part| part == b"<video") {
        return Ok(inner.to_vec());
    }
    let Some(Value::Int(id)) = attribute(block, &["id"]) else {
        return Ok(inner.to_vec());
    };
    if *id <= 0 {
        return Ok(inner.to_vec());
    }
    let Some(post) = crate::comments::get_post(ctx, *id)? else {
        return Ok(inner.to_vec());
    };
    if content::field(&post, "post_type") != b"attachment" {
        return Ok(inner.to_vec());
    }
    require_unhooked(ctx, "wp_get_attachment_metadata")?;
    let prefix = ctx.table_prefix();
    let stored = ctx.query_column(&format!("SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = '_wp_attachment_metadata' ORDER BY meta_id ASC LIMIT 1"))?.into_iter().next();
    let Some(Value::Array(meta)) = stored.map(|value| wprs_php::storage::decode_stored(&value))
    else {
        return Ok(inner.to_vec());
    };
    let (Some(Value::Int(width)), Some(Value::Int(height))) =
        (meta.get(&key("width")), meta.get(&key("height")))
    else {
        return Ok(inner.to_vec());
    };
    if *width <= 0 || *height <= 0 {
        return Ok(inner.to_vec());
    }
    let mut processor = TagProcessor::new(inner);
    if !processor.next_tag(Some(&query(b"VIDEO"))) {
        return Ok(inner.to_vec());
    }
    processor.set_attribute(
        b"width",
        AttributeValue::Text(width.to_string().into_bytes()),
    );
    processor.set_attribute(
        b"height",
        AttributeValue::Text(height.to_string().into_bytes()),
    );
    let style = match processor.get_attribute(b"style") {
        Some(Attribute::Value(style)) => style,
        _ => Vec::new(),
    };
    processor.set_attribute(
        b"style",
        AttributeValue::Text(
            [
                format!("aspect-ratio: {width} / {height};").as_bytes(),
                &style,
            ]
            .concat(),
        ),
    );
    Ok(processor.get_updated_html())
}

pub(crate) fn image<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    inner: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let mut processor = TagProcessor::new(inner);
    if !processor.next_tag(Some(&query(b"IMG"))) {
        return Ok(Vec::new());
    }
    match processor.get_attribute(b"src") {
        Some(Attribute::Value(value)) if !value.is_empty() && value != b"0" => (),
        Some(Attribute::True) => (),
        _ => return Ok(Vec::new()),
    }
    let bound_id = attribute(block, &["metadata", "bindings", "id"])
        .filter(|value| !matches!(value, Value::Null))
        .and_then(|_| attribute(block, &["id"]).filter(|value| !matches!(value, Value::Null)));
    if let Some(bound_id) = bound_id {
        let bound_id = match bound_id {
            Value::Int(value) => value.to_string().into_bytes(),
            Value::String(value) => value.clone(),
            _ => return Err(ThemeError::Unsupported("image bound id coercion".into())),
        };
        let class = [b"wp-image-".as_slice(), &bound_id].concat();
        if let Some(Attribute::Value(classes)) = processor.get_attribute(b"class")
            && !classes.windows(class.len()).any(|part| part == class)
        {
            let classes = replace_regex(&classes, br"/wp-image-(\d+)/", &class)?;
            processor.set_attribute(b"class", AttributeValue::Text(classes));
        }
    }
    if let Some(data_id) =
        attribute(block, &["data-id"]).filter(|value| !matches!(value, Value::Null))
    {
        let data_id = bound_id.unwrap_or(data_id);
        let value = match data_id {
            Value::String(value) => value.clone(),
            Value::Int(value) => value.to_string().into_bytes(),
            _ => return Err(ThemeError::Unsupported("non-string image data-id".into())),
        };
        processor.set_attribute(b"data-id", AttributeValue::Text(value));
    }
    if processor.next_tag(Some(&query(b"FIGCAPTION")))
        && attribute(block, &["caption"]).is_none_or(|value| !value.to_bool())
    {
        processor.set_bookmark(b"caption");
        while processor.next_token() && processor.get_token_name().as_deref() == Some(b"#comment") {
        }
        if processor.get_tag().as_deref() == Some(b"FIGCAPTION") && processor.is_tag_closer() {
            processor.seek(b"caption");
            processor.remove_current_token();
            while processor.next_token() {
                let closer = processor.get_tag().as_deref() == Some(b"FIGCAPTION")
                    && processor.is_tag_closer();
                processor.remove_current_token();
                if closer {
                    break;
                }
            }
        }
    }
    if attribute(block, &["lightbox"]).is_some() {
        return Err(ThemeError::Unsupported("image lightbox attributes".into()));
    }
    let data = crate::global_styles::data(ctx)?;
    if !data["settings"]["lightbox"].is_null()
        || !data["settings"]["blocks"]["core/image"]["lightbox"]["enabled"].is_null()
    {
        return Err(ThemeError::Unsupported(
            "theme image lightbox settings".into(),
        ));
    }
    Ok(processor.get_updated_html())
}

fn replace_regex(text: &[u8], pattern: &[u8], replacement: &[u8]) -> Result<Vec<u8>, ThemeError> {
    wprs_php::pcre::preg_replace(pattern, replacement, text, None)
        .map(|result| result.0)
        .map_err(|error| ThemeError::Unsupported(format!("time-to-read regex: {error:?}")))
}

fn word_count(text: &[u8], count_type: &[u8]) -> Result<usize, ThemeError> {
    if text.iter().all(|byte| b" \t\n\r\0\x0b".contains(byte)) {
        return Ok(0);
    }
    let mut text = [text, b"\n"].concat();
    text = replace_regex(&text, br"/<\/?[a-z][^>]*?>/i", b"\n")?;
    text = replace_regex(&text, br"/<!--[\s\S]*?-->/", b"")?;
    text = replace_regex(&text, br"/&nbsp;|&#160;/i", b" ")?;
    let pattern = if count_type == b"characters_excluding_spaces"
        || count_type == b"characters_including_spaces"
    {
        text = replace_regex(&text, br"/&\S+?;/", b"a")?;
        text = replace_regex(&text, br"/[\x{010000}-\x{10FFFF}]/u", b"a")?;
        if count_type == b"characters_excluding_spaces" {
            br"/[^ \t\n\r\f\v]/u".as_slice()
        } else {
            br"/[^\f\n\r\t\v\x{00AD}\x{2028}\x{2029}]/u".as_slice()
        }
    } else {
        text = replace_regex(&text, br"/&\S+?;/", b"")?;
        text = replace_regex(&text, br"/--|\x{2014}/u", b" ")?;
        text = replace_regex(&text, br"/[\x{0021}-\x{0040}\x{005B}-\x{0060}\x{007B}-\x{007E}\x{0080}-\x{00BF}\x{00D7}\x{00F7}\x{2000}-\x{2BFF}\x{2E00}-\x{2E7F}]/u", b"")?;
        br"/[^ \t\n\r\f\v][ \t\n\r\f\v]+/u".as_slice()
    };
    wprs_php::pcre::preg_match_all(pattern, &text)
        .map(|matches| matches.len())
        .map_err(|error| ThemeError::Unsupported(format!("time-to-read regex: {error:?}")))
}

pub(crate) fn time_to_read<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    if ctx.current_post().is_none() {
        return Ok(Vec::new());
    }
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(Vec::new());
    };
    let locale = wprs_options::get(ctx, "WPLANG", None)?;
    if locale.to_bool() && locale != Value::String(b"en_US".to_vec()) {
        return Err(ThemeError::Unsupported(
            "localized reading speed and word count".into(),
        ));
    }
    let text = content::get_the_content(ctx, &post)?;
    let total = word_count(&text, b"words")?;
    let rate = match attribute(block, &["averageReadingSpeed"]) {
        Some(Value::Float(value)) => *value,
        Some(Value::Null) | None => 189.0,
        Some(value) => value.to_int() as f64,
    };
    if rate <= 0.0 {
        return Err(ThemeError::Unsupported("non-positive reading speed".into()));
    }
    let mode = string(block, "displayMode").unwrap_or_else(|| b"time".to_vec());
    let display = if mode == b"time" {
        if boolean(block, "displayAsRange", true) {
            let min = ((total as f64 / rate * 0.8).round() as i64).max(1);
            let mut max = ((total as f64 / rate * 1.2).round() as i64).max(1);
            if min == max {
                max = min + 1;
            }
            format!("{min}–{max} minutes")
        } else {
            let minutes = ((total as f64 / rate).round() as i64).max(1);
            format!(
                "{minutes} {}",
                if minutes == 1 { "minute" } else { "minutes" }
            )
        }
    } else if mode == b"words" {
        require_unhooked(ctx, "number_format_i18n")?;
        let digits = total.to_string();
        let mut formatted = String::new();
        for (index, digit) in digits.chars().enumerate() {
            if index != 0 && (digits.len() - index) % 3 == 0 {
                formatted.push(',');
            }
            formatted.push(digit);
        }
        format!("{formatted} {}", if total == 1 { "word" } else { "words" })
    } else {
        String::new()
    };
    let align = string(block, "textAlign")
        .filter(|align| !align.is_empty() && align != b"0")
        .map(|align| [b"has-text-align-".as_slice(), &align].concat())
        .unwrap_or_default();
    Ok(wrap(
        "div",
        &wrapper(ctx, block, &align)?,
        display.as_bytes(),
    ))
}

pub(crate) fn term_name<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    let term_id = ctx.render_state().context.get(&key("termId")).cloned();
    let taxonomy = ctx.render_state().context.get(&key("taxonomy")).cloned();
    let term = if let (Some(term_id), Some(Value::String(taxonomy))) = (term_id, taxonomy) {
        if !taxonomy
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            return Err(ThemeError::Unsupported(
                "non-identifier term context taxonomy".into(),
            ));
        }
        let taxonomy = String::from_utf8_lossy(&taxonomy);
        let prefix = ctx.table_prefix();
        ctx.query_rows(&format!("SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id = {} AND tt.taxonomy = '{taxonomy}' LIMIT 1", term_id.to_int()))?.into_iter().next()
    } else {
        let Some(main) = ctx.theme_state().main.clone() else {
            return Ok(Vec::new());
        };
        match wprs_query::wp_query::get_queried_object(ctx, &main)?.0 {
            Some(wprs_query::wp_query::QueriedObject::Term(term)) => Some(term),
            _ => None,
        }
    };
    let Some(term) = term else {
        return Ok(Vec::new());
    };
    require_unhooked(ctx, "get_term")?;
    require_unhooked(
        ctx,
        &format!(
            "get_{}",
            String::from_utf8_lossy(&content::field(&term, "taxonomy"))
        ),
    )?;
    let mut name = content::field(&term, "name");
    if boolean(block, "isLink", false) {
        let link = wprs_feeds::permalinks::get_term_link(ctx, &term)?;
        name = [
            b"<a href=\"".as_slice(),
            &content::esc_url(ctx, &link)?,
            b"\">",
            &name,
            b"</a>",
        ]
        .concat();
    }
    let level = attribute(block, &["level"])
        .filter(|value| !matches!(value, Value::Null))
        .cloned()
        .unwrap_or(Value::Int(0));
    let tag = if level == Value::Int(0) {
        "p".to_string()
    } else {
        format!("h{}", level.to_int())
    };
    let mut classes = Vec::new();
    if let Some(align) = string(block, "textAlign") {
        classes.extend([b"has-text-align-".as_slice(), &align].concat());
    }
    if attribute(block, &["style", "elements", "link", "color", "text"]).is_some() {
        if !classes.is_empty() {
            classes.push(b' ');
        }
        classes.extend(b"has-link-color");
    }
    Ok(wrap(&tag, &wrapper(ctx, block, &classes)?, &name))
}

fn post_title<C: ThemeContext>(ctx: &mut C, post: &wprs_query::Row) -> Result<Vec<u8>, ThemeError> {
    let title = content::get_the_title(ctx, post)?;
    Ok(if title.is_empty() {
        b"(no title)".to_vec()
    } else {
        title
    })
}

fn breadcrumb_item(label: Vec<u8>, url: Option<Vec<u8>>, html: bool) -> Value {
    let mut item = wprs_php::PhpArray::new();
    item.insert(key("label"), Value::String(label));
    if let Some(url) = url {
        item.insert(key("url"), Value::String(url));
    }
    if html {
        item.insert(key("allow_html"), Value::Bool(true));
    }
    Value::Array(item)
}

fn add_term_breadcrumbs<C: ThemeContext>(
    ctx: &mut C,
    term: &wprs_query::Row,
    items: &mut Vec<Value>,
    current: bool,
) -> Result<(), ThemeError> {
    let taxonomy = content::field(term, "taxonomy");
    require_unhooked(ctx, "get_term")?;
    require_unhooked(ctx, "get_ancestors")?;
    require_unhooked(ctx, &format!("get_{}", String::from_utf8_lossy(&taxonomy)))?;
    let mut ancestors = Vec::new();
    let mut parent = Value::String(content::field(term, "parent")).to_int();
    let mut visited = vec![Value::String(content::field(term, "term_id")).to_int()];
    if wprs_model::registry::taxonomy(&taxonomy).is_some_and(|taxonomy| taxonomy.hierarchical) {
        while parent != 0 && !visited.contains(&parent) {
            visited.push(parent);
            let prefix = ctx.table_prefix();
            let Some(ancestor) = ctx.query_rows(&format!("SELECT t.*, tt.* FROM {prefix}terms t INNER JOIN {prefix}term_taxonomy tt ON t.term_id = tt.term_id WHERE t.term_id = {parent} LIMIT 1"))?.into_iter().next() else { break; };
            parent = Value::String(content::field(&ancestor, "parent")).to_int();
            ancestors.push(ancestor);
        }
    }
    for ancestor in ancestors.iter().rev() {
        let url = wprs_feeds::permalinks::get_term_link(ctx, ancestor)?;
        items.push(breadcrumb_item(
            content::field(ancestor, "name"),
            Some(url),
            false,
        ));
    }
    let url = if current {
        None
    } else {
        Some(wprs_feeds::permalinks::get_term_link(ctx, term)?)
    };
    items.push(breadcrumb_item(content::field(term, "name"), url, false));
    Ok(())
}

pub(crate) fn breadcrumbs<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
) -> Result<Vec<u8>, ThemeError> {
    let locale = wprs_options::get(ctx, "WPLANG", None)?;
    if locale.to_bool() && locale != Value::String(b"en_US".to_vec()) {
        return Err(ThemeError::Unsupported(
            "localized breadcrumb labels".into(),
        ));
    }
    let Some(main) = ctx.theme_state().main.clone() else {
        return Err(ThemeError::Unsupported(
            "breadcrumbs without main query".into(),
        ));
    };
    let variable = |name: &str| main.vars.get(&key(name)).map_or(0, Value::to_int);
    let show = wprs_options::get(ctx, "show_on_front", None)?;
    let front_id = wprs_options::get(ctx, "page_on_front", None)?.to_int();
    let is_front = (show == Value::String(b"posts".to_vec()) && main.flags.is_home)
        || (show == Value::String(b"page".to_vec())
            && front_id != 0
            && main.flags.is_page
            && wprs_query::wp_query::get_queried_object(ctx, &main)?.1 == front_id);
    if !boolean(block, "showOnHomePage", false) && is_front {
        return Ok(Vec::new());
    }
    if variable("paged") > 1 || variable("page") > 1 || variable("cpage") > 1 {
        return Err(ThemeError::Unsupported("paginated breadcrumb links".into()));
    }
    let mut items = Vec::new();
    if boolean(block, "showHomeItem", true) {
        let link = if is_front {
            None
        } else {
            Some(content::home_url(ctx, b"/")?)
        };
        items.push(breadcrumb_item(b"Home".to_vec(), link, false));
    }
    if main.flags.is_home {
        let posts_id = wprs_options::get(ctx, "page_for_posts", None)?.to_int();
        if posts_id != 0 {
            let title = match crate::comments::get_post(ctx, posts_id)? {
                Some(post) => post_title(ctx, &post)?,
                None => b"(no title)".to_vec(),
            };
            items.push(breadcrumb_item(title, None, false));
        }
    } else if is_front {
    } else if main.flags.is_search {
        let search = match main.vars.get(&key("s")) {
            Some(Value::String(search)) => search.clone(),
            _ => Vec::new(),
        };
        require_unhooked(ctx, "get_search_query")?;
        let search = crate::blocks::escaped(ctx, &search)?;
        let trimmed =
            wprs_formatting::chars::wp_trim_words(ctx, &search, 10, None).map_err(|error| {
                ThemeError::Unsupported(format!("breadcrumb search trim: {error:?}"))
            })?;
        items.push(breadcrumb_item(
            [b"Search results for: \"".as_slice(), &trimmed, b"\""].concat(),
            None,
            false,
        ));
    } else if main.flags.is_404 {
        items.push(breadcrumb_item(b"Page not found".to_vec(), None, false));
    } else if main.flags.is_archive {
        if main.flags.is_category || main.flags.is_tag || main.flags.is_tax {
            if let Some(wprs_query::wp_query::QueriedObject::Term(term)) =
                wprs_query::wp_query::get_queried_object(ctx, &main)?.0
            {
                add_term_breadcrumbs(ctx, &term, &mut items, true)?;
            }
        } else {
            return Err(ThemeError::Unsupported(
                "date, author and post-type archive breadcrumbs".into(),
            ));
        }
    } else {
        let Some((post_id, _)) = ctx.current_post() else {
            return Ok(Vec::new());
        };
        let post_id = Value::Int(post_id);
        let Some(post) = crate::comments::get_post(ctx, post_id.to_int())? else {
            return Ok(Vec::new());
        };
        let post_type = content::field(&post, "post_type");
        if !matches!(post_type.as_slice(), b"post" | b"page") {
            return Err(ThemeError::Unsupported(
                "custom post type and attachment breadcrumbs".into(),
            ));
        }
        let parent = Value::String(content::field(&post, "post_parent")).to_int();
        if post_type == b"post" && parent != 0 {
            return Err(ThemeError::Unsupported(
                "parented non-hierarchical post breadcrumbs".into(),
            ));
        }
        let show_terms =
            post_type == b"post" && (parent == 0 || boolean(block, "prefersTaxonomy", false));
        if post_type == b"post" {
            let page_for_posts = wprs_options::get(ctx, "page_for_posts", None)?.to_int();
            if show == Value::String(b"page".to_vec())
                && page_for_posts != 0
                && let Some(posts_page) = crate::comments::get_post(ctx, page_for_posts)?
            {
                {
                    let link = content::get_permalink(ctx, &posts_page)?;
                    let home = content::home_url(ctx, b"")?;
                    if link.strip_suffix(b"/").unwrap_or(&link)
                        != home.strip_suffix(b"/").unwrap_or(&home)
                    {
                        items.push(breadcrumb_item(
                            post_title(ctx, &posts_page)?,
                            Some(link),
                            false,
                        ));
                    }
                }
            }
        }
        if show_terms {
            require_unhooked(ctx, "block_core_breadcrumbs_post_type_settings")?;
            require_unhooked(ctx, "get_the_terms")?;
            for taxonomy in ["category", "post_tag"] {
                let terms = wprs_feeds::terms::get_the_terms(ctx, post_id.to_int(), taxonomy)?;
                if let Some(term) = terms.first() {
                    add_term_breadcrumbs(ctx, term, &mut items, false)?;
                    break;
                }
            }
        } else {
            require_unhooked(ctx, "get_post_ancestors")?;
            let mut ancestors = Vec::new();
            let mut parent = parent;
            let mut visited = vec![post_id.to_int()];
            while parent != 0 && !visited.contains(&parent) {
                visited.push(parent);
                let Some(ancestor) = crate::comments::get_post(ctx, parent)? else {
                    break;
                };
                parent = Value::String(content::field(&ancestor, "post_parent")).to_int();
                ancestors.push(ancestor);
            }
            for ancestor in ancestors.iter().rev() {
                items.push(breadcrumb_item(
                    post_title(ctx, ancestor)?,
                    Some(content::get_permalink(ctx, ancestor)?),
                    true,
                ));
            }
        }
        items.push(breadcrumb_item(post_title(ctx, &post)?, None, true));
    }
    if !boolean(block, "showCurrentItem", true) {
        items.pop();
    }
    let mut array = wprs_php::PhpArray::new();
    for (index, item) in items.into_iter().enumerate() {
        array.insert(Key::Int(index as i64), item);
    }
    let items = wprs_hooks::apply_filters(
        ctx,
        "block_core_breadcrumbs_items",
        Value::Array(array),
        &[],
    );
    if !items.to_bool() {
        return Ok(Vec::new());
    }
    let Value::Array(items) = items else {
        return Err(ThemeError::Unsupported(
            "non-array breadcrumb items filter".into(),
        ));
    };
    let mut html = Vec::new();
    for (_, item) in items.iter() {
        let Value::Array(item) = item else {
            return Err(ThemeError::Unsupported("non-array breadcrumb item".into()));
        };
        let Some(Value::String(label)) = item.get(&key("label")) else {
            return Err(ThemeError::Unsupported(
                "non-string breadcrumb label".into(),
            ));
        };
        let label = if item.get(&key("allow_html")).is_some_and(Value::to_bool) {
            if label.contains(&b'<') || label.contains(&b'>') {
                return Err(ThemeError::Unsupported(
                    "breadcrumb title wp_kses_post markup".into(),
                ));
            }
            label.clone()
        } else {
            match wprs_formatting::escaping::esc_html(ctx, label).map_err(|error| {
                ThemeError::Unsupported(format!("breadcrumb label escaping: {error:?}"))
            })? {
                Value::String(label) => label,
                _ => {
                    return Err(ThemeError::Unsupported(
                        "breadcrumb label filter coercion".into(),
                    ));
                }
            }
        };
        if let Some(Value::String(url)) = item.get(&key("url")).filter(|value| value.to_bool()) {
            html.extend(
                [
                    b"<li><a href=\"".as_slice(),
                    &content::esc_url(ctx, url)?,
                    b"\">",
                    &label,
                    b"</a></li>",
                ]
                .concat(),
            );
        } else {
            html.extend(
                [
                    b"<li><span aria-current=\"page\">".as_slice(),
                    &label,
                    b"</span></li>",
                ]
                .concat(),
            );
        }
    }
    let attrs = crate::blocks::wrapper_with_aria(ctx, block, b"", Some(b"Breadcrumbs"))?;
    let mut processor = TagProcessor::new(wrap(
        "nav",
        &attrs,
        &[b"<ol>".as_slice(), &html, b"</ol>"].concat(),
    ));
    processor.next_tag(None);
    let separator = string(block, "separator").unwrap_or_else(|| b"/".to_vec());
    let separator = content::replace(
        &content::replace(&separator, b"\\", b"\\\\"),
        b"\"",
        b"\\\"",
    );
    let mut style = [b"--separator: \"".as_slice(), &separator, b"\";"].concat();
    if let Some(Attribute::Value(existing)) = processor.get_attribute(b"style") {
        style.push(b' ');
        style.extend(existing);
    }
    processor.set_attribute(b"style", AttributeValue::Text(style));
    Ok(processor.get_updated_html())
}

#[cfg(test)]
mod tests {
    use super::word_count;

    #[test]
    fn reading_count_matches_pinned_word_rules() {
        assert_eq!(word_count(b"", b"words").unwrap(), 0);
        assert_eq!(word_count(b" \t\r\n", b"words").unwrap(), 0);
        assert_eq!(
            word_count(
                b"<p>Hello &amp; world</p><!-- hidden words -->42 foo--bar",
                b"words"
            )
            .unwrap(),
            4
        );
        assert_eq!(word_count("foo\u{a0}bar".as_bytes(), b"words").unwrap(), 1);
        assert_eq!(word_count("foo—bar".as_bytes(), b"words").unwrap(), 2);
    }

    #[test]
    fn reading_character_counts_replace_entities_and_astral_points() {
        assert_eq!(
            word_count("a &amp; 😀".as_bytes(), b"characters_excluding_spaces").unwrap(),
            3
        );
        assert_eq!(
            word_count("a &amp; 😀".as_bytes(), b"characters_including_spaces").unwrap(),
            5
        );
    }
}
