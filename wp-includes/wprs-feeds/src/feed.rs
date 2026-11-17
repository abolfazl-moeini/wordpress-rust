//! Shared feed plumbing: functions.php::do_feed's template choice and
//! get_default_feed, WP::send_headers' feed branch, and the feed.php helpers
//! every feed template uses (feed_content_type, get_feed_build_date,
//! get_the_category_rss, html_type_rss, rss_enclosure, atom_enclosure,
//! get_bloginfo for the feed fields, the_generator and the_guid).
//!
//! WP::send_headers' conditional-GET branch (If-None-Match/If-Modified-Since
//! answering 304) is not reached: the request context does not expose those
//! request headers.
use crate::content::{esc_attr, esc_url, field, post_password_required};
use crate::{FeedContext, FeedError, unsupported};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{Key, PhpArray, Value, date};
use wprs_query::Row;
use wprs_query::wp::Wp;
use wprs_query::wp_query::{WpQuery, post_id};

pub type Headers = Vec<(String, String)>;

fn text(v: &[u8]) -> Value {
    Value::String(v.to_vec())
}
fn bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::String(s) => s.clone(),
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    }
}
/// PHP empty() for a scalar value.
fn php_empty(v: Option<&Value>) -> bool {
    v.is_none_or(|v| !v.to_bool())
}
fn option<C: FeedContext>(ctx: &mut C, name: &str) -> Result<Vec<u8>, FeedError> {
    Ok(bytes(&wprs_options::get(ctx, name, None)?))
}
fn take_error<C: FeedContext>(ctx: &mut C) -> Result<(), FeedError> {
    if let Some(error) = ctx.feed_state().error.take() {
        return Err(error);
    }
    Ok(())
}
fn hooked<C: FeedContext>(ctx: &mut C, hook: &str) -> bool {
    ctx.hooks().has(hook, None, None).to_bool()
}
/// Refuses when an extension callback is attached to a template action whose
/// core callbacks are written inline.
pub fn require_unhooked<C: FeedContext>(ctx: &mut C, hooks: &[&str]) -> Result<(), FeedError> {
    for hook in hooks {
        if hooked(ctx, hook) {
            return unsupported(format!("{hook} feed callbacks"));
        }
    }
    Ok(())
}
fn query_var<'a>(vars: &'a PhpArray, name: &str) -> Option<&'a Value> {
    vars.get(&Key::from_bytes(name.as_bytes().to_vec()))
}
/// PHP trim() with its default character list.
fn trim(v: &[u8]) -> &[u8] {
    let ws = |b: &u8| b" \t\n\r\0\x0b".contains(b);
    let start = v.iter().position(|b| !ws(b)).unwrap_or(v.len());
    let end = v.iter().rposition(|b| !ws(b)).map_or(start, |e| e + 1);
    &v[start..end]
}

/// functions.php::get_default_feed.
pub fn get_default_feed<C: FeedContext>(ctx: &mut C) -> Result<&'static str, FeedError> {
    if hooked(ctx, "default_feed") {
        return unsupported("default_feed filter callbacks");
    }
    Ok("rss2")
}

/// functions.php::do_feed: the `do_feed_{$feed}` action the main query's
/// `feed` variable selects. Only the core template actions are ported.
pub fn do_feed_template<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
) -> Result<&'static str, FeedError> {
    let feed = query_var(&query.vars, "feed")
        .map(bytes)
        .unwrap_or_default();
    let start = feed.iter().position(|b| *b != b'_').unwrap_or(feed.len());
    let feed = &feed[start..];
    let feed: &[u8] = if feed.is_empty() || feed == b"feed" {
        get_default_feed(ctx)?.as_bytes()
    } else {
        feed
    };
    let name = match feed {
        b"rss2" => "rss2",
        b"atom" => "atom",
        b"rss" => "rss",
        b"rdf" => "rdf",
        _ => return unsupported("feeds without a do_feed action (wp_die 404)"),
    };
    let hook = format!("do_feed_{name}");
    require_unhooked(ctx, &[hook.as_str()])?;
    Ok(name)
}

