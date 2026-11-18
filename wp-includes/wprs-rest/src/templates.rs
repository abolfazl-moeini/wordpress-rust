//! WP_REST_Templates_Controller::get_template_fallback (`/wp/v2/templates/lookup`)
//! for the active bundled theme's template files, with resolve_pattern_blocks.
use crate::url::rest_url;
use crate::{
    Links, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link, assoc, can,
    require_unhooked, text, unsupported,
};
use wprs_blocks::Block;
use wprs_php::{Key, PhpArray, Value};

/// get_post_types() and get_taxonomies() names, in registration order.
const POST_TYPES: &[&str] = &[
    "post",
    "page",
    "attachment",
    "revision",
    "nav_menu_item",
    "custom_css",
    "customize_changeset",
    "oembed_cache",
    "user_request",
    "wp_block",
    "wp_template",
    "wp_template_part",
    "wp_global_styles",
    "wp_navigation",
    "wp_font_family",
    "wp_font_face",
];
const TAXONOMIES: &[&str] = &[
    "category",
    "post_tag",
    "nav_menu",
    "link_category",
    "post_format",
    "wp_theme",
    "wp_template_part_area",
    "wp_pattern_category",
];
const VALID_TYPES: &[&str] = &[
    "404",
    "archive",
    "attachment",
    "author",
    "category",
    "date",
    "embed",
    "frontpage",
    "home",
    "index",
    "page",
    "paged",
    "privacypolicy",
    "search",
    "single",
    "singular",
    "tag",
    "taxonomy",
];

/// get_template_hierarchy( $slug, $is_custom, $template_prefix ).
pub(crate) fn template_hierarchy<C: RestContext>(
    ctx: &mut C,
    slug: &str,
    is_custom: bool,
    prefix: &str,
) -> Result<Vec<String>, RestError> {
    let filtered =
        |ctx: &mut C, kind: &str, items: Vec<String>| -> Result<Vec<String>, RestError> {
            require_unhooked(ctx, &format!("{kind}_template_hierarchy"))?;
            Ok(items)
        };
    if slug == "index" {
        return filtered(ctx, "index", vec!["index".into()]);
    }
    if is_custom {
        return filtered(
            ctx,
            "page",
            vec!["page".into(), "singular".into(), "index".into()],
        );
    }
    if slug == "front-page" {
        return filtered(
            ctx,
            "frontpage",
            vec!["front-page".into(), "home".into(), "index".into()],
        );
    }
    let mut hierarchy = vec![slug.to_string()];
    if !prefix.is_empty() {
        let kind = prefix.split('-').next().unwrap_or_default();
        if prefix != slug && prefix != kind {
            hierarchy.push(prefix.into());
        }
        if slug != kind {
            hierarchy.push(kind.into());
        }
    } else if let Some((kind, rest)) = slug.split_once('-')
        && matches!(kind, "author" | "category" | "archive" | "tag" | "page")
        && !rest.is_empty()
    {
        hierarchy.push(kind.into());
    } else if let Some((kind, rest)) = slug.split_once('-')
        && matches!(kind, "taxonomy" | "single")
        && !rest.is_empty()
    {
        let items = if kind == "single" {
            POST_TYPES
        } else {
            TAXONOMIES
        };
        for item in items {
            if !rest.starts_with(item) {
                continue;
            }
            if rest == *item {
                hierarchy.push(kind.into());
                break;
            }
            if rest.len() > item.len() + 1 {
                hierarchy.push(format!("{kind}-{item}"));
                hierarchy.push(kind.into());
                break;
            }
        }
    }
    if ["author", "taxonomy", "category", "tag"]
        .iter()
        .any(|p| slug.starts_with(p))
        || slug == "date"
    {
        hierarchy.push("archive".into());
    }
    if slug == "attachment" {
        hierarchy.push("single".into());
    }
    if slug.starts_with("single") || slug.starts_with("page") || slug == "attachment" {
        hierarchy.push("singular".into());
    }
    hierarchy.push("index".into());
    let source = if prefix.is_empty() { slug } else { prefix };
    let kind = source.split('-').next().unwrap_or_default();
    if VALID_TYPES.contains(&kind) {
        return filtered(ctx, kind, hierarchy);
    }
    Ok(hierarchy)
}

