//! rest-api/endpoints/class-wp-rest-posts-controller.php::create_item and
//! post.php::wp_insert_post for draft/pending posts and root pages.
use crate::{Outcome, RestContext, RestError, RestErrorResponse, posts, unsupported};
use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use wprs_db::Field;
use wprs_hooks::do_action;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

pub(crate) fn param<'a>(args: &'a PhpArray, name: &str) -> Option<&'a Value> {
    args.get(&Key::from_bytes(name.as_bytes().to_vec()))
}

pub(crate) fn title_slug<C: RestContext>(
    ctx: &mut C,
    title: &[u8],
    fallback: &[u8],
) -> Result<Vec<u8>, RestError> {
    let mut folded = Vec::new();
    if !title.is_ascii() {
        let locale = wprs_options::get(ctx, "WPLANG", None)?;
        if !matches!(locale, Value::Bool(false))
            && !matches!(&locale, Value::String(locale) if locale.is_empty() || locale == b"en_US")
        {
            return unsupported("localized non-ASCII REST title slugs");
        }
        crate::require_unhooked(ctx, "sanitize_title")?;
        for letter in std::str::from_utf8(title)
            .map_err(|_| RestError::Unsupported("non-UTF8 title slug".into()))?
            .chars()
        {
            let replacement = match letter {
                'ª' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
                'º' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
                'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
                'Æ' => "AE",
                'æ' => "ae",
                'Ç' => "C",
                'ç' => "c",
                'È' | 'É' | 'Ê' | 'Ë' => "E",
                'è' | 'é' | 'ê' | 'ë' => "e",
                'Ì' | 'Í' | 'Î' | 'Ï' => "I",
                'ì' | 'í' | 'î' | 'ï' => "i",
                'Ð' => "D",
                'ð' => "d",
                'Ñ' => "N",
                'ñ' => "n",
                'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "O",
                'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
                'ù' | 'ú' | 'û' | 'ü' => "u",
                'Ý' => "Y",
                'ý' | 'ÿ' => "y",
                'Þ' => "TH",
                'þ' => "th",
                'ß' => "s",
                letter if letter.is_ascii() => {
                    folded.push(letter as u8);
                    continue;
                }
                _ => {
                    return unsupported(
                        "REST title slugs outside ASCII and Latin-1 accent folding",
                    );
                }
            };
            folded.extend_from_slice(replacement.as_bytes());
        }
    } else {
        folded.extend_from_slice(title);
    }
    wprs_formatting::slug::sanitize_title::<C, std::convert::Infallible>(ctx, &folded, fallback)
        .map_err(|error| RestError::Unsupported(format!("{error:?}")))
}

pub(crate) fn bytes(args: &PhpArray, name: &str) -> Result<Option<Vec<u8>>, RestError> {
    match param(args, name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(Value::Array(value)) if matches!(name, "title" | "content" | "excerpt") => {
            bytes(value, "raw")
        }
        _ => unsupported(format!(
            "REST post write argument {name} outside the string subset"
        )),
    }
}

/// sanitize_post( 'db' ) on every saved post row: wp_update_post merges the
/// stored fields, so existing title/content/excerpt are filtered again.
pub(crate) fn sanitize_saved_row(row: &mut Row) {
    for name in ["title", "content", "excerpt"] {
        let column = format!("post_{name}");
        let value = sanitize_saved_text(name, &field(row, &column));
        set(row, &column, value);
    }
}

/// The core title_save_pre (trim) and content_save_pre/excerpt_save_pre
/// (convert_invalid_entities) defaults; balanceTags refuses earlier.
pub(crate) fn sanitize_saved_text(name: &str, value: &[u8]) -> Vec<u8> {
    if name == "title" {
        let trim = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0 | 11);
        let start = value
            .iter()
            .position(|byte| !trim(byte))
            .unwrap_or(value.len());
        let end = value
            .iter()
            .rposition(|byte| !trim(byte))
            .map_or(start, |at| at + 1);
        return value[start..end].to_vec();
    }
    if !matches!(name, "content" | "excerpt") {
        return value.to_vec();
    }
    let replacements = [
        "&#8364;", "", "&#8218;", "&#402;", "&#8222;", "&#8230;", "&#8224;", "&#8225;", "&#710;",
        "&#8240;", "&#352;", "&#8249;", "&#338;", "", "&#381;", "", "", "&#8216;", "&#8217;",
        "&#8220;", "&#8221;", "&#8226;", "&#8211;", "&#8212;", "&#732;", "&#8482;", "&#353;",
        "&#8250;", "&#339;", "", "&#382;", "&#376;",
    ];
    let mut saved = Vec::new();
    let mut offset = 0;
    while offset < value.len() {
        if value[offset..].starts_with(b"&#1") && offset + 6 <= value.len() {
            let entity = &value[offset..offset + 6];
            if entity[3].is_ascii_digit() && entity[4].is_ascii_digit() && entity[5] == b';' {
                let number = 100 + (entity[3] - b'0') as usize * 10 + (entity[4] - b'0') as usize;
                if let Some(replacement) = number
                    .checked_sub(128)
                    .and_then(|index| replacements.get(index))
                {
                    saved.extend_from_slice(replacement.as_bytes());
                    offset += 6;
                    continue;
                }
            }
        }
        saved.push(value[offset]);
        offset += 1;
    }
    saved
}

