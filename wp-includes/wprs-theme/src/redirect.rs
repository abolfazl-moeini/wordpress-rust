//! canonical.php::redirect_canonical for sites with pretty permalinks.
use crate::{ThemeContext, ThemeError};
use wprs_feeds::permalinks as pl;
use wprs_feeds::{FeedContext, Response, content};
use wprs_formatting::query_arg::add_query_arg;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;
use wprs_query::wp_query::{WpQuery, post_field, post_id};

fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}
fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}
fn string(value: Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        _ => unsupported("canonical filter string coercion"),
    }
}

#[derive(Clone, Default, Debug)]
struct Url {
    scheme: Vec<u8>,
    host: Vec<u8>,
    port: Vec<u8>,
    path: Vec<u8>,
    query: Vec<u8>,
}

/// parse_url for an absolute http(s) URL (fragment dropped).
fn parse_url(url: &[u8]) -> Url {
    let mut out = Url::default();
    let mut rest = url;
    if let Some(at) = rest.windows(3).position(|w| w == b"://") {
        out.scheme = rest[..at].to_vec();
        rest = &rest[at + 3..];
        let end = rest
            .iter()
            .position(|c| matches!(c, b'/' | b'?' | b'#'))
            .unwrap_or(rest.len());
        let authority = &rest[..end];
        match authority.iter().rposition(|c| *c == b':') {
            Some(i)
                if authority[i + 1..].iter().all(u8::is_ascii_digit) && i + 1 < authority.len() =>
            {
                out.host = authority[..i].to_vec();
                out.port = authority[i + 1..].to_vec();
            }
            _ => out.host = authority.to_vec(),
        }
        rest = &rest[end..];
    }
    if let Some(at) = rest.iter().position(|c| *c == b'#') {
        rest = &rest[..at];
    }
    match rest.iter().position(|c| *c == b'?') {
        Some(at) => {
            out.path = rest[..at].to_vec();
            out.query = rest[at + 1..].to_vec();
        }
        None => out.path = rest.to_vec(),
    }
    out
}

fn remove_args<C: FeedContext>(
    ctx: &mut C,
    keys: &[&str],
    query: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let args: Vec<(Vec<u8>, Value)> = keys
        .iter()
        .map(|k| (k.as_bytes().to_vec(), Value::Bool(false)))
        .collect();
    add_query_arg(ctx, &args, query).map_err(|e| ThemeError::Unsupported(e.0.into()))
}

/// _remove_qs_args_if_not_in_url.
fn remove_if_not_in_url<C: FeedContext>(
    ctx: &mut C,
    query: &[u8],
    keys: &[&str],
    url: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    let parsed = parse_url(url);
    if parsed.query.is_empty() {
        return remove_args(ctx, keys, query);
    }
    let Some(args) = wprs_php::functions::parse_str(&parsed.query) else {
        return unsupported("array canonical query arguments");
    };
    let mut query = query.to_vec();
    for k in keys {
        if args.get(&Key::from_bytes(k.as_bytes().to_vec())).is_none() {
            query = remove_args(ctx, &[k], &query)?;
        }
    }
    Ok(query)
}

fn var<'a>(main: &'a WpQuery, name: &str) -> Option<&'a Value> {
    main.vars.get(&Key::from_bytes(name.as_bytes().to_vec()))
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !(s.is_empty() || s == b"0"),
        Some(v) => v.to_bool(),
    }
}
fn var_int(main: &WpQuery, name: &str) -> i64 {
    var(main, name).map_or(0, Value::to_int)
}
fn var_bytes(main: &WpQuery, name: &str) -> Vec<u8> {
    match var(main, name) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Int(n)) => n.to_string().into_bytes(),
        _ => Vec::new(),
    }
}
fn get_has(get: &PhpArray, name: &str) -> bool {
    truthy(get.get(&Key::from_bytes(name.as_bytes().to_vec())))
}

fn load_post<C: FeedContext>(ctx: &mut C, id: i64) -> Result<Option<Row>, ThemeError> {
    let p = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!("SELECT * FROM {p}posts WHERE ID = {id}"))?
        .into_iter()
        .next())
}

/// is_post_publicly_viewable for anonymous visitors.
fn publicly_viewable(post: &Row) -> bool {
    let kind = post_field(post, "post_type").unwrap_or_default();
    let status = post_field(post, "post_status").unwrap_or_default();
    wprs_model::registry::post_type(kind).is_some_and(wprs_model::registry::is_post_type_viewable)
        && wprs_model::registry::post_status(status).is_some_and(|s| s.public)
}