/// get_items_permissions_check / get_item_permissions_check.
pub(crate) fn read_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if can(ctx, b"edit_posts", &[])? {
        return Ok(Ok(()));
    }
    for name in crate::discovery::show_in_rest_types() {
        let Some(args) = crate::type_objects::post_type_args(name) else {
            return unsupported(format!("post type caps of {name}"));
        };
        let cap = crate::type_objects::edit_posts_cap(args);
        if can(ctx, cap.as_bytes(), &[])? {
            return Ok(Ok(()));
        }
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_manage_templates",
        message: "Sorry, you are not allowed to access the templates on this site.",
        status: crate::auth_required_code(ctx),
    }))
}

/// permissions_check (create, update and delete).
pub(crate) fn manage_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if !can(ctx, b"edit_theme_options", &[])? {
        return Ok(Err(RestErrorResponse {
            code: "rest_cannot_manage_templates",
            message: "Sorry, you are not allowed to access the templates on this site.",
            status: crate::auth_required_code(ctx),
        }));
    }
    Ok(Ok(()))
}

fn attr<'a>(block: &'a Block, name: &str) -> Option<&'a Value> {
    match &block.attrs {
        Value::Array(attrs) => attrs.get(&Key::from_bytes(name.as_bytes().to_vec())),
        _ => None,
    }
}

/// resolve_pattern_blocks( $blocks ), with its static `$inner_content` and
/// `$seen_refs` as explicit state.
pub(crate) struct PatternState {
    pub(crate) inner_content: Option<Vec<Option<Vec<u8>>>>,
    pub(crate) seen: Vec<String>,
}

