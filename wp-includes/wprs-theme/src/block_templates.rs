//! block-template-utils.php: WP_Block_Template objects for the active
//! bundled block theme, from its compiled template files and from stored
//! wp_template / wp_template_part posts (get_block_templates,
//! get_block_template, get_block_file_template and the
//! _build_block_template_result_from_* builders).
//!
//! No plugin registers templates (WP_Block_Templates_Registry is empty) and
//! no hooked blocks exist; filters that would change either refuse.
use crate::{ThemeError, bundled::Bundled, files};
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::{QueryContext, Row, wp_query::post_field};

/// A WP_Block_Template.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockTemplate {
    pub id: String,
    pub theme: String,
    pub slug: String,
    /// `type`: wp_template or wp_template_part.
    pub kind: String,
    pub source: String,
    pub origin: Option<String>,
    pub content: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub wp_id: Option<i64>,
    pub has_theme_file: bool,
    pub is_custom: bool,
    pub author: Option<i64>,
    pub post_types: Option<Vec<String>>,
    pub area: Option<String>,
    pub modified: Option<String>,
    pub date: Option<String>,
}

/// The get_block_templates() query arguments the core callers use.
#[derive(Debug, Clone, Default)]
pub struct TemplateQuery {
    pub wp_id: Option<i64>,
    pub area: Option<String>,
    pub post_type: Option<String>,
    pub slug_in: Vec<String>,
}

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
fn field(row: &Row, name: &str) -> String {
    String::from_utf8_lossy(post_field(row, name).unwrap_or_default()).into_owned()
}
fn literal(value: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("X'");
    for byte in value.bytes() {
        write!(out, "{byte:02x}").expect("String write");
    }
    out.push('\'');
    out
}

/// get_default_block_template_types() without filters: (slug, title,
/// description), the post format archives last.
pub fn default_template_types() -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = [
        ("index", "Index", "Used as a fallback template for all pages when a more specific template is not defined."),
        ("home", "Blog Home", "Displays the latest posts as either the site homepage or as the \"Posts page\" as defined under reading settings. If it exists, the Front Page template overrides this template when posts are shown on the homepage."),
        ("front-page", "Front Page", "Displays your site's homepage, whether it is set to display latest posts or a static page. The Front Page template takes precedence over all templates."),
        ("singular", "Single Entries", "Displays any single entry, such as a post or a page. This template will serve as a fallback when a more specific template (e.g. Single Post, Page, or Attachment) cannot be found."),
        ("single", "Single Posts", "Displays a single post on your website unless a custom template has been applied to that post or a dedicated template exists."),
        ("page", "Pages", "Displays a static page unless a custom template has been applied to that page or a dedicated template exists."),
        ("archive", "All Archives", "Displays any archive, including posts by a single author, category, tag, taxonomy, custom post type, and date. This template will serve as a fallback when more specific templates (e.g. Category or Tag) cannot be found."),
        ("author", "Author Archives", "Displays a single author's post archive. This template will serve as a fallback when a more specific template (e.g. Author: Admin) cannot be found."),
        ("category", "Category Archives", "Displays a post category archive. This template will serve as a fallback when a more specific template (e.g. Category: Recipes) cannot be found."),
        ("taxonomy", "Taxonomy", "Displays a custom taxonomy archive. Like categories and tags, taxonomies have terms which you use to classify things. For example: a taxonomy named \"Art\" can have multiple terms, such as \"Modern\" and \"18th Century.\" This template will serve as a fallback when a more specific template (e.g. Taxonomy: Art) cannot be found."),
        ("date", "Date Archives", "Displays a post archive when a specific date is visited (e.g., example.com/2023/)."),
        ("tag", "Tag Archives", "Displays a post tag archive. This template will serve as a fallback when a more specific template (e.g. Tag: Pizza) cannot be found."),
        ("attachment", "Attachment Pages", "Displays when a visitor views the dedicated page that exists for any media attachment."),
        ("search", "Search Results", "Displays when a visitor performs a search on your website."),
        ("privacy-policy", "Privacy Policy", "Displays your site's Privacy Policy page."),
        ("404", "Page: 404", "Displays when a visitor views a non-existent page, such as a dead link or a mistyped URL."),
    ]
    .into_iter()
    .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
    .collect();
    for (slug, name) in [
        ("standard", "Standard"),
        ("aside", "Aside"),
        ("chat", "Chat"),
        ("gallery", "Gallery"),
        ("link", "Link"),
        ("image", "Image"),
        ("quote", "Quote"),
        ("status", "Status"),
        ("video", "Video"),
        ("audio", "Audio"),
    ] {
        out.push((
            format!("taxonomy-post_format-post-format-{slug}"),
            format!("Post Format: {name}"),
            format!("Displays the {name} post format archive."),
        ));
    }
    out
}