fn is_front_page<C: FeedContext>(
    ctx: &mut C,
    main: &WpQuery,
    queried: i64,
) -> Result<bool, ThemeError> {
    let show = wprs_options::get(ctx, "show_on_front", None)?;
    let front = wprs_options::get(ctx, "page_on_front", None)?.to_int();
    Ok(if show == text(b"posts") {
        main.flags.is_home
    } else {
        show == text(b"page") && front != 0 && main.flags.is_page && queried == front
    })
}

fn redirect_guess_404_permalink<C: FeedContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Option<Vec<u8>>, ThemeError> {
    let name = var_bytes(main, "name");
    if name.is_empty() || name == b"0" {
        return Ok(None);
    }
    let types: Vec<&str> = wprs_model::registry::POST_TYPES
        .iter()
        .filter(|t| !t.exclude_from_search && wprs_model::registry::is_post_type_viewable(t))
        .map(|t| t.name)
        .collect();
    let like = {
        let mut out = Vec::new();
        for c in &name {
            if matches!(c, b'%' | b'_' | b'\\') {
                out.push(b'\\');
            }
            out.push(*c);
        }
        out.extend(b"%");
        out
    };
    let quote = |b: &[u8]| -> Result<String, ThemeError> {
        String::from_utf8(wprs_db::esc_sql(b))
            .map(|s| format!("'{s}'"))
            .map_err(|_| ThemeError::Unsupported("non-UTF-8 canonical SQL".into()))
    };
    let mut r#where = format!("post_name LIKE {}", quote(&like)?);
    let post_type = var_bytes(main, "post_type");
    if !post_type.is_empty() && post_type != b"0" {
        if !types.iter().any(|t| t.as_bytes() == post_type.as_slice()) {
            return Ok(None);
        }
        r#where += &format!(" AND post_type = {}", quote(&post_type)?);
    } else {
        let list: Vec<String> = types.iter().map(|t| format!("'{t}'")).collect();
        r#where += &format!(" AND post_type IN ({})", list.join(", "));
    }
    for (name, function) in [
        ("year", "YEAR(post_date)"),
        ("monthnum", "MONTH(post_date)"),
        ("day", "DAYOFMONTH(post_date)"),
    ] {
        let value = var_int(main, name);
        if value != 0 {
            r#where += &format!(" AND {function} = {value}");
        }
    }
    let p = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT ID FROM {p}posts WHERE {} AND post_status IN ('publish')",
        r#where
    ))?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let id = Value::String(post_field(first, "ID").unwrap_or_default().to_vec()).to_int();
    let Some(post) = load_post(ctx, id)? else {
        return Ok(None);
    };
    if truthy(var(main, "feed")) {
        return Ok(Some(pl::get_post_comments_feed_link(ctx, &post)?));
    }
    let page = var_int(main, "page");
    if page > 1 {
        let link = pl::trailingslashit(pl::get_permalink(ctx, &post)?);
        let tail = pl::user_trailingslashit(ctx, page.to_string().into_bytes(), "single_paged")?;
        return Ok(Some([link, tail].concat()));
    }
    Ok(Some(pl::get_permalink(ctx, &post)?))
}

fn checkdate(month: i64, day: i64, year: i64) -> bool {
    if !(1..=12).contains(&month) || !(1..=32767).contains(&year) || day < 1 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= days
}

/// preg_replace for a fixed-suffix pattern: removes one trailing match of
/// `/<name>/?[0-9]+?(/+)?$` style endings handled by the callers.
fn strip_suffix_pagination(path: &[u8], base: &str) -> Option<Vec<u8>> {
    // "#/$base/?[0-9]+?(/+)?$#"
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    let mut digits = end;
    while digits > 0 && path[digits - 1].is_ascii_digit() {
        digits -= 1;
    }
    if digits == end {
        return None;
    }
    let mut cut = digits;
    if cut > 0 && path[cut - 1] == b'/' {
        cut -= 1;
    }
    let b = base.as_bytes();
    if cut > b.len() && &path[cut - b.len()..cut] == b && path[cut - b.len() - 1] == b'/' {
        let mut out = path[..cut - b.len()].to_vec();
        out.push(b'/');
        return Some(out);
    }
    None
}