pub(crate) fn resolve_pattern_blocks<C: RestContext>(
    ctx: &mut C,
    theme: &'static wprs_theme::bundled::Bundled,
    mut blocks: Vec<Block>,
    state: &mut PatternState,
) -> Result<Vec<Block>, RestError> {
    let mut i = 0;
    while i < blocks.len() {
        if blocks[i].name.as_deref() == Some(b"core/pattern") {
            let slug = match attr(&blocks[i], "slug") {
                Some(value) if value.to_bool() => value.clone(),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let Value::String(slug) = slug else {
                return unsupported("non-string pattern slugs");
            };
            let slug = String::from_utf8(slug)
                .map_err(|_| RestError::Unsupported("non-UTF-8 pattern slug".into()))?;
            if state.seen.contains(&slug) {
                // array_splice( $blocks, $i, 1 ) without an inner content update.
                blocks.remove(i);
                continue;
            }
            let Some(content) = wprs_theme::patterns::registered_content(ctx, theme, &slug)? else {
                i += 1;
                continue;
            };
            let Some(meta) = wprs_theme::patterns::theme_pattern(theme, &slug) else {
                return unsupported(format!("metadata of pattern {slug}"));
            };
            let trimmed = wprs_auth::pluggable::php_trim(content.as_bytes());
            let mut to_insert = wprs_blocks::Parser::new(trimmed).parse();
            if to_insert.len() == 1 {
                let mut metadata = match attr(&to_insert[0], "metadata") {
                    Some(Value::Array(m)) => m.clone(),
                    None => PhpArray::new(),
                    Some(_) => return unsupported("non-array block metadata"),
                };
                metadata.insert(
                    Key::from_bytes(b"patternName".to_vec()),
                    text(slug.as_bytes()),
                );
                for (key, pattern_key) in [
                    ("name", "title"),
                    ("description", "description"),
                    ("categories", "categories"),
                ] {
                    let from_pattern = &meta[pattern_key];
                    let value = if !from_pattern.is_null() {
                        Value::from_json(from_pattern.clone())
                    } else {
                        match metadata.get(&Key::from_bytes(key.as_bytes().to_vec())) {
                            Some(value) => value.clone(),
                            None => Value::Null,
                        }
                    };
                    if !value.to_bool() {
                        continue;
                    }
                    let sanitized = match value {
                        Value::Array(items) => {
                            let mut out = PhpArray::new();
                            for (k, item) in items.iter() {
                                out.insert(k.clone(), sanitize(ctx, item.clone())?);
                            }
                            Value::Array(out)
                        }
                        other => sanitize(ctx, other)?,
                    };
                    metadata.insert(Key::from_bytes(key.as_bytes().to_vec()), sanitized);
                }
                match &mut to_insert[0].attrs {
                    Value::Array(attrs) => {
                        attrs.insert(
                            Key::from_bytes(b"metadata".to_vec()),
                            Value::Array(metadata),
                        );
                    }
                    _ => return unsupported("non-array block attributes"),
                }
            }
            state.seen.push(slug.clone());
            let previous = state.inner_content.take();
            let to_insert = resolve_pattern_blocks(ctx, theme, to_insert, state)?;
            state.inner_content = previous;
            state.seen.retain(|s| s != &slug);
            let count = to_insert.len();
            blocks.splice(i..=i, to_insert);
            if let Some(inner) = state.inner_content.as_mut().filter(|c| !c.is_empty()) {
                let nulls: Vec<usize> = inner
                    .iter()
                    .enumerate()
                    .filter(|(_, chunk)| chunk.is_none())
                    .map(|(at, _)| at)
                    .collect();
                let Some(&at) = nulls.get(i) else {
                    return unsupported("pattern blocks without an inner content slot");
                };
                inner.splice(at..=at, std::iter::repeat_n(None, count));
            }
            i += count;
        } else {
            if !blocks[i].inner_blocks.is_empty() {
                let previous = state.inner_content.take();
                state.inner_content = Some(blocks[i].inner_content.clone());
                let inner = std::mem::take(&mut blocks[i].inner_blocks);
                blocks[i].inner_blocks = resolve_pattern_blocks(ctx, theme, inner, state)?;
                blocks[i].inner_content = state.inner_content.take().unwrap_or_default();
                state.inner_content = previous;
            }
            i += 1;
        }
    }
    Ok(blocks)
}

fn sanitize<C: RestContext>(ctx: &mut C, value: Value) -> Result<Value, RestError> {
    wprs_formatting::text::sanitize_text_field(ctx, value)
        .map_err(|e| RestError::Unsupported(format!("{e:?}")))
}

/// WP_REST_Templates_Controller::get_template_fallback for wp_template.
pub(crate) fn lookup<C: RestContext + 'static>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    for hook in [
        "pre_get_block_templates",
        "get_block_templates",
        "get_block_file_template",
        "hooked_block_types",
        "rest_prepare_wp_template",
        "default_template_types",
        "theme_templates",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let theme = crate::global_styles::active_theme(ctx)?;
    let slug = match q.string("slug") {
        Some(slug) => String::from_utf8(slug.to_vec())
            .map_err(|_| RestError::Unsupported("non-UTF-8 template slug".into()))?,
        None => return unsupported("template lookups without a slug"),
    };
    if q.bool("is_custom").is_some() || q.string("template_prefix").is_some() {
        return unsupported("template lookups with is_custom or template_prefix");
    }
    let hierarchy = template_hierarchy(ctx, &slug, false, "")?;
    // resolve_block_template: the database templates among the hierarchy
    // slugs override theme files; only theme files are ported here.
    let p = ctx.table_prefix();
    let mut names = String::new();
    for (at, name) in hierarchy.iter().enumerate() {
        if name
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        {
            return unsupported("template slugs outside the safe subset");
        }
        if at > 0 {
            names.push(',');
        }
        names.push_str(&format!("'{name}'"));
    }
    let stored = ctx.query_column(&format!(
        "SELECT COUNT(*) FROM {p}posts WHERE post_type = 'wp_template' AND post_status IN ('auto-draft','draft','publish') AND post_name IN ({names})"
    ))?;
    if stored.first().is_some_and(|n| n != b"0") {
        return unsupported("database templates in template lookups");
    }
    // resolve_block_template: the first hierarchy slug with a theme file;
    // theme files are never empty, so the fallback loop stops there.
    let found = hierarchy
        .iter()
        .find(|name| wprs_theme::files::file(theme.stylesheet, "wp_template", name).is_some())
        .cloned();
    let Some(template_slug) = found else {
        return Ok(Ok(RestResponse::new(Value::Object {
            class: "stdClass".into(),
            properties: PhpArray::new(),
        })));
    };
    prepare(ctx, theme, &template_slug)
}