fn default_type(slug: &str) -> Option<(String, String)> {
    default_template_types()
        .into_iter()
        .find(|(s, _, _)| s == slug)
        .map(|(_, title, description)| (title, description))
}

/// get_allowed_block_template_part_areas() without filters: (area, label,
/// description, icon, area_tag).
pub const TEMPLATE_PART_AREAS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "uncategorized",
        "General",
        "General templates often perform a specific role like displaying post content, and are not tied to any particular area.",
        "layout",
        "div",
    ),
    (
        "header",
        "Header",
        "The Header template defines a page area that typically contains a title, logo, and main navigation.",
        "header",
        "header",
    ),
    (
        "footer",
        "Footer",
        "The Footer template defines a page area that typically contains site credits, social links, or any other combination of blocks.",
        "footer",
        "footer",
    ),
    (
        "navigation-overlay",
        "Navigation Overlay",
        "The Navigation Overlay template defines an overlay area that typically contains navigation links and can be toggled open and closed.",
        "navigation-overlay",
        "div",
    ),
];

/// Filters the block templates and areas read here.
pub fn require_unfiltered<C: QueryContext>(ctx: &mut C) -> Result<(), ThemeError> {
    for hook in [
        "default_wp_template_part_areas",
        "default_template_types",
        "pre_get_block_templates",
        "get_block_templates",
        "pre_get_block_template",
        "get_block_template",
        "pre_get_block_file_template",
        "get_block_file_template",
        "hooked_block_types",
        "theme_file_path",
        "stylesheet_directory",
        "template_directory",
        "pre_get_posts",
        "posts_pre_query",
        "posts_where",
        "posts_clauses",
        "posts_results",
        "the_posts",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks for block templates"));
        }
    }
    Ok(())
}

/// _filter_block_template_part_area.
pub fn filter_area(area: &str) -> String {
    if TEMPLATE_PART_AREAS.iter().any(|(a, ..)| *a == area) {
        area.to_string()
    } else {
        "uncategorized".to_string()
    }
}

/// A theme file entry (_get_block_template_file / _get_block_templates_files).
struct FileEntry {
    slug: String,
    title: Option<String>,
    area: Option<String>,
    post_types: Option<Vec<String>>,
}

fn theme_json(theme: &Bundled) -> Result<serde_json::Value, ThemeError> {
    serde_json::from_str(theme.theme_json).map_err(|_| ThemeError::Unsupported("theme.json".into()))
}