/// "#/(comments/?)?(feed|rss2?|rdf|atom)(/+|$)#" anywhere at the end.
fn strip_feed_suffix(path: &[u8]) -> Option<Vec<u8>> {
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    for word in [&b"feed"[..], b"rss2", b"rss", b"rdf", b"atom"] {
        if end > word.len()
            && &path[end - word.len()..end] == word
            && path[end - word.len() - 1] == b'/'
        {
            let mut start = end - word.len() - 1;
            // optional "comments/"
            let before = &path[..start];
            let trimmed_len = before.len();
            let mut cut = start;
            for pre in [&b"/comments/"[..], b"/comments"] {
                if trimmed_len >= pre.len() && before.ends_with(pre) {
                    cut = trimmed_len - pre.len();
                    break;
                }
            }
            if cut != start {
                start = cut;
            }
            let mut out = path[..start].to_vec();
            out.push(b'/');
            return Some(out);
        }
    }
    None
}

/// "#/{$base}-[0-9]+(/+)?$#".
fn strip_comment_page(path: &[u8], base: &str) -> Option<Vec<u8>> {
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    let mut digits = end;
    while digits > 0 && path[digits - 1].is_ascii_digit() {
        digits -= 1;
    }
    if digits == end || digits == 0 || path[digits - 1] != b'-' {
        return None;
    }
    let cut = digits - 1;
    let b = base.as_bytes();
    if cut > b.len() && &path[cut - b.len()..cut] == b && path[cut - b.len() - 1] == b'/' {
        let mut out = path[..cut - b.len()].to_vec();
        out.push(b'/');
        return Some(out);
    }
    None
}