fn integer(args: &PhpArray, name: &str) -> Result<i64, RestError> {
    match param(args, name) {
        None | Some(Value::Null) => Ok(0),
        Some(Value::Int(value)) => Ok(*value),
        Some(Value::String(value)) => std::str::from_utf8(value)
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| RestError::Unsupported(format!("REST write integer argument {name}"))),
        _ => unsupported(format!("REST write integer argument {name}")),
    }
}

pub(crate) fn local_datetime<C: RestContext>(
    ctx: &mut C,
    local: &[u8],
) -> Result<DateTime<FixedOffset>, RestError> {
    let local = std::str::from_utf8(local)
        .ok()
        .and_then(|value| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").ok())
        .ok_or_else(|| RestError::Unsupported("invalid local post datetime".into()))?;
    let zone = wprs_options::get(ctx, "timezone_string", None)?;
    if let Value::String(zone) = zone
        && !zone.is_empty()
    {
        let zone = std::str::from_utf8(&zone)
            .ok()
            .and_then(|zone| zone.parse::<chrono_tz::Tz>().ok())
            .ok_or_else(|| RestError::Unsupported("invalid site timezone".into()))?;
        return zone
            .from_local_datetime(&local)
            .single()
            .map(|date| date.fixed_offset())
            .ok_or_else(|| {
                RestError::Unsupported("ambiguous/nonexistent local post datetime".into())
            });
    }
    let offset = wprs_options::get(ctx, "gmt_offset", None)?;
    let hours = match offset {
        Value::Float(value) => value,
        Value::Int(value) => value as f64,
        Value::String(value) => std::str::from_utf8(&value)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !hours.is_finite() {
        return unsupported("invalid site GMT offset");
    }
    FixedOffset::east_opt((hours * 3600.0) as i32)
        .and_then(|zone| zone.from_local_datetime(&local).single())
        .ok_or_else(|| RestError::Unsupported("invalid site GMT offset".into()))
}

pub(crate) fn dates<C: RestContext>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<(Vec<u8>, Vec<u8>), RestError> {
    let local = bytes(args, "date")?;
    let gmt = bytes(args, "date_gmt")?;
    if let Some(gmt) = gmt {
        let gmt = parse_date(&gmt)?;
        let local = site_time(ctx, gmt.and_utc().timestamp())?;
        return Ok((
            local,
            gmt.format("%Y-%m-%d %H:%M:%S").to_string().into_bytes(),
        ));
    }
    if let Some(local) = local {
        let local = parse_date(&local)?
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
            .into_bytes();
        let gmt = local_datetime(ctx, &local)?
            .with_timezone(&Utc)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
            .into_bytes();
        return Ok((local, gmt));
    }
    Ok((
        site_time(ctx, wprs_auth::cookie::AuthContext::now(ctx))?,
        b"0000-00-00 00:00:00".to_vec(),
    ))
}

fn parse_date(date: &[u8]) -> Result<NaiveDateTime, RestError> {
    let date = std::str::from_utf8(date)
        .map_err(|_| RestError::Unsupported("non-UTF8 REST date".into()))?;
    NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| RestError::Unsupported("REST dates outside local ISO8601 seconds".into()))
}

pub(crate) fn site_time<C: RestContext>(ctx: &mut C, seconds: i64) -> Result<Vec<u8>, RestError> {
    let utc = DateTime::from_timestamp(seconds, 0)
        .ok_or_else(|| RestError::Unsupported("post time outside range".into()))?;
    let zone = wprs_options::get(ctx, "timezone_string", None)?;
    if let Value::String(zone) = zone
        && !zone.is_empty()
    {
        let zone = std::str::from_utf8(&zone)
            .ok()
            .and_then(|zone| zone.parse::<chrono_tz::Tz>().ok())
            .ok_or_else(|| RestError::Unsupported("invalid site timezone".into()))?;
        return Ok(utc
            .with_timezone(&zone)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
            .into_bytes());
    }
    let offset = local_datetime(ctx, b"2000-01-01 00:00:00")?
        .offset()
        .local_minus_utc();
    Ok(wprs_php::date::gmdate_mysql(seconds + i64::from(offset)).into_bytes())
}

pub(crate) fn row_fields(row: &Row) -> Vec<(&str, Field)> {
    row.iter()
        .filter(|(name, _)| name != "ID")
        .map(|(name, value)| {
            (
                name.as_str(),
                Field::Text(value.clone().unwrap_or_default()),
            )
        })
        .collect()
}

pub(crate) fn set(row: &mut Row, name: &str, value: Vec<u8>) {
    if let Some((_, current)) = row.iter_mut().find(|(field, _)| field == name) {
        *current = Some(value);
    } else {
        row.push((name.to_string(), Some(value)));
    }
}

pub(crate) fn field(row: &Row, name: &str) -> Vec<u8> {
    row.iter()
        .find(|(field, _)| field == name)
        .and_then(|(_, value)| value.clone())
        .unwrap_or_default()
}

pub(crate) fn model_error(error: wprs_model::ModelError) -> RestError {
    match error {
        wprs_model::ModelError::Database => RestError::Database,
        error => RestError::Unsupported(error.to_string()),
    }
}

pub(crate) fn create<C: RestContext + 'static>(
    ctx: &mut C,
    ty: &posts::PostType,
    args: &PhpArray,
) -> Outcome {
    if wprs_options::get(ctx, "use_balanceTags", None)?.to_bool() {
        return unsupported("REST post writes with automatic tag balancing");
    }
    for name in [
        "author",
        "sticky",
        "categories",
        "tags",
        "meta",
        "template",
        "featured_media",
        "format",
    ] {
        if param(args, name).is_some() {
            return unsupported(format!("REST post write argument {name}"));
        }
    }
    if param(args, "id").is_some_and(Value::to_bool) {
        return Ok(Err(RestErrorResponse {
            code: "rest_post_exists",
            message: "Cannot create existing post.",
            status: 400,
        }));
    }
    let status = bytes(args, "status")?.unwrap_or_else(|| b"draft".to_vec());
    if !matches!(status.as_slice(), b"draft" | b"pending") {
        return unsupported("REST post creation outside draft/pending statuses");
    }
    if integer(args, "parent")? != 0 {
        return unsupported("REST post creation with a nonzero parent");
    }
    if ty.name == "page" && param(args, "excerpt").is_some() {
        return unsupported("REST page excerpt arguments");
    }
    if ty.name != "page" && param(args, "menu_order").is_some() {
        return unsupported("REST menu_order arguments for posts");
    }
    let mut row: Row = Vec::new();
    for name in [
        "post_content",
        "post_content_filtered",
        "post_title",
        "post_excerpt",
        "post_password",
        "post_name",
        "to_ping",
        "pinged",
        "post_mime_type",
        "guid",
    ] {
        set(&mut row, name, Vec::new());
    }
    for name in ["title", "content", "excerpt"] {
        if let Some(value) = bytes(args, name)? {
            if !crate::can(ctx, b"unfiltered_html", &[])? {
                return unsupported("REST content writes without unfiltered_html");
            }
            set(
                &mut row,
                &format!("post_{name}"),
                sanitize_saved_text(name, &value),
            );
        }
    }
    if ty.name == "post"
        && ["post_title", "post_content", "post_excerpt"]
            .iter()
            .all(|name| field(&row, name).is_empty() || field(&row, name) == b"0")
    {
        return Ok(Err(RestErrorResponse {
            code: "empty_content",
            message: "Content, title, and excerpt are empty.",
            status: 400,
        }));
    }
    let slug = bytes(args, "slug")?.unwrap_or_default();
    if !slug
        .iter()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        || slug.len() > 180
        || slug == b"feed"
        || slug == b"embed"
        || (!slug.is_empty() && slug.iter().all(u8::is_ascii_digit))
    {
        return unsupported("REST write slug outside the lowercase ASCII subset");
    }
    if !slug.is_empty() {
        let prefix = ctx.table_prefix();
        let quoted = format!("'{}'", std::str::from_utf8(&slug).unwrap_or_default());
        if !ctx.query_column(&format!("SELECT ID FROM {prefix}posts WHERE post_name = {quoted} AND post_type IN ('{}', 'attachment') LIMIT 1", ty.name))?.is_empty() { return unsupported("REST write slug collisions"); }
    }
    set(&mut row, "post_name", slug);
    if status == b"pending"
        && !crate::can(
            ctx,
            if ty.name == "page" {
                b"publish_pages"
            } else {
                b"publish_posts"
            },
            &[],
        )?
    {
        set(&mut row, "post_name", Vec::new());
    }
    if let Some(password) = bytes(args, "password")? {
        set(&mut row, "post_password", password);
    }
    let (local, gmt) = dates(ctx, args)?;
    set(&mut row, "post_date", local.clone());
    set(&mut row, "post_modified", local);
    set(&mut row, "post_date_gmt", gmt.clone());
    set(&mut row, "post_modified_gmt", gmt);
    set(&mut row, "post_status", status);
    set(&mut row, "post_type", ty.name.as_bytes().to_vec());
    set(
        &mut row,
        "post_author",
        wprs_auth::capabilities::CapabilityContext::current_user_id(ctx)
            .to_string()
            .into_bytes(),
    );
    set(&mut row, "post_parent", b"0".to_vec());
    set(
        &mut row,
        "menu_order",
        integer(args, "menu_order")?.to_string().into_bytes(),
    );
    for (name, option) in [
        ("comment_status", "default_comment_status"),
        ("ping_status", "default_ping_status"),
    ] {
        let value = match bytes(args, name)? {
            Some(value) => value,
            None if ty.name == "page" => b"closed".to_vec(),
            None => crate::string_of(wprs_options::get(ctx, option, None)?, option)?,
        };
        if !matches!(value.as_slice(), b"open" | b"closed") {
            return unsupported("REST write comment/ping status outside open/closed");
        }
        set(&mut row, name, value);
    }
    for hook in [
        "wp_insert_post_empty_content",
        "wp_insert_post_parent",
        "wp_insert_post_data",
        "pre_post_insert",
        "wp_after_insert_post",
        "sanitize_title",
    ] {
        crate::require_unhooked(ctx, hook)?;
    }
    crate::require_unhooked(ctx, &format!("rest_pre_insert_{}", ty.name))?;
    crate::require_unhooked(ctx, &format!("rest_insert_{}", ty.name))?;
    crate::require_unhooked(ctx, &format!("rest_after_insert_{}", ty.name))?;
    let category = if ty.name == "post" {
        let category = wprs_options::get(ctx, "default_category", None)?.to_int();
        let prefix = ctx.table_prefix();
        let rows = ctx.query_column(&format!("SELECT term_taxonomy_id FROM {prefix}term_taxonomy WHERE term_id = {category} AND taxonomy = 'category'"))?;
        let Some(category) = rows.first() else {
            return unsupported("REST post writes with an absent default category");
        };
        Some(Value::String(category.clone()).to_int())
    } else {
        None
    };
    title_slug(ctx, &field(&row, "post_title"), b"1")?;
    do_action(
        ctx,
        "pre_post_insert",
        &[posts::row_object(&row, "stdClass")],
    );
    let id = ctx
        .insert_row("posts", &row_fields(&row))
        .map_err(model_error)? as i64;
    set(&mut row, "ID", id.to_string().into_bytes());
    if let Some(category) = category {
        ctx.insert_row(
            "term_relationships",
            &[
                ("object_id", Field::Int(id)),
                ("term_taxonomy_id", Field::Int(category)),
                ("term_order", Field::Int(0)),
            ],
        )
        .map_err(model_error)?;
    }
    let guid = wprs_feeds::content::get_permalink(ctx, &row)?;
    ctx.update_rows(
        "posts",
        &[("guid", Field::Text(guid))],
        &[("ID", Field::Int(id))],
    )
    .map_err(model_error)?;
    let mut response = posts::written_response(ctx, ty, id)?;
    response.status = 201;
    response.header(
        "Location",
        String::from_utf8_lossy(&crate::url::rest_url(
            ctx,
            format!("wp/v2/{}/{id}", ty.rest_base).as_bytes(),
        )?)
        .into_owned(),
        true,
    );
    Ok(Ok(response))
}
