//! Anonymous single-site block template hierarchy and file/database resolution.
use crate::{ThemeError, files};
use serde::Serialize;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{
    QueryContext, Row,
    wp_query::{QueriedObject, WpQuery, post_field, post_id},
};

#[derive(Debug, Clone, Serialize)]
pub struct Template {
    pub id: String,
    pub theme: String,
    pub slug: String,
    pub r#type: String,
    pub source: String,
    pub content: String,
    pub has_theme_file: bool,
    /// The wp_template_part_area term name of a database template part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
}

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
fn text(value: &str) -> Value {
    Value::String(value.as_bytes().to_vec())
}
fn field(row: &Row, name: &str) -> String {
    String::from_utf8_lossy(post_field(row, name).unwrap_or_default()).into_owned()
}
fn var(query: &WpQuery, name: &str) -> String {
    match query.vars.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(Value::String(s)) => String::from_utf8_lossy(s).into_owned(),
        Some(Value::Int(n)) => n.to_string(),
        _ => String::new(),
    }
}
/// SQL binary string literals keep query values out of SQL syntax regardless of
/// connection sql_mode (including NO_BACKSLASH_ESCAPES).
fn literal(value: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("X'");
    for byte in value.bytes() {
        write!(out, "{byte:02x}").expect("String write");
    }
    out.push('\'');
    out
}
fn option<C: QueryContext>(ctx: &mut C, name: &str) -> Result<String, ThemeError> {
    match wprs_options::get(ctx, name, None)? {
        Value::String(s) => String::from_utf8(s)
            .map_err(|_| ThemeError::Unsupported("invalid UTF-8 theme setting".into())),
        Value::Bool(false) => Ok(String::new()),
        _ => unsupported(format!("non-string {name}")),
    }
}
fn active<C: QueryContext>(ctx: &mut C) -> Result<String, ThemeError> {
    let stylesheet = option(ctx, "stylesheet")?;
    if crate::themes::bundled(stylesheet.as_bytes()).is_none()
        || option(ctx, "template")? != stylesheet
    {
        return unsupported(format!("unbundled or child theme {stylesheet}"));
    }
    Ok(stylesheet)
}
fn make(theme: &str, slug: &str, kind: &str, content: String, source: &str) -> Template {
    Template {
        id: format!("{theme}//{slug}"),
        theme: theme.into(),
        slug: slug.into(),
        r#type: kind.into(),
        source: source.into(),
        content,
        has_theme_file: files::theme_file(theme, kind, slug).is_some(),
        area: None,
    }
}
fn file_content(content: &str, theme: &str) -> Result<String, ThemeError> {
    fn inject(blocks: &mut [wprs_blocks::Block], theme: &str) {
        for block in blocks {
            if block.name.as_deref() == Some(b"core/template-part")
                && let Value::Array(attrs) = &mut block.attrs
            {
                let key = Key::from_bytes(b"theme".to_vec());
                if attrs
                    .get(&key)
                    .is_none_or(|value| matches!(value, Value::Null))
                {
                    attrs.insert(key, text(theme));
                }
            }
            inject(&mut block.inner_blocks, theme);
        }
    }
    let mut blocks = wprs_blocks::Parser::new(content.as_bytes()).parse();
    inject(&mut blocks, theme);
    let content = wprs_blocks::serialize::blocks(&blocks)
        .map_err(|error| ThemeError::Unsupported(error.to_string()))?;
    String::from_utf8(content)
        .map_err(|_| ThemeError::Unsupported("invalid UTF-8 template file".into()))
}
fn ensure_kind(kind: &str) -> Result<(), ThemeError> {
    if !matches!(kind, "wp_template" | "wp_template_part") {
        return unsupported("template post type");
    }
    Ok(())
}
fn database<C: QueryContext>(
    ctx: &mut C,
    theme: &str,
    slug: &str,
    kind: &str,
    published: bool,
) -> Result<Option<Template>, ThemeError> {
    let p = ctx.table_prefix();
    let statuses = if published {
        "'publish'"
    } else {
        "'auto-draft','draft','publish','trash'"
    };
    let sql = format!(
        "SELECT p.* FROM {p}posts p WHERE p.post_type = {} AND p.post_name = {} AND p.post_status IN ({statuses}) AND p.ID IN (SELECT tr.object_id FROM {p}term_relationships tr INNER JOIN {p}term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN {p}terms t ON tt.term_id = t.term_id WHERE tt.taxonomy = 'wp_theme' AND t.name = {}) ORDER BY p.post_date DESC, p.ID DESC LIMIT 1",
        literal(kind),
        literal(slug),
        literal(theme)
    );
    let Some(post) = ctx.query_rows(&sql)?.into_iter().next() else {
        return Ok(None);
    };
    if kind != "wp_template_part" {
        return Ok(Some(make(
            theme,
            slug,
            kind,
            field(&post, "post_content"),
            "custom",
        )));
    }
    // _build_block_template_result_from_post: the area comes from the
    // wp_template_part_area term, and the content goes through
    // apply_block_hooks_to_content wrapped in a mock template-part block.
    // With no hooked blocks that injects the theme attribute into nested
    // template parts and re-serializes; the wrapper (and the
    // ignoredHookedBlocks metadata it carries) is removed again.
    if ctx.hooks().has("hooked_block_types", None, None).to_bool() {
        return unsupported("hooked block types in database template parts");
    }
    let id: i64 = field(&post, "ID")
        .parse()
        .map_err(|_| ThemeError::Unsupported("non-numeric template part ID".into()))?;
    let area = ctx.query_column(&format!(
        "SELECT t.name FROM {p}terms t INNER JOIN {p}term_taxonomy tt ON tt.term_id = t.term_id INNER JOIN {p}term_relationships tr ON tr.term_taxonomy_id = tt.term_taxonomy_id WHERE tt.taxonomy = 'wp_template_part_area' AND tr.object_id = {id} ORDER BY t.name ASC LIMIT 1"
    ))?;
    let area = area
        .first()
        .map(|name| String::from_utf8_lossy(name).into_owned());
    let content = file_content(&field(&post, "post_content"), theme)?;
    let mut template = make(theme, slug, kind, content, "custom");
    template.area = area;
    Ok(Some(template))
}
/// get_block_template: direct lookup also includes drafts/trash, like PHP.
/// File discovery is restricted to compiled assets, never a request-owned path.
pub fn get_block_template<C: QueryContext>(
    ctx: &mut C,
    id: &str,
    kind: &str,
) -> Result<Option<Template>, ThemeError> {
    ensure_kind(kind)?;
    if !matches!(
        apply_filters(
            ctx,
            "pre_get_block_template",
            Value::Null,
            &[text(id), text(kind)]
        ),
        Value::Null
    ) {
        return unsupported("pre_get_block_template object override");
    }
    let Some((theme, slug)) = id.split_once("//") else {
        return Ok(None);
    };
    if let Some(found) = database(ctx, theme, slug, kind, false)? {
        return Ok(Some(found));
    }
    let stylesheet = active(ctx)?;
    if theme != stylesheet {
        return Ok(None);
    }
    files::theme_file(theme, kind, slug)
        .map(|content| {
            Ok(make(
                theme,
                slug,
                kind,
                file_content(content, theme)?,
                "theme",
            ))
        })
        .transpose()
}