/// _add_block_template_info / _add_block_template_part_area_info.
fn file_entry(theme: &Bundled, kind: &str, slug: &str) -> Result<FileEntry, ThemeError> {
    let data = theme_json(theme)?;
    let mut entry = FileEntry {
        slug: slug.to_string(),
        title: None,
        area: None,
        post_types: None,
    };
    if kind == "wp_template_part" {
        // wp_get_theme_data_template_parts: the last templateParts entry
        // with the name wins.
        let found = data["templateParts"]
            .as_array()
            .into_iter()
            .flatten()
            .rfind(|part| part["name"] == slug);
        match found {
            Some(part) if part.get("area").is_some_and(|a| !a.is_null()) => {
                entry.title = Some(part["title"].as_str().unwrap_or(slug).to_string());
                let area = part["area"].as_str().ok_or_else(|| {
                    ThemeError::Unsupported("non-string template part area".into())
                })?;
                entry.area = Some(filter_area(area));
            }
            _ => entry.area = Some("uncategorized".into()),
        }
    } else {
        // wp_get_theme_data_custom_templates: title defaults to the name,
        // postTypes to array( 'page' ).
        let found = data["customTemplates"]
            .as_array()
            .into_iter()
            .flatten()
            .rfind(|t| t["name"] == slug);
        if let Some(custom) = found {
            entry.title = Some(custom["title"].as_str().unwrap_or(slug).to_string());
            entry.post_types = Some(match custom["postTypes"].as_array() {
                Some(types) => types
                    .iter()
                    .map(|t| t.as_str().unwrap_or_default().to_string())
                    .collect(),
                None => vec!["page".to_string()],
            });
        }
    }
    Ok(entry)
}

/// _get_block_template_file for the active theme.
fn template_file(theme: &Bundled, kind: &str, slug: &str) -> Result<Option<FileEntry>, ThemeError> {
    if files::file(theme.stylesheet, kind, slug).is_none() {
        return Ok(None);
    }
    file_entry(theme, kind, slug).map(Some)
}

/// apply_block_hooks_to_content with no hooked blocks: the theme attribute
/// injected into template-part blocks, re-serialized.
fn hooked_content(content: &str, stylesheet: &str) -> Result<String, ThemeError> {
    crate::template::inject_theme_attribute(content, stylesheet)
}

/// _build_block_template_result_from_file.
fn from_file(theme: &Bundled, entry: &FileEntry, kind: &str) -> Result<BlockTemplate, ThemeError> {
    let Some(raw) = files::file(theme.stylesheet, kind, &entry.slug) else {
        return unsupported("a vanished template file");
    };
    let mut template = BlockTemplate {
        id: format!("{}//{}", theme.stylesheet, entry.slug),
        theme: theme.stylesheet.to_string(),
        slug: entry.slug.clone(),
        kind: kind.to_string(),
        source: "theme".into(),
        origin: None,
        content: hooked_content(raw, theme.stylesheet)?,
        title: entry
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| entry.slug.clone()),
        description: String::new(),
        status: "publish".into(),
        wp_id: None,
        has_theme_file: true,
        is_custom: true,
        author: None,
        post_types: None,
        area: None,
        modified: None,
        date: None,
    };
    if kind == "wp_template" {
        if let Some((title, description)) = default_type(&entry.slug) {
            template.description = description;
            template.title = title;
            template.is_custom = false;
        }
        template.post_types = entry.post_types.clone();
    } else {
        template.area = entry.area.clone();
    }
    Ok(template)
}

fn term_names<C: QueryContext>(
    ctx: &mut C,
    id: i64,
    taxonomy: &str,
) -> Result<Vec<String>, ThemeError> {
    let p = ctx.table_prefix();
    // get_the_terms: wp_get_object_terms ordered by name ASC.
    Ok(ctx
        .query_column(&format!(
            "SELECT t.name FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id INNER JOIN {p}term_relationships AS tr ON tr.term_taxonomy_id = tt.term_taxonomy_id WHERE tt.taxonomy IN ({}) AND tr.object_id IN ({id}) ORDER BY t.name ASC",
            literal(taxonomy)
        ))?
        .into_iter()
        .map(|name| String::from_utf8_lossy(&name).into_owned())
        .collect())
}

/// get_post_meta( $id, $key, true ).
pub fn single_meta<C: QueryContext>(ctx: &mut C, id: i64, key: &str) -> Result<String, ThemeError> {
    let p = ctx.table_prefix();
    Ok(ctx
        .query_column(&format!(
            "SELECT meta_value FROM {p}postmeta WHERE post_id = {id} AND meta_key = {} ORDER BY meta_id ASC LIMIT 1",
            literal(key)
        ))?
        .into_iter()
        .next()
        .map(|v| String::from_utf8_lossy(&v).into_owned())
        .unwrap_or_default())
}