pub fn redirect_canonical<C: ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
) -> Result<Option<Response>, ThemeError> {
    let rw = pl::rewrite(ctx)?;
    let f = main.flags;
    if !rw.using_permalinks()
        || f.is_admin
        || f.is_search
        || f.is_preview
        || f.is_trackback
        || f.is_favicon
    {
        return Ok(None);
    }
    let uri = ctx.request_uri();
    let host = ctx.request_host();
    if host.is_empty() {
        return unsupported("canonical request without Host");
    }
    let requested = [b"http://".as_slice(), &host, &uri].concat();
    let original = parse_url(&requested);
    let get = match wprs_php::functions::parse_str(&original.query) {
        Some(g) => g,
        None => return unsupported("array canonical query arguments"),
    };
    let mut redirect = original.clone();
    // trailing %C2%A0 (non-breaking space) is dropped.
    while redirect.path.len() >= 6
        && redirect.path[redirect.path.len() - 6..].eq_ignore_ascii_case(b"%C2%A0")
    {
        let n = redirect.path.len() - 6;
        redirect.path.truncate(n);
    }
    if truthy(var(main, "preview")) {
        redirect.query = remove_args(ctx, &["preview"], &redirect.query)?;
    }
    let mut redirect_url: Option<Vec<u8>> = None;
    let mut redirect_obj: Option<Row> = None;
    let mut post_id_q = var_int(main, "p");
    if f.is_feed && post_id_q != 0 {
        let post = load_post(ctx, post_id_q)?;
        if let Some(post) = post {
            let url = pl::get_post_comments_feed_link(ctx, &post)?;
            redirect.query = remove_if_not_in_url(
                ctx,
                &redirect.query,
                &[
                    "p",
                    "page_id",
                    "attachment_id",
                    "pagename",
                    "name",
                    "post_type",
                    "feed",
                ],
                &url,
            )?;
            redirect.path = parse_url(&url).path;
            redirect_obj = Some(post);
            redirect_url = Some(url);
        }
    }
    if f.is_singular && main.post_count < 1 && post_id_q != 0 {
        let p = ctx.table_prefix();
        let rows = ctx.query_rows(&format!(
            "SELECT post_type, post_parent FROM {p}posts WHERE ID = {post_id_q}"
        ))?;
        if let Some(vars) = rows.first() {
            if post_field(vars, "post_type") == Some(b"revision") {
                let parent =
                    Value::String(post_field(vars, "post_parent").unwrap_or_default().to_vec())
                        .to_int();
                if parent > 0 {
                    post_id_q = parent;
                }
            }
            if let Some(post) = load_post(ctx, post_id_q)? {
                let url = pl::get_permalink(ctx, &post)?;
                redirect.query = remove_if_not_in_url(
                    ctx,
                    &redirect.query,
                    &[
                        "p",
                        "page_id",
                        "attachment_id",
                        "pagename",
                        "name",
                        "post_type",
                    ],
                    &url,
                )?;
                redirect_obj = Some(post);
                redirect_url = Some(url);
            }
        }
    }
    let (queried_obj, queried_id) = wprs_query::wp_query::get_queried_object(ctx, main)?;
    if f.is_404 {
        let id = var_int(main, "p")
            .max(var_int(main, "page_id"))
            .max(var_int(main, "attachment_id"));
        if id != 0
            && let Some(post) = load_post(ctx, id)?
        {
            let kind = post_field(&post, "post_type").unwrap_or_default();
            let public = wprs_model::registry::post_type(kind).is_some_and(|t| t.public);
            if public && post_field(&post, "post_status") != Some(b"auto-draft") {
                let url = pl::get_permalink(ctx, &post)?;
                redirect.query = remove_if_not_in_url(
                    ctx,
                    &redirect.query,
                    &[
                        "p",
                        "page_id",
                        "attachment_id",
                        "pagename",
                        "name",
                        "post_type",
                    ],
                    &url,
                )?;
                redirect_obj = Some(post);
                redirect_url = Some(url);
            }
        }
        let (year, month, day) = (
            var_int(main, "year"),
            var_int(main, "monthnum"),
            var_int(main, "day"),
        );
        if year != 0 && month != 0 && day != 0 {
            if !checkdate(month, day, year) {
                let url = pl::get_month_link(ctx, &year.to_string(), month)?;
                redirect.query =
                    remove_if_not_in_url(ctx, &redirect.query, &["year", "monthnum", "day"], &url)?;
                redirect_url = Some(url);
            }
        } else if year != 0 && month != 0 && month > 12 {
            let url = pl::get_year_link(ctx, &year.to_string())?;
            redirect.query =
                remove_if_not_in_url(ctx, &redirect.query, &["year", "monthnum"], &url)?;
            redirect_url = Some(url);
        }
        if truthy(var(main, "page")) {
            let target = match &queried_obj {
                Some(wprs_query::wp_query::QueriedObject::Post(p)) => Some(post_id(p)),
                _ => main.posts.first().map(post_id),
            };
            if let Some(id) = target
                && let Some(post) = load_post(ctx, id)?
            {
                redirect_url = Some(pl::get_permalink(ctx, &post)?);
                redirect_obj = Some(post);
                let page = var_int(main, "page").to_string();
                let trim: Vec<u8> = [page.as_bytes(), b"/"].concat();
                while redirect.path.last().is_some_and(|c| trim.contains(c)) {
                    redirect.path.pop();
                }
                redirect.query = remove_args(ctx, &["page"], &redirect.query)?;
            }
        }
        if redirect_url.is_none() {
            redirect_url = redirect_guess_404_permalink(ctx, main)?;
            if let Some(url) = &redirect_url {
                redirect.query = remove_if_not_in_url(
                    ctx,
                    &redirect.query,
                    &[
                        "page",
                        "feed",
                        "p",
                        "page_id",
                        "attachment_id",
                        "pagename",
                        "name",
                        "post_type",
                    ],
                    url,
                )?;
            }
        }
    } else {
        let queried_post = || match &queried_obj {
            Some(wprs_query::wp_query::QueriedObject::Post(p)) => Some(p.clone()),
            _ => None,
        };
        let _ = &queried_post;
        if f.is_attachment && redirect_url.is_none() {
            return unsupported("canonical attachment redirects");
        } else if f.is_single && get_has(&get, "p") && redirect_url.is_none() {
            let id = var_int(main, "p");
            if let Some(post) = load_post(ctx, id)? {
                let url = pl::get_permalink(ctx, &post)?;
                redirect.query = remove_args(ctx, &["p", "post_type"], &redirect.query)?;
                redirect_obj = Some(post);
                redirect_url = Some(url);
            }
        } else if f.is_single && get_has(&get, "name") && redirect_url.is_none() {
            if let Some(post) = load_post(ctx, queried_id)? {
                let url = pl::get_permalink(ctx, &post)?;
                redirect.query = remove_args(ctx, &["name"], &redirect.query)?;
                redirect_obj = Some(post);
                redirect_url = Some(url);
            }
        } else if f.is_page && get_has(&get, "page_id") && redirect_url.is_none() {
            let id = var_int(main, "page_id");
            if let Some(post) = load_post(ctx, id)? {
                let url = pl::get_permalink(ctx, &post)?;
                redirect.query = remove_args(ctx, &["page_id"], &redirect.query)?;
                redirect_obj = Some(post);
                redirect_url = Some(url);
            }
        } else if f.is_page
            && !f.is_feed
            && redirect_url.is_none()
            && wprs_options::get(ctx, "show_on_front", None)? == text(b"page")
            && queried_id == wprs_options::get(ctx, "page_on_front", None)?.to_int()
        {
            redirect_url = Some(wprs_feeds::links::home_url(ctx, b"/", Value::Null)?);
        } else if f.is_home && get_has(&get, "page_id") {
            return unsupported("canonical posts page redirects");
        } else if get_has(&get, "m") && (f.is_year || f.is_month || f.is_day) {
            let m = var_bytes(main, "m");
            let s = |a: usize, b: usize| String::from_utf8_lossy(&m[a..b]).into_owned();
            let n = |a: usize, b: usize| s(a, b).parse::<i64>().unwrap_or(0);
            redirect_url = match m.len() {
                4 => Some(pl::get_year_link(ctx, &s(0, 4))?),
                6 => Some(pl::get_month_link(ctx, &s(0, 4), n(4, 6))?),
                8 => Some(pl::get_day_link(ctx, &s(0, 4), n(4, 6), n(6, 8))?),
                _ => None,
            };
            if redirect_url.is_some() {
                redirect.query = remove_args(ctx, &["m"], &redirect.query)?;
            }
        } else if f.is_date {
            let (year, month, day) = (
                var_int(main, "year"),
                var_int(main, "monthnum"),
                var_int(main, "day"),
            );
            if f.is_day && year != 0 && month != 0 && get_has(&get, "day") {
                redirect_url = Some(pl::get_day_link(ctx, &year.to_string(), month, day)?);
                redirect.query = remove_args(ctx, &["year", "monthnum", "day"], &redirect.query)?;
            } else if f.is_month && year != 0 && get_has(&get, "monthnum") {
                redirect_url = Some(pl::get_month_link(ctx, &year.to_string(), month)?);
                redirect.query = remove_args(ctx, &["year", "monthnum"], &redirect.query)?;
            } else if f.is_year && get_has(&get, "year") {
                redirect_url = Some(pl::get_year_link(ctx, &year.to_string())?);
                redirect.query = remove_args(ctx, &["year"], &redirect.query)?;
            }
        } else if f.is_author
            && get_has(&get, "author")
            && matches!(get.get(&Key::from_bytes(b"author".to_vec())), Some(Value::String(s)) if !s.is_empty() && s.iter().all(u8::is_ascii_digit))
        {
            let author = var_int(main, "author");
            let p = ctx.table_prefix();
            let user = ctx.query_rows(&format!(
                "SELECT ID, user_nicename FROM {p}users WHERE ID = {author}"
            ))?;
            if let Some(user) = user.first() {
                let published = ctx.query_rows(&format!(
                    "SELECT ID FROM {p}posts WHERE {p}posts.post_author = {author} AND {p}posts.post_status = 'publish' LIMIT 1"
                ))?;
                if !published.is_empty() {
                    let nicename = post_field(user, "user_nicename")
                        .unwrap_or_default()
                        .to_vec();
                    redirect_url = Some(pl::get_author_posts_url(ctx, author, &nicename)?);
                    redirect.query = remove_args(ctx, &["author"], &redirect.query)?;
                }
            }
        } else if f.is_category || f.is_tag || f.is_tax {
            if let Some(wprs_query::wp_query::QueriedObject::Term(term)) = &queried_obj
                && !redirect.query.is_empty()
            {
                let mut remove: Vec<&str> = vec!["term", "taxonomy"];
                if f.is_category {
                    remove.extend(["category_name", "cat"]);
                } else if f.is_tag {
                    remove.extend(["tag", "tag_id"]);
                } else {
                    return unsupported("canonical custom taxonomy redirects");
                }
                let query_keys_in_get = main.query.iter().all(|(k, _)| get.get(k).is_some());
                if query_keys_in_get {
                    let url = pl::get_term_link(ctx, term)?;
                    redirect.query = remove_args(ctx, &remove, &redirect.query)?;
                    let parsed = parse_url(&url);
                    if !parsed.query.is_empty() {
                        return unsupported("canonical term links with query arguments");
                    }
                    redirect.path = parsed.path;
                }
            }
        } else if f.is_single
            && rw.permalink_structure.contains("%category%")
            && truthy(var(main, "category_name"))
        {
            return unsupported("canonical %category% permalink checks");
        }
        if f.is_singular && truthy(var(main, "page")) {
            let page = var_int(main, "page");
            if redirect_url.is_none()
                && let Some(post) = load_post(ctx, queried_id)?
            {
                redirect_url = Some(pl::get_permalink(ctx, &post)?);
                redirect_obj = Some(post);
            }
            if page > 1 {
                let mut url = pl::trailingslashit(redirect_url.clone().unwrap_or_default());
                if is_front_page(ctx, main, queried_id)? {
                    let tail = pl::user_trailingslashit(
                        ctx,
                        format!("{}/{page}", rw.pagination_base).into_bytes(),
                        "paged",
                    )?;
                    url.extend(tail);
                } else {
                    let tail = pl::user_trailingslashit(
                        ctx,
                        page.to_string().into_bytes(),
                        "single_paged",
                    )?;
                    url.extend(tail);
                }
                redirect_url = Some(url);
            }
            redirect.query = remove_args(ctx, &["page"], &redirect.query)?;
        }
        if truthy(var(main, "sitemap")) {
            return unsupported("canonical sitemap redirects");
        } else if truthy(var(main, "paged")) || f.is_feed || truthy(var(main, "cpage")) {
            let paged = var_int(main, "paged");
            let feed = var_bytes(main, "feed");
            let cpage = var_int(main, "cpage");
            let comments_base = rw.comments_pagination_base;
            loop {
                let before = redirect.path.clone();
                let mut changed = false;
                if let Some(p) = strip_suffix_pagination(&redirect.path, rw.pagination_base) {
                    redirect.path = p;
                    changed = true;
                }
                if let Some(p) = strip_feed_suffix(&redirect.path) {
                    redirect.path = p;
                    changed = true;
                }
                if let Some(p) = strip_comment_page(&redirect.path, comments_base) {
                    redirect.path = p;
                    changed = true;
                }
                if !changed || before == redirect.path {
                    break;
                }
            }
            let mut addl: Vec<u8> = Vec::new();
            let feeds: [&[u8]; 5] = [b"feed", b"rdf", b"rss", b"rss2", b"atom"];
            let default_feed: &[u8] = b"rss2";
            if f.is_feed && feeds.contains(&feed.as_slice()) {
                if !f.is_singular && truthy(var(main, "withcomments")) {
                    addl.extend(b"comments/");
                }
                let format: &[u8] = if (default_feed == b"rss" && feed == b"feed") || feed == b"rss"
                {
                    if default_feed == b"rss2" {
                        b""
                    } else {
                        b"rss2"
                    }
                } else if default_feed == feed.as_slice() || feed == b"feed" {
                    b""
                } else {
                    &feed
                };
                let tail =
                    pl::user_trailingslashit(ctx, [b"feed/".as_slice(), format].concat(), "feed")?;
                addl.extend(tail);
                redirect.query = remove_args(ctx, &["feed"], &redirect.query)?;
            } else if f.is_feed && feed == b"old" {
                return unsupported("old feed file redirects");
            }
            if paged > 0 {
                redirect.query = remove_args(ctx, &["paged"], &redirect.query)?;
                if !f.is_feed {
                    if !f.is_single {
                        if !addl.is_empty() {
                            addl = pl::trailingslashit(addl);
                        }
                        if paged > 1 {
                            let tail = pl::user_trailingslashit(
                                ctx,
                                format!("{}/{paged}", rw.pagination_base).into_bytes(),
                                "paged",
                            )?;
                            addl.extend(tail);
                        }
                    }
                } else if paged > 1 {
                    redirect.query = add_query_arg(
                        ctx,
                        &[(b"paged".to_vec(), Value::Int(paged))],
                        &redirect.query,
                    )
                    .map_err(|e| ThemeError::Unsupported(e.0.into()))?;
                }
            }
            let default_comments_page = match wprs_options::get(ctx, "default_comments_page", None)?
            {
                Value::String(s) => s,
                _ => Vec::new(),
            };
            let page_comments = wprs_options::get(ctx, "page_comments", None)?.to_bool();
            if page_comments
                && ((default_comments_page == b"newest" && cpage > 0)
                    || (default_comments_page != b"newest" && cpage > 1))
            {
                if !addl.is_empty() {
                    addl = pl::trailingslashit(addl);
                }
                let tail = pl::user_trailingslashit(
                    ctx,
                    format!("{comments_base}-{cpage}").into_bytes(),
                    "commentpaged",
                )?;
                addl.extend(tail);
                redirect.query = remove_args(ctx, &["cpage"], &redirect.query)?;
            }
            // '|/index.php/?$|' -> '/'
            if let Some(stripped) = redirect.path.strip_suffix(b"/index.php/") {
                redirect.path = [stripped, b"/"].concat();
            } else if let Some(stripped) = redirect.path.strip_suffix(b"/index.php") {
                redirect.path = [stripped, b"/"].concat();
            }
            redirect.path = pl::user_trailingslashit(ctx, redirect.path.clone(), "")?;
            if !addl.is_empty()
                && rw.using_index_permalinks()
                && !redirect
                    .path
                    .windows(rw.index.len() + 2)
                    .any(|w| w == [b"/", rw.index.as_bytes(), b"/"].concat().as_slice())
            {
                redirect.path = [
                    pl::trailingslashit(redirect.path.clone()),
                    rw.index.as_bytes().to_vec(),
                    b"/".to_vec(),
                ]
                .concat();
            }
            if !addl.is_empty() {
                redirect.path = [pl::trailingslashit(redirect.path.clone()), addl].concat();
            }
            redirect_url = Some(
                [
                    redirect.scheme.as_slice(),
                    b"://",
                    &redirect.host,
                    &redirect.path,
                ]
                .concat(),
            );
        }
        if redirect.path.ends_with(b"wp-register.php") {
            return unsupported("wp-register.php redirects");
        }
    }
    if f.is_attachment {
        return unsupported("canonical attachment URL redirects");
    }
    // Query arguments that survive are appended to the redirect URL.
    redirect.query = strip_leading_query_noise(&redirect.query);
    if let Some(url) = &redirect_url
        && !redirect.query.is_empty()
    {
        let Some(mut parsed) = wprs_php::functions::parse_str(&redirect.query) else {
            return unsupported("array canonical query arguments");
        };
        let target = parse_url(url);
        if truthy(parsed.get(&Key::from_bytes(b"name".to_vec()))) && !target.query.is_empty() {
            let Some(rq) = wprs_php::functions::parse_str(&target.query) else {
                return unsupported("array canonical query arguments");
            };
            if !truthy(rq.get(&Key::from_bytes(b"name".to_vec()))) {
                parsed.remove(&Key::from_bytes(b"name".to_vec()));
            }
        }
        let mut args = Vec::new();
        for (k, v) in parsed.iter() {
            let Key::String(k) = k else {
                return unsupported("numeric canonical query keys");
            };
            let Value::String(v) = v else {
                return unsupported("array canonical query values");
            };
            args.push((
                wprs_formatting::query_arg::rawurlencode(k),
                Value::String(wprs_formatting::query_arg::rawurlencode(v)),
            ));
        }
        let updated =
            add_query_arg(ctx, &args, url).map_err(|e| ThemeError::Unsupported(e.0.into()))?;
        redirect_url = Some(updated);
    }
    if let Some(url) = &redirect_url {
        redirect = parse_url(url);
    }
    let home = parse_url(&wprs_feeds::links::home_url(ctx, b"", Value::Null)?);
    let mut user_home_path = home.path.clone();
    if !home.host.is_empty() {
        redirect.host = home.host.clone();
    }
    if user_home_path.is_empty() {
        user_home_path = b"/".to_vec();
    }
    redirect.port = home.port.clone();
    // '|/index.php/*?$|' -> '/'
    {
        let mut trimmed = redirect.path.clone();
        while trimmed.last() == Some(&b'/') {
            trimmed.pop();
        }
        if let Some(stripped) = trimmed.strip_suffix(rw.index.as_bytes())
            && stripped.last() == Some(&b'/')
        {
            redirect.path = [stripped, b""].concat();
            if redirect.path.is_empty() {
                redirect.path = b"/".to_vec();
            }
        }
    }
    redirect.path = strip_trailing_punctuation(&redirect.path);
    if !redirect.query.is_empty() {
        // The query punctuation/empty-argument cleanup only matters for
        // p/page_id/cat/tag arguments.
        let q = String::from_utf8_lossy(&redirect.query).into_owned();
        if q.split('&').any(|part| {
            let name = part.split('=').next().unwrap_or("");
            matches!(name, "p" | "page_id" | "cat" | "tag")
        }) {
            return unsupported("canonical redirects retaining p/page_id/cat/tag arguments");
        }
        if q.split('&').any(|part| part == "feed=rss") {
            return unsupported("canonical feed=rss normalisation");
        }
    }
    if !rw.using_index_permalinks() {
        redirect.path = replace_all(&redirect.path, format!("/{}/", rw.index).as_bytes(), b"/");
    }
    if !f.is_404 && (!is_front_page(ctx, main, queried_id)? || var_int(main, "paged") > 1) {
        let kind = if var_int(main, "paged") > 0 {
            "paged"
        } else if f.is_single {
            "single"
        } else if f.is_category {
            "category"
        } else if f.is_page {
            "page"
        } else if f.is_day {
            "day"
        } else if f.is_month {
            "month"
        } else if f.is_year {
            "year"
        } else if f.is_home {
            "home"
        } else {
            ""
        };
        redirect.path = pl::user_trailingslashit(ctx, redirect.path.clone(), kind)?;
    } else if is_front_page(ctx, main, queried_id)? {
        redirect.path = pl::trailingslashit(redirect.path.clone());
    }
    if f.is_robots || truthy(var(main, "sitemap")) || truthy(var(main, "sitemap-stylesheet")) {
        redirect.path = pl::untrailingslashit(redirect.path.clone());
    }
    if redirect.path.windows(2).any(|w| w == b"//") {
        let mut out = Vec::new();
        for c in &redirect.path {
            if !(*c == b'/' && out.last() == Some(&b'/')) {
                out.push(*c);
            }
        }
        redirect.path = out;
    }
    if pl::trailingslashit(redirect.path.clone()) == pl::trailingslashit(user_home_path.clone()) {
        redirect.path = pl::trailingslashit(redirect.path.clone());
    }
    let original_low = original.host.to_ascii_lowercase();
    let redirect_low = redirect.host.to_ascii_lowercase();
    if original_low == redirect_low
        || ([b"www.".as_slice(), &original_low].concat() != redirect_low
            && [b"www.".as_slice(), &redirect_low].concat() != original_low)
    {
        redirect.host = original.host.clone();
    }
    let same = original.host == redirect.host
        && original.path == redirect.path
        && original.port == redirect.port
        && original.query == redirect.query;
    let mut final_url = redirect_url.clone();
    if !same {
        let mut url = [redirect.scheme.as_slice(), b"://", &redirect.host].concat();
        if !redirect.port.is_empty() {
            url.push(b':');
            url.extend(&redirect.port);
        }
        url.extend(&redirect.path);
        if !redirect.query.is_empty() {
            url.push(b'?');
            url.extend(&redirect.query);
        }
        final_url = Some(url);
    }
    let Some(mut target) = final_url else {
        return Ok(None);
    };
    if target.is_empty() || target == requested {
        return Ok(None);
    }
    if let Some(obj) = &redirect_obj
        && !publicly_viewable(obj)
    {
        return Ok(None);
    }
    target = string(apply_filters(
        ctx,
        "redirect_canonical",
        text(&target),
        &[text(&requested)],
    ))?;
    if target.is_empty() || strip_fragment(&target) == strip_fragment(&requested) {
        return Ok(None);
    }
    let _ = content::field;
    crate::canonical::redirect_response(ctx, main, &target)
}