/// feed.php::feed_content_type.
pub fn feed_content_type<C: FeedContext>(ctx: &mut C, kind: &[u8]) -> Result<Vec<u8>, FeedError> {
    let kind: Vec<u8> = if kind.is_empty() || kind == b"0" {
        get_default_feed(ctx)?.as_bytes().to_vec()
    } else {
        kind.to_vec()
    };
    let content_type: &[u8] = match kind.as_slice() {
        b"rss" | b"rss2" => b"application/rss+xml",
        b"rss-http" => b"text/xml",
        b"atom" => b"application/atom+xml",
        b"rdf" => b"application/rdf+xml",
        _ => b"application/octet-stream",
    };
    let out = apply_filters(ctx, "feed_content_type", text(content_type), &[text(&kind)]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// The `Content-Type` header a feed template sends with
/// `header( ..., true )`: it replaces the one WP::send_headers sent and is
/// emitted last.
pub fn replace_content_type<C: FeedContext>(
    ctx: &mut C,
    headers: &mut Headers,
    kind: &[u8],
) -> Result<(), FeedError> {
    let content_type = feed_content_type(ctx, kind)?;
    let charset = option(ctx, "blog_charset")?;
    headers.retain(|(name, _)| name != "Content-Type");
    headers.push((
        "Content-Type".into(),
        format!(
            "{}; charset={}",
            String::from_utf8_lossy(&content_type),
            String::from_utf8_lossy(&charset)
        ),
    ));
    Ok(())
}

/// functions.php::wp_get_nocache_headers merged into `headers` with
/// array_merge semantics (string keys keep their first position).
fn merge_nocache<C: FeedContext>(
    ctx: &mut C,
    headers: &mut Vec<(String, Option<String>)>,
) -> Result<(), FeedError> {
    require_unhooked(ctx, &["nocache_headers"])?;
    put(
        headers,
        "Expires",
        Some("Wed, 11 Jan 1984 05:00:00 GMT".into()),
    );
    put(
        headers,
        "Cache-Control",
        Some("no-cache, must-revalidate, max-age=0, no-store, private".into()),
    );
    put(headers, "Last-Modified", None);
    Ok(())
}
fn put(headers: &mut Vec<(String, Option<String>)>, name: &str, value: Option<String>) {
    match headers.iter_mut().find(|(n, _)| n == name) {
        Some(slot) => slot.1 = value,
        None => headers.push((name.into(), value)),
    }
}

/// comment.php::get_lastcommentmodified('GMT').
fn last_comment_modified<C: FeedContext>(ctx: &mut C) -> Result<Vec<u8>, FeedError> {
    let prefix = ctx.table_prefix();
    Ok(ctx
        .query_column(&format!(
            "SELECT comment_date_gmt FROM {prefix}comments WHERE comment_approved = '1' ORDER BY comment_date_gmt DESC LIMIT 1"
        ))?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// comment.php::pings_open.
fn pings_open<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<bool, FeedError> {
    let open = field(post, "ping_status") == b"open";
    let out = apply_filters(
        ctx,
        "pings_open",
        Value::Bool(open),
        &[Value::Int(post_id(post))],
    )
    .to_bool();
    take_error(ctx)?;
    Ok(out)
}

/// get_bloginfo( 'pingback_url', 'display' ) on an HTTP siteurl.
fn pingback_url<C: FeedContext>(ctx: &mut C) -> Result<Vec<u8>, FeedError> {
    let site = option(ctx, "siteurl")?;
    if !site.starts_with(b"http://") {
        return unsupported("non-HTTP siteurl for pingback URLs");
    }
    let url = [site.as_slice(), b"/xmlrpc.php"].concat();
    let url = apply_filters(
        ctx,
        "site_url",
        text(&url),
        &[text(b"xmlrpc.php"), Value::Null, Value::Null],
    );
    let url = apply_filters(ctx, "bloginfo_url", url, &[text(b"pingback_url")]);
    take_error(ctx)?;
    Ok(bytes(&url))
}

/// WP::send_headers for a feed request, followed by the `send_headers` and
/// `wp` actions. Returns the headers in the order PHP emits them.
pub fn send_headers<C: FeedContext>(
    ctx: &mut C,
    wp: &Wp,
    query: &WpQuery,
) -> Result<Headers, FeedError> {
    let mut headers: Vec<(String, Option<String>)> = Vec::new();
    let format = "D, d M Y H:i:s";
    if ctx.current_user_id() != 0 {
        merge_nocache(ctx, &mut headers)?;
    } else {
        let uri = ctx.request_uri();
        let get = match uri.iter().position(|b| *b == b'?') {
            Some(at) => {
                let q = &uri[at + 1..];
                let q = q.iter().position(|b| *b == b'#').map_or(q, |end| &q[..end]);
                wprs_php::functions::parse_str(q).unwrap_or_default()
            }
            None => PhpArray::new(),
        };
        if !php_empty(query_var(&get, "unapproved"))
            && !php_empty(query_var(&get, "moderation-hash"))
        {
            return unsupported("unapproved comment preview headers");
        }
    }
    let qv = |name: &str| query_var(&wp.query_vars, name);
    if !php_empty(qv("error")) {
        return unsupported("error query variable headers");
    }
    let feed = qv("feed").map(bytes).unwrap_or_default();
    if feed.is_empty() || feed == b"0" {
        return unsupported("feed responses without a feed query variable");
    }
    let kind: Vec<u8> = if feed == b"feed" {
        get_default_feed(ctx)?.as_bytes().to_vec()
    } else {
        feed.clone()
    };
    let content_type = feed_content_type(ctx, &kind)?;
    let charset = option(ctx, "blog_charset")?;
    put(
        &mut headers,
        "Content-Type",
        Some(format!(
            "{}; charset={}",
            String::from_utf8_lossy(&content_type),
            String::from_utf8_lossy(&charset)
        )),
    );
    let with_comments = !php_empty(qv("withcomments"))
        || feed.windows(9).any(|w| w == b"comments-")
        || php_empty(qv("withoutcomments"))
            && [
                "p",
                "name",
                "page_id",
                "pagename",
                "attachment",
                "attachment_id",
            ]
            .iter()
            .any(|n| !php_empty(qv(n)));
    let post_ts = date::parse_mysql_gmt(&crate::rss2::last_post_modified(ctx)?);
    let latest = if with_comments {
        let comment_ts = date::parse_mysql_gmt(&last_comment_modified(ctx)?);
        match (post_ts, comment_ts) {
            (Some(p), Some(c)) => Some(if p > c { p } else { c }),
            (p, c) => p.or(c),
        }
    } else {
        post_ts
    };
    let Some(latest) = latest else {
        return unsupported("feeds without a last-modified date");
    };
    let Some(last_modified) = date::gmdate(format, latest) else {
        return unsupported("last-modified formatting");
    };
    let last_modified = format!("{last_modified} GMT");
    let etag = format!(
        "\"{}\"",
        wprs_php::functions::md5_hex(last_modified.as_bytes())
    );
    put(&mut headers, "Last-Modified", Some(last_modified));
    put(&mut headers, "ETag", Some(etag));
    if query.flags.is_singular
        && let Some(post) = query.posts.first()
    {
        if pings_open(ctx, post)? {
            let url = pingback_url(ctx)?;
            put(
                &mut headers,
                "X-Pingback",
                Some(String::from_utf8_lossy(&url).into_owned()),
            );
        }
        if !field(post, "post_password").is_empty() {
            merge_nocache(ctx, &mut headers)?;
        }
    }
    require_unhooked(ctx, &["wp_headers"])?;
    let headers = headers
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
    do_action(ctx, "send_headers", &[]);
    do_action(ctx, "wp", &[]);
    take_error(ctx)?;
    Ok(headers)
}

/// feed.php::get_feed_build_date. `comment_dates` are the comment feed's
/// `comment_date_gmt` values (`$wp_query->comments`).
pub fn get_feed_build_date<C: FeedContext>(
    ctx: &mut C,
    query: &WpQuery,
    comment_dates: &[Vec<u8>],
    format: &str,
) -> Result<Vec<u8>, FeedError> {
    let mut source = None;
    if !query.posts.is_empty() {
        let mut times: Vec<Vec<u8>> = query
            .posts
            .iter()
            .map(|p| field(p, "post_modified_gmt"))
            .collect();
        if query.flags.is_comment_feed {
            times.extend(comment_dates.iter().cloned());
        }
        source = times.into_iter().max().filter(|m| !m.is_empty());
    }
    let source = match source {
        Some(m) => m,
        None => crate::rss2::last_post_modified(ctx)?,
    };
    let value = if source.is_empty() {
        Value::Bool(false)
    } else {
        let Some(ts) = date::parse_mysql_gmt(&source) else {
            return unsupported("unparseable feed build dates");
        };
        match date::gmdate(format, ts) {
            Some(s) => Value::String(s.into_bytes()),
            None => return unsupported("feed build date formats"),
        }
    };
    let out = apply_filters(
        ctx,
        "get_feed_build_date",
        value,
        &[text(format.as_bytes())],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// formatting.php::mysql2date( $format, $date, false ) for a GMT value.
pub fn mysql2date(format: &str, value: &[u8]) -> Result<Vec<u8>, FeedError> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    match date::parse_mysql_gmt(value).and_then(|ts| date::gmdate(format, ts)) {
        Some(s) => Ok(s.into_bytes()),
        None => unsupported("unparseable feed dates"),
    }
}

/// general-template.php::get_post_time / get_post_modified_time( $format,
/// true ) for the given field ('date' or 'modified').
pub fn get_post_time<C: FeedContext>(
    ctx: &mut C,
    post: &Row,
    which: &str,
    format: &str,
) -> Result<Vec<u8>, FeedError> {
    let (column, hook) = if which == "modified" {
        ("post_modified_gmt", "get_post_modified_time")
    } else {
        ("post_date_gmt", "get_post_time")
    };
    let raw = field(post, column);
    let value = if raw.is_empty() || raw == b"0000-00-00 00:00:00" {
        Value::Bool(false)
    } else {
        match date::parse_mysql_gmt(&raw).and_then(|ts| date::gmdate(format, ts)) {
            Some(s) => Value::String(s.into_bytes()),
            None => return unsupported("unparseable post dates"),
        }
    };
    let out = apply_filters(
        ctx,
        hook,
        value,
        &[text(format.as_bytes()), Value::Bool(true)],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// general-template.php::get_bloginfo( $show ) with the 'raw' filter, for
/// the fields the feed templates read.
pub fn bloginfo_raw<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    Ok(match show {
        "url" => crate::content::home_url(ctx, b"")?,
        "name" => option(ctx, "blogname")?,
        "description" => option(ctx, "blogdescription")?,
        "version" => ctx.version().as_bytes().to_vec(),
        // __( 'html_lang_attribute' ) needs the locale's translations, which
        // are not loaded yet; only the untranslated en_US value is exact.
        "language" => match wprs_options::get(ctx, "WPLANG", None)? {
            Value::Bool(false) => b"en-US".to_vec(),
            Value::String(locale) if locale.is_empty() || locale == b"en_US" => b"en-US".to_vec(),
            _ => return unsupported("localized get_bloginfo('language')".to_string()),
        },
        "html_type" => option(ctx, "html_type")?,
        "atom_url" => crate::permalinks::get_feed_link(ctx, "atom")?,
        "comments_atom_url" => crate::permalinks::get_feed_link(ctx, "comments_atom")?,
        _ => return unsupported(format!("get_bloginfo('{show}')")),
    })
}
/// general-template.php::bloginfo( $show ): get_bloginfo( $show, 'display' ).
pub fn bloginfo<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    let info = bloginfo_raw(ctx, show)?;
    let hook = if show.contains("url") || show.contains("directory") || show.contains("home") {
        "bloginfo_url"
    } else {
        "bloginfo"
    };
    let out = apply_filters(ctx, hook, text(&info), &[text(show.as_bytes())]);
    take_error(ctx)?;
    Ok(bytes(&out))
}
/// feed.php::get_bloginfo_rss.
pub fn get_bloginfo_rss<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    let info = bloginfo_raw(ctx, show)?;
    let stripped = wprs_php::tags::strip_tags(&info);
    let info = wprs_formatting::chars::convert_chars(&stripped)?;
    let out = apply_filters(
        ctx,
        "get_bloginfo_rss",
        text(&info),
        &[text(show.as_bytes())],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}
/// feed.php::bloginfo_rss output.
pub fn bloginfo_rss<C: FeedContext>(ctx: &mut C, show: &str) -> Result<Vec<u8>, FeedError> {
    let info = get_bloginfo_rss(ctx, show)?;
    let out = apply_filters(ctx, "bloginfo_rss", text(&info), &[text(show.as_bytes())]);
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// feed.php::html_type_rss output (get_bloginfo( 'html_type' ), 'raw').
pub fn html_type_rss<C: FeedContext>(ctx: &mut C) -> Result<&'static [u8], FeedError> {
    let raw = option(ctx, "html_type")?;
    Ok(if raw.windows(5).any(|w| w == b"xhtml") {
        b"xhtml"
    } else {
        b"html"
    })
}

fn sanitize_url<C: FeedContext>(ctx: &mut C, url: Vec<u8>) -> Result<Vec<u8>, FeedError> {
    match wprs_formatting::url::sanitize_url(ctx, text(&url), Value::Null) {
        Ok(v) => Ok(bytes(&v)),
        Err(e) => unsupported(e.to_string()),
    }
}

/// general-template.php::the_generator( $type ) output, with its newline.
/// `kind` is the type get_the_generator derives from the current action.
pub fn the_generator<C: FeedContext>(ctx: &mut C, kind: &str) -> Result<Vec<u8>, FeedError> {
    let generator = match kind {
        "rss2" => {
            let version = get_bloginfo_rss(ctx, "version")?;
            let url = sanitize_url(
                ctx,
                [b"https://wordpress.org/?v=".as_slice(), &version].concat(),
            )?;
            [b"<generator>".as_slice(), &url, b"</generator>"].concat()
        }
        "rdf" => {
            let version = get_bloginfo_rss(ctx, "version")?;
            let url = sanitize_url(
                ctx,
                [b"https://wordpress.org/?v=".as_slice(), &version].concat(),
            )?;
            [
                b"<admin:generatorAgent rdf:resource=\"".as_slice(),
                &url,
                b"\" />",
            ]
            .concat()
        }
        "atom" => {
            let version = get_bloginfo_rss(ctx, "version")?;
            let version = esc_attr(ctx, &version)?;
            [
                b"<generator uri=\"https://wordpress.org/\" version=\"".as_slice(),
                &version,
                b"\">WordPress</generator>",
            ]
            .concat()
        }
        "comment" => {
            let version: &'static str = ctx.version();
            let version = esc_attr(ctx, version.as_bytes())?;
            [
                b"<!-- generator=\"WordPress/".as_slice(),
                &version,
                b"\" -->",
            ]
            .concat()
        }
        _ => return unsupported(format!("{kind} generators")),
    };
    let generator = apply_filters(
        ctx,
        &format!("get_the_generator_{kind}"),
        text(&generator),
        &[text(kind.as_bytes())],
    );
    let mut out = bytes(&apply_filters(
        ctx,
        "the_generator",
        generator,
        &[text(kind.as_bytes())],
    ));
    take_error(ctx)?;
    out.push(b'\n');
    Ok(out)
}

/// The site-icon callbacks on the feed head actions (rss2_site_icon,
/// atom_site_icon): they print nothing without a site icon.
pub fn require_no_site_icon<C: FeedContext>(ctx: &mut C) -> Result<(), FeedError> {
    if wprs_options::get(ctx, "site_icon", None)?.to_int() != 0 {
        return unsupported("feed site icons");
    }
    Ok(())
}

/// post-template.php::the_guid output for `post`.
pub fn the_guid<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let guid = apply_filters(
        ctx,
        "get_the_guid",
        text(&field(post, "guid")),
        &[Value::Int(post_id(post))],
    );
    let guid = bytes(&apply_filters(
        ctx,
        "the_guid",
        guid,
        &[Value::Int(post_id(post))],
    ));
    take_error(ctx)?;
    esc_url(ctx, &guid)
}

/// feed.php::the_permalink_rss output for `post`.
pub fn the_permalink_rss<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let permalink = crate::content::get_permalink(ctx, post)?;
    let permalink = bytes(&apply_filters(
        ctx,
        "the_permalink_rss",
        text(&permalink),
        &[],
    ));
    take_error(ctx)?;
    esc_url(ctx, &permalink)
}

/// comment-template.php::get_comments_number for `post`.
pub fn get_comments_number<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<i64, FeedError> {
    let count = Value::String(field(post, "comment_count")).to_int();
    let out = apply_filters(
        ctx,
        "get_comments_number",
        Value::Int(count),
        &[Value::Int(post_id(post))],
    )
    .to_int();
    take_error(ctx)?;
    Ok(out)
}
/// comment-template.php::comments_open for `post`.
pub fn comments_open<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<bool, FeedError> {
    let open = field(post, "comment_status") == b"open";
    let out = apply_filters(
        ctx,
        "comments_open",
        Value::Bool(open),
        &[Value::Int(post_id(post))],
    )
    .to_bool();
    take_error(ctx)?;
    Ok(out)
}

/// `$authordata` fields: (display_name, user_ID, user_url).
type AuthorData = (Vec<u8>, i64, Vec<u8>);

/// get_the_author() / get_the_author_meta( 'url' ) source: `$authordata`
/// for `post` (display_name, user_ID, user_url), or None without a user.
fn authordata<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Option<AuthorData>, FeedError> {
    let prefix = ctx.table_prefix();
    let author = Value::String(field(post, "post_author")).to_int();
    let rows = ctx.query_rows(&format!(
        "SELECT ID, display_name, user_url FROM {prefix}users WHERE ID = {author} LIMIT 1"
    ))?;
    Ok(rows.into_iter().next().map(|row| {
        (
            field(&row, "display_name"),
            Value::String(field(&row, "ID")).to_int(),
            field(&row, "user_url"),
        )
    }))
}
/// author-template.php::the_author output.
pub fn the_author<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let name = authordata(ctx, post)?.map(|a| a.0).unwrap_or_default();
    let out = bytes(&apply_filters(ctx, "the_author", text(&name), &[]));
    take_error(ctx)?;
    Ok(out)
}
/// author-template.php::get_the_author_meta( 'url' ).
pub fn get_the_author_url<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let (id, url) = authordata(ctx, post)?.map_or((0, Vec::new()), |a| (a.1, a.2));
    let out = bytes(&apply_filters(
        ctx,
        "get_the_author_user_url",
        text(&url),
        &[Value::Int(id), Value::Bool(false)],
    ));
    take_error(ctx)?;
    Ok(out)
}
/// author-template.php::the_author_meta( 'url' ) output.
pub fn the_author_url<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    let url = get_the_author_url(ctx, post)?;
    let out = bytes(&apply_filters(
        ctx,
        "the_author_user_url",
        text(&url),
        &[Value::Bool(false)],
    ));
    take_error(ctx)?;
    Ok(out)
}