fn php_empty(value: &str) -> bool {
    value.is_empty() || value == "0"
}

/// _build_block_template_result_from_post for a stored (non-revision)
/// template post. None for the WP_Error of a post without a theme term.
pub fn from_post<C: crate::ThemeContext>(
    ctx: &mut C,
    post: &Row,
) -> Result<Option<BlockTemplate>, ThemeError> {
    let (stylesheet, theme) = crate::bundled::current(ctx)?;
    let id: i64 = field(post, "ID")
        .parse()
        .map_err(|_| ThemeError::Unsupported("non-numeric template ID".into()))?;
    // A revision takes its parent's post_name and post_type, and the
    // parent's terms and meta.
    let mut kind = field(post, "post_type");
    let mut slug = field(post, "post_name");
    let mut source = id;
    if kind == "revision" {
        let parent: i64 = field(post, "post_parent").parse().unwrap_or(0);
        let p = ctx.table_prefix();
        let Some(parent_row) = ctx
            .query_rows(&format!(
                "SELECT {POST_COLUMNS} FROM {p}posts WHERE ID = {parent} LIMIT 1"
            ))?
            .into_iter()
            .next()
        else {
            return unsupported("template revisions without a parent");
        };
        kind = field(&parent_row, "post_type");
        slug = field(&parent_row, "post_name");
        source = parent;
    }
    if kind != "wp_template" && kind != "wp_template_part" {
        return unsupported("other post types as block templates");
    }
    let Some(theme_term) = term_names(ctx, source, "wp_theme")?.into_iter().next() else {
        return Ok(None);
    };
    let area = if kind == "wp_template_part" {
        term_names(ctx, source, "wp_template_part_area")?
            .into_iter()
            .next()
    } else {
        None
    };
    let origin = single_meta(ctx, source, "origin")?;
    let suggestion = single_meta(ctx, source, "is_wp_suggestion")?;
    let theme_file = match theme {
        Some(theme) if stylesheet == theme_term => template_file(theme, &kind, &slug)?,
        _ => None,
    };
    let has_theme_file = theme_file.is_some();
    let mut template = BlockTemplate {
        id: format!("{theme_term}//{slug}"),
        theme: theme_term,
        slug: slug.clone(),
        kind: kind.clone(),
        source: "custom".into(),
        origin: (!php_empty(&origin)).then_some(origin),
        content: field(post, "post_content"),
        title: field(post, "post_title"),
        description: field(post, "post_excerpt"),
        status: field(post, "post_status"),
        wp_id: Some(id),
        has_theme_file,
        is_custom: php_empty(&suggestion),
        author: Some(field(post, "post_author").parse().unwrap_or(0)),
        post_types: None,
        area: None,
        modified: Some(field(post, "post_modified")),
        date: Some(field(post, "post_date")),
    };
    if kind == "wp_template" {
        if has_theme_file {
            template.post_types = theme_file.and_then(|f| f.post_types);
        }
        if default_type(&slug).is_some() {
            template.is_custom = false;
        }
        if template.description.is_empty()
            && (template.title.is_empty() || template.title == template.slug)
            && [
                "author-",
                "page-",
                "single-",
                "tag-",
                "category-",
                "taxonomy-",
            ]
            .iter()
            .any(|prefix| {
                slug.find(prefix)
                    .is_some_and(|at| slug.len() > at + prefix.len())
            })
        {
            return unsupported("titles of stored post- and term-specific templates");
        }
    } else {
        template.area = area;
    }
    if kind == "wp_template_part"
        && !single_meta(ctx, source, "_wp_ignored_hooked_blocks")?.is_empty()
    {
        return unsupported("template parts with ignored hooked blocks metadata");
    }
    template.content = hooked_content(&template.content, stylesheet)?;
    Ok(Some(template))
}

const POST_COLUMNS: &str = "ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count";