fn strip_fragment(url: &[u8]) -> Vec<u8> {
    match url.iter().position(|c| *c == b'#') {
        Some(at) => url[..at].to_vec(),
        None => url.to_vec(),
    }
}

fn strip_leading_query_noise(query: &[u8]) -> Vec<u8> {
    // preg_replace('#^\??&*?#', '', ...)
    let mut i = 0;
    if query.first() == Some(&b'?') {
        i = 1;
    }
    query[i..].to_vec()
}

fn replace_all(subject: &[u8], search: &[u8], with: &[u8]) -> Vec<u8> {
    wprs_formatting::query_arg::replace_all(subject, search, with)
}

/// Trailing punctuation the canonical redirect removes from the path.
fn strip_trailing_punctuation(path: &[u8]) -> Vec<u8> {
    const TOKENS: &[&[u8]] = &[
        b" ",
        b"%20",
        b"!",
        b"%21",
        b"\"",
        b"%22",
        b"'",
        b"%27",
        b"(",
        b"%28",
        b")",
        b"%29",
        b",",
        b"%2C",
        b".",
        b"%2E",
        b";",
        b"%3B",
        b"{",
        b"%7B",
        b"}",
        b"%7D",
        b"%E2%80%9C",
        b"%E2%80%9D",
    ];
    let mut path = path.to_vec();
    'outer: loop {
        for t in TOKENS {
            if path.len() >= t.len() && path[path.len() - t.len()..].eq_ignore_ascii_case(t) {
                let n = path.len() - t.len();
                path.truncate(n);
                continue 'outer;
            }
        }
        return path;
    }
}