/// The default template types' (title, description) for a slug.
fn default_type(slug: &str) -> Option<(String, String)> {
    let Value::Array(types) = crate::themes::default_template_types() else {
        return None;
    };
    types.iter().find_map(|(_, item)| {
        let Value::Array(item) = item else {
            return None;
        };
        let get = |k: &str| match item.get(&Key::from_bytes(k.as_bytes().to_vec())) {
            Some(Value::String(s)) => String::from_utf8_lossy(s).into_owned(),
            _ => String::new(),
        };
        (get("slug") == slug).then(|| (get("title"), get("description")))
    })
}

/// _build_block_template_result_from_file + prepare_item_for_response in
/// the view context.
fn prepare<C: RestContext + 'static>(
    ctx: &mut C,
    theme: &'static wprs_theme::bundled::Bundled,
    slug: &str,
) -> Outcome {
    let Some(template) = wprs_theme::template::get_block_template(
        ctx,
        &format!("{}//{slug}", theme.stylesheet),
        "wp_template",
    )?
    else {
        return unsupported("a vanished template file");
    };
    if template.source != "theme" {
        return unsupported("database templates in template lookups");
    }
    // _add_block_template_info: customTemplates titles from theme.json.
    let theme_json: serde_json::Value = serde_json::from_str(theme.theme_json)
        .map_err(|_| RestError::Unsupported("theme.json".into()))?;
    let custom = theme_json["customTemplates"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t["name"] == slug);
    let mut title = custom
        .and_then(|t| t["title"].as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or(slug)
        .to_string();
    let mut description = String::new();
    let mut is_custom = true;
    if let Some((default_title, default_description)) = default_type(slug) {
        title = default_title;
        description = default_description;
        is_custom = false;
    }
    let blocks = wprs_blocks::Parser::new(template.content.as_bytes()).parse();
    let mut state = PatternState {
        inner_content: None,
        seen: Vec::new(),
    };
    let blocks = resolve_pattern_blocks(ctx, theme, blocks, &mut state)?;
    let content = wprs_blocks::serialize::blocks(&blocks)
        .map_err(|e| RestError::Unsupported(e.to_string()))?;
    let name = wprs_theme::theme_info::file_header(theme, "Name");
    let author_text = if name.is_empty() {
        theme.stylesheet.to_string()
    } else {
        name
    };
    let data = assoc(vec![
        ("id", text(template.id.as_bytes())),
        ("theme", text(template.theme.as_bytes())),
        ("content", assoc(vec![("raw", text(&content))])),
        ("slug", text(template.slug.as_bytes())),
        ("source", text(b"theme")),
        ("origin", Value::Null),
        ("type", text(b"wp_template")),
        ("description", text(description.as_bytes())),
        (
            "title",
            assoc(vec![
                ("raw", text(title.as_bytes())),
                ("rendered", text(title.as_bytes())),
            ]),
        ),
        ("status", text(b"publish")),
        ("wp_id", Value::Int(0)),
        ("has_theme_file", Value::Bool(true)),
        ("is_custom", Value::Bool(is_custom)),
        ("author", Value::Int(0)),
        ("modified", Value::Null),
        ("date", Value::Null),
        ("author_text", text(author_text.as_bytes())),
        ("original_source", text(b"theme")),
    ]);
    let mut response = RestResponse::new(data);
    let mut links = Links::new();
    let self_href = rest_url(ctx, format!("/wp/v2/templates/{}", template.id).as_bytes())?;
    add_link(&mut links, "self", self_href.clone(), Vec::new());
    let collection = rest_url(ctx, b"/wp/v2/templates")?;
    add_link(&mut links, "collection", collection, Vec::new());
    let about = rest_url(ctx, b"wp/v2/types/wp_template")?;
    add_link(&mut links, "about", about, Vec::new());
    // A theme file template has no wp_id, so no revision links.
    if can(ctx, b"edit_theme_options", &[])? {
        add_link(
            &mut links,
            "https://api.w.org/action-publish",
            self_href.clone(),
            Vec::new(),
        );
    }
    if can(ctx, b"unfiltered_html", &[])? {
        add_link(
            &mut links,
            "https://api.w.org/action-unfiltered-html",
            self_href,
            Vec::new(),
        );
    }
    response.links = links;
    Ok(Ok(response))
}