fn theme_term_clause(p: &str, taxonomy: &str, name: &str) -> String {
    format!(
        "{p}posts.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = {} AND t.name = {})",
        literal(taxonomy),
        literal(name)
    )
}

/// get_block_templates( $query, $template_type ).
pub fn get_block_templates<C: crate::ThemeContext>(
    ctx: &mut C,
    query: &TemplateQuery,
    kind: &str,
) -> Result<Vec<BlockTemplate>, ThemeError> {
    if kind != "wp_template" && kind != "wp_template_part" {
        return unsupported("block templates of another post type");
    }
    require_unfiltered(ctx)?;
    let (stylesheet, theme) = crate::bundled::current(ctx)?;
    let p = ctx.table_prefix();
    let mut clauses = vec![
        theme_term_clause(&p, "wp_theme", stylesheet),
        format!("{p}posts.post_type = {}", literal(kind)),
    ];
    if kind == "wp_template_part"
        && let Some(area) = &query.area
    {
        clauses.push(theme_term_clause(&p, "wp_template_part_area", area));
    }
    if !query.slug_in.is_empty() {
        let names: Vec<String> = query.slug_in.iter().map(|s| literal(s)).collect();
        clauses.push(format!("{p}posts.post_name IN ({})", names.join(",")));
    }
    match query.wp_id {
        Some(id) => {
            clauses.push(format!("{p}posts.ID = {id}"));
            clauses.push(format!(
                "{p}posts.post_status IN ('auto-draft','draft','publish')"
            ));
        }
        None => clauses.push(format!("{p}posts.post_status = 'publish'")),
    }
    let mut limit = String::new();
    if !query.slug_in.is_empty() {
        let mut unique = query.slug_in.clone();
        unique.sort();
        unique.dedup();
        limit = format!(" LIMIT 0, {}", unique.len());
    }
    let rows = ctx.query_rows(&format!(
        "SELECT {POST_COLUMNS} FROM {p}posts WHERE 1=1 AND {} ORDER BY {p}posts.post_date DESC{limit}",
        clauses.join(" AND ")
    ))?;
    let post_type = query.post_type.as_deref().unwrap_or("");
    let mut result = Vec::new();
    for row in &rows {
        let Some(template) = from_post(ctx, row)? else {
            continue;
        };
        if !post_type.is_empty() && !template.is_custom {
            continue;
        }
        if !post_type.is_empty()
            && let Some(types) = &template.post_types
            && !types.iter().any(|t| t == post_type)
        {
            continue;
        }
        result.push(template);
    }
    // A classic theme has no block template files.
    if query.wp_id.is_none()
        && let Some(theme) = theme
    {
        let skip: Vec<String> = result.iter().map(|t| t.slug.clone()).collect();
        let defaults: Vec<String> = default_template_types()
            .into_iter()
            .map(|(s, ..)| s)
            .collect();
        for slug in files::slugs(theme.stylesheet, kind) {
            if !query.slug_in.is_empty() && !query.slug_in.iter().any(|s| s == slug) {
                continue;
            }
            if skip.iter().any(|s| s == slug) {
                continue;
            }
            let entry = file_entry(theme, kind, slug)?;
            if kind == "wp_template_part"
                && query
                    .area
                    .as_ref()
                    .is_some_and(|area| entry.area.as_ref() != Some(area))
            {
                continue;
            }
            match (&query.post_type, &entry.post_types) {
                (None, _) => result.push(from_file(theme, &entry, kind)?),
                (Some(pt), Some(types)) if types.iter().any(|t| t == pt) => {
                    result.push(from_file(theme, &entry, kind)?)
                }
                (Some(_), None) if !defaults.iter().any(|d| d == slug) => {
                    result.push(from_file(theme, &entry, kind)?);
                }
                _ => {}
            }
        }
    }
    Ok(result)
}