/// feed.php::get_the_category_rss( $type ).
pub fn get_the_category_rss<C: FeedContext>(
    ctx: &mut C,
    post: &Row,
    kind: &str,
) -> Result<Vec<u8>, FeedError> {
    let id = post_id(post);
    let mut names: Vec<Vec<u8>> = Vec::new();
    for taxonomy in ["category", "post_tag"] {
        // get_the_category() / get_the_tags(): get_the_terms from the cache.
        let rows = crate::terms::get_the_terms(ctx, id, taxonomy)?;
        for row in rows {
            let name = row
                .iter()
                .find(|(n, _)| n == "name")
                .and_then(|(_, v)| v.clone())
                .unwrap_or_default();
            // sanitize_term_field( 'name', ..., $filter ): 'raw' for Atom.
            let name = if kind == "atom" {
                name
            } else {
                let name = apply_filters(
                    ctx,
                    "term_name_rss",
                    text(&name),
                    &[text(taxonomy.as_bytes())],
                );
                bytes(&apply_filters(
                    ctx,
                    &format!("{taxonomy}_name_rss"),
                    name,
                    &[],
                ))
            };
            take_error(ctx)?;
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let mut list = Vec::new();
    for name in names {
        match kind {
            "rdf" => {
                list.extend_from_slice(b"\t\t<dc:subject><![CDATA[");
                list.extend_from_slice(&name);
                list.extend_from_slice(b"]]></dc:subject>\n");
            }
            "atom" => {
                let url = get_bloginfo_rss(ctx, "url")?;
                let url = esc_attr(ctx, &url)?;
                let name = esc_attr(ctx, &name)?;
                list.extend_from_slice(b"<category scheme=\"");
                list.extend_from_slice(&url);
                list.extend_from_slice(b"\" term=\"");
                list.extend_from_slice(&name);
                list.extend_from_slice(b"\" />");
            }
            _ => {
                if name.contains(&b'&') {
                    return unsupported("html_entity_decode of term names with entities");
                }
                list.extend_from_slice(b"\t\t<category><![CDATA[");
                list.extend_from_slice(&name);
                list.extend_from_slice(b"]]></category>\n");
            }
        }
    }
    let out = apply_filters(
        ctx,
        "the_category_rss",
        text(&list),
        &[text(kind.as_bytes())],
    );
    take_error(ctx)?;
    Ok(bytes(&out))
}

/// get_post_custom( $post )['enclosure']: the raw meta values in meta_id
/// order.
fn enclosures<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<Vec<u8>>, FeedError> {
    require_unhooked(ctx, &["get_post_metadata"])?;
    let prefix = ctx.table_prefix();
    let id = post_id(post);
    Ok(ctx.query_column(&format!(
        "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {id} AND meta_key = 'enclosure' ORDER BY meta_id ASC"
    ))?)
}

/// feed.php::rss_enclosure output.
pub fn rss_enclosure<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    if post_password_required(ctx, post) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for enc in enclosures(ctx, post)? {
        let parts: Vec<&[u8]> = enc.split(|b| *b == b'\n').collect();
        if parts.len() < 3 {
            continue;
        }
        // preg_split( '/[ \t]/', trim( $enclosure[2] ) )[0].
        let kind = trim(parts[2]);
        let kind = kind
            .split(|b| *b == b' ' || *b == b'\t')
            .next()
            .unwrap_or_default();
        let url = esc_url(ctx, trim(parts[0]))?;
        let length = Value::String(trim(parts[1]).to_vec())
            .to_int()
            .unsigned_abs();
        let kind = esc_attr(ctx, kind)?;
        let tag = [
            b"<enclosure url=\"".as_slice(),
            &url,
            b"\" length=\"",
            length.to_string().as_bytes(),
            b"\" type=\"",
            &kind,
            b"\" />\n",
        ]
        .concat();
        out.extend(bytes(&apply_filters(ctx, "rss_enclosure", text(&tag), &[])));
        take_error(ctx)?;
    }
    Ok(out)
}

/// functions.php::wp_get_mime_types (pinned list, before the
/// `mime_types` filter).
const MIME_TYPES: &[(&str, &str)] = &[
    ("jpg|jpeg|jpe", "image/jpeg"),
    ("gif", "image/gif"),
    ("png", "image/png"),
    ("bmp", "image/bmp"),
    ("tiff|tif", "image/tiff"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("ico", "image/x-icon"),
    ("heic", "image/heic"),
    ("heif", "image/heif"),
    ("heics", "image/heic-sequence"),
    ("heifs", "image/heif-sequence"),
    ("asf|asx", "video/x-ms-asf"),
    ("wmv", "video/x-ms-wmv"),
    ("wmx", "video/x-ms-wmx"),
    ("wm", "video/x-ms-wm"),
    ("avi", "video/avi"),
    ("divx", "video/divx"),
    ("flv", "video/x-flv"),
    ("mov|qt", "video/quicktime"),
    ("mpeg|mpg|mpe", "video/mpeg"),
    ("mp4|m4v", "video/mp4"),
    ("ogv", "video/ogg"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("3gp|3gpp", "video/3gpp"),
    ("3g2|3gp2", "video/3gpp2"),
    ("txt|asc|c|cc|h|srt", "text/plain"),
    ("csv", "text/csv"),
    ("tsv", "text/tab-separated-values"),
    ("ics", "text/calendar"),
    ("rtx", "text/richtext"),
    ("css", "text/css"),
    ("htm|html", "text/html"),
    ("vtt", "text/vtt"),
    ("dfxp", "application/ttaf+xml"),
    ("mp3|m4a|m4b", "audio/mpeg"),
    ("aac", "audio/aac"),
    ("ra|ram", "audio/x-realaudio"),
    ("wav|x-wav", "audio/wav"),
    ("ogg|oga", "audio/ogg"),
    ("flac", "audio/flac"),
    ("mid|midi", "audio/midi"),
    ("wma", "audio/x-ms-wma"),
    ("wax", "audio/x-ms-wax"),
    ("mka", "audio/x-matroska"),
    ("rtf", "application/rtf"),
    ("js", "application/javascript"),
    ("pdf", "application/pdf"),
    ("swf", "application/x-shockwave-flash"),
    ("class", "application/java"),
    ("tar", "application/x-tar"),
    ("zip", "application/zip"),
    ("gz|gzip", "application/x-gzip"),
    ("rar", "application/rar"),
    ("7z", "application/x-7z-compressed"),
    ("exe", "application/x-msdownload"),
    ("psd", "application/octet-stream"),
    ("xcf", "application/octet-stream"),
    ("doc", "application/msword"),
    ("pot|pps|ppt", "application/vnd.ms-powerpoint"),
    ("wri", "application/vnd.ms-write"),
    ("xla|xls|xlt|xlw", "application/vnd.ms-excel"),
    ("mdb", "application/vnd.ms-access"),
    ("mpp", "application/vnd.ms-project"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("docm", "application/vnd.ms-word.document.macroEnabled.12"),
    (
        "dotx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
    ),
    ("dotm", "application/vnd.ms-word.template.macroEnabled.12"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("xlsm", "application/vnd.ms-excel.sheet.macroEnabled.12"),
    (
        "xlsb",
        "application/vnd.ms-excel.sheet.binary.macroEnabled.12",
    ),
    (
        "xltx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.template",
    ),
    ("xltm", "application/vnd.ms-excel.template.macroEnabled.12"),
    ("xlam", "application/vnd.ms-excel.addin.macroEnabled.12"),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    (
        "pptm",
        "application/vnd.ms-powerpoint.presentation.macroEnabled.12",
    ),
    (
        "ppsx",
        "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
    ),
    (
        "ppsm",
        "application/vnd.ms-powerpoint.slideshow.macroEnabled.12",
    ),
    (
        "potx",
        "application/vnd.openxmlformats-officedocument.presentationml.template",
    ),
    (
        "potm",
        "application/vnd.ms-powerpoint.template.macroEnabled.12",
    ),
    (
        "ppam",
        "application/vnd.ms-powerpoint.addin.macroEnabled.12",
    ),
    (
        "sldx",
        "application/vnd.openxmlformats-officedocument.presentationml.slide",
    ),
    (
        "sldm",
        "application/vnd.ms-powerpoint.slide.macroEnabled.12",
    ),
    ("onetoc|onetoc2|onetmp|onepkg", "application/onenote"),
    ("oxps", "application/oxps"),
    ("xps", "application/vnd.ms-xpsdocument"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odg", "application/vnd.oasis.opendocument.graphics"),
    ("odc", "application/vnd.oasis.opendocument.chart"),
    ("odb", "application/vnd.oasis.opendocument.database"),
    ("odf", "application/vnd.oasis.opendocument.formula"),
    ("wp|wpd", "application/wordperfect"),
    ("key", "application/vnd.apple.keynote"),
    ("numbers", "application/vnd.apple.numbers"),
    ("pages", "application/vnd.apple.pages"),
];

/// functions.php::get_allowed_mime_types() values for an anonymous visitor
/// (no unfiltered_html capability).
fn allowed_mime_values<C: FeedContext>(ctx: &mut C) -> Result<Vec<&'static str>, FeedError> {
    require_unhooked(ctx, &["mime_types", "upload_mimes"])?;
    if ctx.current_user_id() != 0 {
        return unsupported("allowed MIME types for logged-in users");
    }
    Ok(MIME_TYPES
        .iter()
        .filter(|(ext, _)| !matches!(*ext, "swf" | "exe" | "htm|html" | "js"))
        .map(|(_, mime)| *mime)
        .collect())
}

/// feed.php::atom_enclosure output.
pub fn atom_enclosure<C: FeedContext>(ctx: &mut C, post: &Row) -> Result<Vec<u8>, FeedError> {
    if post_password_required(ctx, post) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for enc in enclosures(ctx, post)? {
        let parts: Vec<&[u8]> = enc.split(|b| *b == b'\n').collect();
        let mimes = allowed_mime_values(ctx)?;
        let url = trim(parts[0]).to_vec();
        let mut kind: Vec<u8> = Vec::new();
        let mut length: Value = Value::Int(0);
        for part in parts.iter().skip(1).take(2) {
            if Value::String(part.to_vec()).numeric_value().is_some() {
                length = Value::String(trim(part).to_vec());
            } else if mimes.iter().any(|m| m.as_bytes() == *part) {
                kind = trim(part).to_vec();
            }
        }
        let url = esc_url(ctx, &url)?;
        // sprintf( '%d', esc_attr( $length ) ): numeric strings carry no
        // characters esc_attr changes.
        let length = length.to_int();
        let kind = esc_attr(ctx, &kind)?;
        let tag = [
            b"<link href=\"".as_slice(),
            &url,
            b"\" rel=\"enclosure\" length=\"",
            length.to_string().as_bytes(),
            b"\" type=\"",
            &kind,
            b"\" />\n",
        ]
        .concat();
        out.extend(bytes(&apply_filters(
            ctx,
            "atom_enclosure",
            text(&tag),
            &[],
        )));
        take_error(ctx)?;
    }
    Ok(out)
}

/// The posts feed templates (feed-rss2.php, feed-atom.php, feed-rss.php,
/// feed-rdf.php) for the do_feed template `name`.
pub fn render_posts<C: FeedContext>(
    ctx: &mut C,
    name: &str,
    query: &WpQuery,
    comment_dates: &[Vec<u8>],
) -> Result<Vec<u8>, FeedError> {
    let charset = option(ctx, "blog_charset")?;
    ctx.feed_state().wp_query = Some(std::sync::Arc::new(query.clone()));
    // The feed query's update_post_caches() primed its posts' terms.
    crate::terms::prime_post_terms(ctx, &query.posts)?;
    let out = match name {
        "rss2" => crate::rss2::render(ctx, query, &charset, comment_dates),
        "atom" => crate::atom::render(ctx, query, &charset, comment_dates),
        "rss" => crate::rss::render(ctx, query, &charset, comment_dates),
        "rdf" => crate::rdf::render(ctx, query, &charset, comment_dates),
        _ => unsupported(format!("{name} feed templates")),
    };
    ctx.feed_state().post = None;
    out
}