pub fn get_published_part<C: QueryContext>(
    ctx: &mut C,
    theme: &str,
    slug: &str,
) -> Result<Option<Template>, ThemeError> {
    if active(ctx)? != theme {
        return Ok(None);
    }
    if let Some(part) = database(ctx, theme, slug, "wp_template_part", true)? {
        return Ok(Some(part));
    }
    files::theme_file(theme, "wp_template_part", slug)
        .map(|content| {
            Ok(make(
                theme,
                slug,
                "wp_template_part",
                file_content(content, theme)?,
                "theme",
            ))
        })
        .transpose()
}
fn decode(slug: &str) -> String {
    let mut bytes = Vec::new();
    let input = slug.as_bytes();
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%'
            && i + 2 < input.len()
            && let Ok(s) = std::str::from_utf8(&input[i + 1..i + 3])
            && let Ok(byte) = u8::from_str_radix(s, 16)
        {
            bytes.push(byte);
            i += 3;
            continue;
        }
        bytes.push(if input[i] == b'+' { b' ' } else { input[i] });
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
fn slug_candidates(prefix: &str, slug: &str, candidates: &mut Vec<String>) {
    let decoded = decode(slug);
    if decoded != slug {
        candidates.push(format!("{prefix}{decoded}.php"));
    }
    candidates.push(format!("{prefix}{slug}.php"));
}
/// functions.php::validate_file( $file ) === 0 (no allowed-file list), on
/// the wp_normalize_path form of the name.
fn valid_file(name: &str) -> bool {
    if name.is_empty() {
        return true;
    }
    // wp_normalize_path: backslashes to slashes, then `|(?<=.)/+|` to '/'.
    let mut file = String::with_capacity(name.len());
    for (index, c) in name.replace('\\', "/").chars().enumerate() {
        if c == '/' && index > 0 && file.ends_with('/') && file.len() > 1 {
            continue;
        }
        file.push(c);
    }
    if file == "../" {
        return false;
    }
    if file.matches("../").count() > 1 {
        return false;
    }
    if file.contains("../") && !file.ends_with("../") {
        return false;
    }
    file.as_bytes().get(1) != Some(&b':')
}
fn custom_template<C: QueryContext>(ctx: &mut C, id: i64) -> Result<Option<String>, ThemeError> {
    let p = ctx.table_prefix();
    let rows = ctx.query_column(&format!("SELECT meta_value FROM {p}postmeta WHERE post_id = {id} AND meta_key = '_wp_page_template' ORDER BY meta_id ASC LIMIT 1"))?;
    let Some(value) = rows.first() else {
        return Ok(None);
    };
    let value = String::from_utf8(value.clone())
        .map_err(|_| ThemeError::Unsupported("invalid template meta UTF-8".into()))?;
    Ok((!value.is_empty() && value != "default" && valid_file(&value)).then_some(value))
}
fn filtered<C: QueryContext>(
    ctx: &mut C,
    kind: &str,
    candidates: Vec<String>,
) -> Result<Vec<String>, ThemeError> {
    let mut array = PhpArray::new();
    for (index, name) in candidates.iter().enumerate() {
        array.insert(Key::Int(index as i64), text(name));
    }
    let value = apply_filters(
        ctx,
        &format!("{kind}_template_hierarchy"),
        Value::Array(array),
        &[],
    );
    match value {
        Value::Array(array) => array
            .iter()
            .map(|(_, value)| match value {
                Value::String(s) => String::from_utf8(s.clone())
                    .map_err(|_| ThemeError::Unsupported("non UTF-8 template hierarchy".into())),
                _ => unsupported("non-string template hierarchy"),
            })
            .collect(),
        _ => unsupported("non-array template hierarchy"),
    }
}
/// resolve_block_template: hierarchy priority precedes source priority. A more
/// specific theme file beats a less specific user template.
fn resolve<C: QueryContext>(
    ctx: &mut C,
    theme: &str,
    kind: &str,
    candidates: Vec<String>,
) -> Result<Option<Template>, ThemeError> {
    for name in filtered(ctx, kind, candidates)? {
        let slug = name
            .strip_suffix(".php")
            .or_else(|| name.strip_suffix(".html"))
            .unwrap_or(&name);
        if let Some(mut template) = database(ctx, theme, slug, "wp_template", true)? {
            // locate_block_template's anonymous empty-custom-template fallback.
            if template.content.is_empty()
                && let Some(file) = files::theme_file(theme, "wp_template", slug)
            {
                template.content = file.into();
            }
            return Ok(Some(template));
        }
        if let Some(file) = files::theme_file(theme, "wp_template", slug) {
            return Ok(Some(make(
                theme,
                slug,
                "wp_template",
                file_content(file, theme)?,
                "theme",
            )));
        }
    }
    Ok(None)
}
/// WP_Query::is_front_page() on the main query.
pub(crate) fn is_front_page<C: QueryContext>(
    ctx: &mut C,
    query: &WpQuery,
) -> Result<bool, ThemeError> {
    let show = option(ctx, "show_on_front")?;
    if show == "posts" && query.flags.is_home {
        return Ok(true);
    }
    if show != "page" {
        return Ok(false);
    }
    // get_option( 'page_on_front' ) && is_page( get_option( 'page_on_front' ) ).
    is_page_option(ctx, query, "page_on_front")
}
/// WP_Query::is_privacy_policy(): get_option( 'wp_page_for_privacy_policy' )
/// && is_page( get_option( 'wp_page_for_privacy_policy' ) ). The template
/// loader calls this method, not the parse_query flag.
fn is_privacy_policy<C: QueryContext>(ctx: &mut C, query: &WpQuery) -> Result<bool, ThemeError> {
    is_page_option(ctx, query, "wp_page_for_privacy_policy")
}
/// `get_option( $name ) && $this->is_page( get_option( $name ) )`.
fn is_page_option<C: QueryContext>(
    ctx: &mut C,
    query: &WpQuery,
    name: &str,
) -> Result<bool, ThemeError> {
    let page = wprs_options::get(ctx, name, None)?;
    if !page.to_bool() || !query.flags.is_page {
        return Ok(false);
    }
    // WP_Query::is_page( $page ): array_map( 'strval', (array) $page ).
    let page = match page {
        Value::String(s) => String::from_utf8(s)
            .map_err(|_| ThemeError::Unsupported(format!("invalid UTF-8 {name}")))?,
        Value::Int(n) => n.to_string(),
        _ => return unsupported(format!("non-scalar {name}")),
    };
    let Some(QueriedObject::Post(object)) = wprs_query::wp_query::get_queried_object(ctx, query)?.0
    else {
        return Ok(false);
    };
    if field(&object, "ID") == page
        || field(&object, "post_title") == page
        || field(&object, "post_name") == page
    {
        return Ok(true);
    }
    if page.find('/').is_some_and(|at| at > 0) {
        return unsupported("is_page with a page path");
    }
    Ok(false)
}
/// template-loader.php condition order for supported anonymous query branches.
pub fn select<C: QueryContext>(ctx: &mut C, query: &WpQuery) -> Result<Template, ThemeError> {
    let theme = active(ctx)?;
    let f = &query.flags;
    if f.is_embed {
        return unsupported("embed template hierarchy");
    }
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    let one = |name: &str| vec![format!("{name}.php")];
    if f.is_404 {
        groups.push(("404", one("404")));
    }
    if f.is_search {
        groups.push(("search", one("search")));
    }
    if is_front_page(ctx, query)? {
        groups.push(("frontpage", one("front-page")));
    }
    if f.is_home {
        groups.push(("home", vec!["home.php".into(), "index.php".into()]));
    }
    if is_privacy_policy(ctx, query)? {
        // get_privacy_policy_template.
        groups.push(("privacypolicy", one("privacy-policy")));
    }
    if f.is_post_type_archive {
        // get_post_type_archive_template: an empty result when the first
        // queried post type has no archive; then get_archive_template.
        let post_types: Vec<Vec<u8>> = match query.vars.get(&Key::from_bytes(b"post_type".to_vec()))
        {
            Some(Value::Array(list)) => list
                .iter()
                .map(|(_, value)| match value {
                    Value::String(s) => Ok(s.clone()),
                    _ => unsupported("non-string post_type query variable"),
                })
                .collect::<Result<_, _>>()?,
            Some(Value::String(s)) => vec![s.clone()],
            None | Some(Value::Null) => Vec::new(),
            Some(_) => return unsupported("non-string post_type query variable"),
        };
        let first = post_types.first().cloned().unwrap_or_default();
        if wprs_model::registry::post_type(&first).is_some_and(|t| t.has_archive) {
            // array_filter( (array) get_query_var( 'post_type' ) ).
            let filtered: Vec<&Vec<u8>> = post_types
                .iter()
                .filter(|s| !s.is_empty() && s.as_slice() != b"0")
                .collect();
            let mut names = Vec::new();
            if let [post_type] = filtered.as_slice() {
                names.push(format!(
                    "archive-{}.php",
                    String::from_utf8_lossy(post_type)
                ));
            }
            names.push("archive.php".into());
            groups.push(("archive", names));
        }
    }
    if f.is_tax {
        // get_taxonomy_template.
        let mut names = Vec::new();
        if let Some(QueriedObject::Term(term)) =
            wprs_query::wp_query::get_queried_object(ctx, query)?.0
        {
            let slug = field(&term, "slug");
            if !slug.is_empty() && slug != "0" {
                let taxonomy = field(&term, "taxonomy");
                let prefix = format!("taxonomy-{taxonomy}-");
                slug_candidates(&prefix, &slug, &mut names);
                names.push(format!("{prefix}{}.php", field(&term, "term_id")));
                names.push(format!("taxonomy-{taxonomy}.php"));
            }
        }
        names.push("taxonomy.php".into());
        groups.push(("taxonomy", names));
    }
    let singular = f.is_attachment || f.is_single || f.is_page;
    let (object, object_id) = if singular {
        wprs_query::wp_query::get_queried_object(ctx, query)?
    } else {
        (None, 0)
    };
    let object = match object {
        Some(QueriedObject::Post(row)) => Some(row),
        None => None,
        Some(_) => return unsupported("non-post singular queried object"),
    };
    if f.is_attachment {
        // get_attachment_template.
        let mut names = Vec::new();
        if let Some(attachment) = &object {
            let mime = field(attachment, "post_mime_type");
            let (kind, subtype) = if mime.contains('/') {
                let mut parts = mime.split('/');
                (
                    parts.next().unwrap_or_default().to_string(),
                    parts.next().unwrap_or_default().to_string(),
                )
            } else {
                (mime.clone(), String::new())
            };
            if !subtype.is_empty() && subtype != "0" {
                names.push(format!("{kind}-{subtype}.php"));
                names.push(format!("{subtype}.php"));
            }
            names.push(format!("{kind}.php"));
        }
        names.push("attachment.php".into());
        groups.push(("attachment", names));
    }
    if f.is_single {
        // get_single_template.
        let mut names = Vec::new();
        if let Some(post) = &object
            && !field(post, "post_type").is_empty()
        {
            if let Some(custom) = custom_template(ctx, post_id(post))? {
                names.push(custom);
            }
            let kind = field(post, "post_type");
            slug_candidates(
                &format!("single-{kind}-"),
                &field(post, "post_name"),
                &mut names,
            );
            names.push(format!("single-{kind}.php"));
        }
        names.push("single.php".into());
        groups.push(("single", names));
    }
    if f.is_page {
        // get_page_template: get_page_template_slug() reads the global post.
        let template = match query.posts.first() {
            Some(post) => custom_template(ctx, post_id(post))?,
            None => None,
        };
        let mut pagename = var(query, "pagename");
        if pagename.is_empty()
            && object_id != 0
            && let Some(post) = &object
        {
            pagename = field(post, "post_name");
        }
        let mut names = Vec::new();
        if let Some(template) = template {
            names.push(template);
        }
        if !pagename.is_empty() && pagename != "0" {
            let decoded = decode(&pagename);
            if decoded != pagename && valid_file(&decoded) {
                names.push(format!("page-{decoded}.php"));
            }
            names.push(format!("page-{pagename}.php"));
        }
        if object_id != 0 {
            names.push(format!("page-{object_id}.php"));
        }
        names.push("page.php".into());
        groups.push(("page", names));
    }
    if f.is_singular {
        groups.push(("singular", one("singular")));
    }
    if f.is_category || f.is_tag {
        let (kind, taxonomy, slug_var, id_var) = if f.is_category {
            ("category", "category", "category_name", "cat")
        } else {
            ("tag", "post_tag", "tag", "tag_id")
        };
        let slug = var(query, slug_var);
        let id = var(query, id_var).parse::<i64>().unwrap_or(0).abs();
        let p = ctx.table_prefix();
        let predicate = if !slug.is_empty() {
            format!(
                "t.slug = {}",
                literal(slug.split('/').next_back().unwrap_or(&slug))
            )
        } else {
            format!("t.term_id = {id}")
        };
        let terms = ctx.query_rows(&format!("SELECT t.* FROM {p}terms t INNER JOIN {p}term_taxonomy tt ON t.term_id = tt.term_id WHERE tt.taxonomy = {} AND {predicate} LIMIT 1", literal(taxonomy)))?;
        let mut names = Vec::new();
        if let Some(term) = terms.first() {
            let slug = field(term, "slug");
            if !slug.is_empty() {
                slug_candidates(&format!("{kind}-"), &slug, &mut names);
                names.push(format!("{kind}-{}.php", field(term, "term_id")));
            }
        }
        names.push(format!("{kind}.php"));
        groups.push((kind, names));
    }
    if f.is_author {
        let p = ctx.table_prefix();
        let name = var(query, "author_name");
        let id = var(query, "author").parse::<i64>().unwrap_or(0).abs();
        let predicate = if name.is_empty() {
            format!("ID = {id}")
        } else {
            format!("user_nicename = {}", literal(&name))
        };
        let authors = ctx.query_rows(&format!(
            "SELECT ID, user_nicename FROM {p}users WHERE {predicate} LIMIT 1"
        ))?;
        let mut names = Vec::new();
        if let Some(author) = authors.first() {
            names.push(format!("author-{}.php", field(author, "user_nicename")));
            names.push(format!("author-{}.php", field(author, "ID")));
        }
        names.push("author.php".into());
        groups.push(("author", names));
    }
    if f.is_date {
        groups.push(("date", one("date")));
    }
    if f.is_archive {
        groups.push(("archive", one("archive")));
    }
    groups.push(("index", one("index")));
    for (kind, candidates) in groups {
        if let Some(found) = resolve(ctx, &theme, kind, candidates)? {
            if kind == "attachment" {
                ctx.hooks().remove("the_content", "prepend_attachment", 10);
            }
            return Ok(found);
        }
    }
    unsupported("no matching block template")
}