/// get_block_file_template( $id, $template_type ).
pub fn get_block_file_template<C: crate::ThemeContext>(
    ctx: &mut C,
    id: &str,
    kind: &str,
) -> Result<Option<BlockTemplate>, ThemeError> {
    require_unfiltered(ctx)?;
    let Some((theme_name, slug)) = id.split_once("//") else {
        return Ok(None);
    };
    let (_, Some(theme)) = crate::bundled::current(ctx)? else {
        return Ok(None);
    };
    if theme.stylesheet == theme_name
        && let Some(entry) = template_file(theme, kind, slug)?
    {
        return from_file(theme, &entry, kind).map(Some);
    }
    Ok(None)
}

/// get_block_template( $id, $template_type ): stored posts of any editing
/// status (including trash) take precedence over the theme file.
pub fn get_block_template<C: crate::ThemeContext>(
    ctx: &mut C,
    id: &str,
    kind: &str,
) -> Result<Option<BlockTemplate>, ThemeError> {
    require_unfiltered(ctx)?;
    if !matches!(
        apply_filters(
            ctx,
            "pre_get_block_template",
            Value::Null,
            &[Value::String(id.into()), Value::String(kind.into())]
        ),
        Value::Null
    ) {
        return unsupported("pre_get_block_template object override");
    }
    let Some((theme_name, slug)) = id.split_once("//") else {
        return Ok(None);
    };
    let p = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT {POST_COLUMNS} FROM {p}posts WHERE 1=1 AND {} AND {p}posts.post_name IN ({}) AND {p}posts.post_type = {} AND {p}posts.post_status IN ('auto-draft','draft','publish','trash') ORDER BY {p}posts.post_date DESC LIMIT 0, 1",
        theme_term_clause(&p, "wp_theme", theme_name),
        literal(slug),
        literal(kind)
    ))?;
    if let Some(row) = rows.first()
        && let Some(template) = from_post(ctx, row)?
    {
        return Ok(Some(template));
    }
    get_block_file_template(ctx, id, kind)
}

/// blocks/template-part.php::build_template_part_block_variations(): the
/// area variations followed by one instance variation per template part
/// get_block_templates( array( 'post_type' => 'wp_template_part' ) ) lists.
pub fn build_template_part_block_variations<C: crate::ThemeContext>(
    ctx: &mut C,
) -> Result<serde_json::Value, ThemeError> {
    use serde_json::json;
    let parts = get_block_templates(
        ctx,
        &TemplateQuery {
            post_type: Some("wp_template_part".into()),
            ..TemplateQuery::default()
        },
        "wp_template_part",
    )?;
    let icon = |area: &Option<String>| {
        area.as_ref()
            .and_then(|area| TEMPLATE_PART_AREAS.iter().find(|(a, ..)| a == area))
            .map_or(serde_json::Value::Null, |(.., icon, _)| json!(icon))
    };
    let mut instances = Vec::new();
    for part in &parts {
        if !part
            .slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        {
            return unsupported("sanitize_title of template part slugs outside the plain subset");
        }
        let scope = if part.area.as_deref() == Some("navigation-overlay") {
            json!([])
        } else {
            json!(["inserter"])
        };
        let attributes = json!({"slug": part.slug, "theme": part.theme, "area": part.area});
        instances.push(json!({
            "name": format!("instance_{}", part.slug),
            "title": part.title,
            // `$template_part->description || '&nbsp;'` is always true.
            "description": true,
            "attributes": attributes,
            "scope": scope,
            "icon": icon(&part.area),
            "example": {"attributes": attributes},
        }));
    }
    let mut variations = Vec::new();
    for (area, label, description, icon, _) in TEMPLATE_PART_AREAS {
        if *area == "uncategorized" || *area == "navigation-overlay" {
            continue;
        }
        let has = instances.iter().any(|v| v["attributes"]["area"] == *area);
        variations.push(json!({
            "name": format!("area_{area}"),
            "title": label,
            "description": description,
            "attributes": {"area": area},
            "scope": if has { json!([]) } else { json!(["inserter"]) },
            "icon": icon,
        }));
    }
    variations.extend(instances);
    Ok(serde_json::Value::Array(variations))
}
