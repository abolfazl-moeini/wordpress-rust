//! `wprs link-template-check`: replays link-template.php URL builder programs
//! (test tooling). Counterpart of `harness/php/link-template-check.php`.

use crate::Ctx;
use serde_json::{Value as Json, json};
use wprs_feeds::permalinks as p;
use wprs_php::Value;

fn text(bytes: Vec<u8>) -> Json {
    json!(String::from_utf8_lossy(&bytes))
}

fn finish<E: std::fmt::Display>(r: Result<Vec<u8>, E>) -> Json {
    match r {
        Ok(b) => text(b),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn with_post(
    ctx: &mut Ctx,
    call: &Json,
    f: impl FnOnce(&mut Ctx, &wprs_query::Row) -> Result<Vec<u8>, wprs_feeds::FeedError>,
) -> Json {
    match p::post_row(ctx, call["id"].as_i64().unwrap_or(0)) {
        Ok(Some(post)) => finish(f(ctx, &post)),
        Ok(None) => json!(false),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn search_arg(query: &str) -> Vec<u8> {
    if query.is_empty() || query == "0" {
        Vec::new()
    } else {
        wprs_formatting::comment::stripslashes(query.as_bytes())
    }
}

fn site_url_call(ctx: &mut Ctx, name: &str, call: &Json) -> Json {
    use crate::login as l;
    let path = call["path"].as_str().unwrap_or("");
    let scheme = call["scheme"].as_str();
    // admin_url()-style functions default to the 'admin' scheme.
    let admin_scheme = scheme.unwrap_or("admin");
    let r = match name {
        "set_url_scheme" => {
            l::set_url_scheme(ctx, call["url"].as_str().unwrap_or("").as_bytes(), scheme)
        }
        "site_url" | "get_site_url" => l::site_url(ctx, path, scheme),
        "network_site_url" => l::network_site_url(ctx, path, scheme),
        "home_url" if scheme.is_none() => l::home_url(ctx, path),
        "home_url" | "get_home_url" => l::get_home_url(ctx, path, scheme),
        "network_home_url" => l::network_home_url(ctx, path, scheme),
        "admin_url" | "get_admin_url" | "network_admin_url" => {
            l::admin_url(ctx, path, admin_scheme)
        }
        "user_admin_url" => l::user_admin_url(ctx, path, admin_scheme),
        "self_admin_url" => l::self_admin_url(ctx, path, admin_scheme),
        "includes_url" => l::includes_url_scheme(ctx, path, scheme),
        _ => l::content_url(ctx, path),
    };
    match r {
        Ok(b) => text(b),
        Err(e) => json!({"error": e}),
    }
}

fn privacy_call(ctx: &mut Ctx, name: &str, call: &Json) -> Json {
    use wprs_theme::classic::general as g;
    let page = call["page"].as_i64().unwrap_or(0);
    let _ = wprs_options::update(
        ctx,
        "wp_page_for_privacy_policy",
        Value::Int(page),
        &Value::Null,
    );
    let (before, after) = (
        call["before"].as_str().unwrap_or(""),
        call["after"].as_str().unwrap_or(""),
    );
    let r = match name {
        "get_privacy_policy_url" => g::privacy_policy_url(ctx).map(|(url, _)| url),
        "get_the_privacy_policy_link" => g::get_the_privacy_policy_link(ctx, before, after),
        _ => {
            wprs_theme::classic::ob_start(ctx);
            let r = g::the_privacy_policy_link(ctx, before, after);
            let out = wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default();
            r.map(|()| out)
        }
    };
    match r {
        Ok(b) => text(b),
        Err(e) => json!({"error": e.to_string()}),
    }
}

/// An empty feed means get_default_feed().
fn feed_arg(feed: &str) -> String {
    if feed.is_empty() {
        "rss2".into()
    } else {
        feed.into()
    }
}

fn opt<E: std::fmt::Display>(r: Result<Option<Vec<u8>>, E>) -> Json {
    match r {
        Ok(Some(b)) => text(b),
        Ok(None) => json!(false),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn optn<E: std::fmt::Display>(r: Result<Option<Vec<u8>>, E>) -> Json {
    match r {
        Ok(Some(b)) => text(b),
        Ok(None) => Json::Null,
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn call(ctx: &mut Ctx, call: &Json) -> Json {
    ctx.current_user = call["user"].as_u64().unwrap_or(0);
    let id = call["id"].as_i64().unwrap_or(0);
    match call["fn"].as_str() {
        Some("get_dashboard_url") => {
            return finish(p::get_dashboard_url(
                ctx,
                id,
                call["path"].as_str().unwrap_or(""),
            ));
        }
        Some("get_edit_profile_url") => return finish(p::get_edit_profile_url(ctx, id)),
        Some("get_edit_user_link") => return finish(p::get_edit_user_link(ctx, id)),
        Some("get_edit_comment_link") => {
            return optn(p::get_edit_comment_link(
                ctx,
                id,
                call["context"].as_str().unwrap_or("display"),
            ));
        }
        Some("get_edit_term_link") => {
            return optn(p::get_edit_term_link(
                ctx,
                id,
                call["taxonomy"].as_str().unwrap_or(""),
            ));
        }
        Some("get_edit_tag_link") => {
            return optn(p::get_edit_tag_link(
                ctx,
                id,
                call["taxonomy"].as_str().unwrap_or("post_tag"),
            ));
        }
        _ => {}
    }
    let s = |name: &str| call[name].as_str().unwrap_or("").to_string();
    match call["fn"].as_str() {
        Some("get_permalink" | "get_the_permalink") => with_post(ctx, call, p::get_permalink),
        Some("get_page_link") => with_post(ctx, call, p::get_page_link),
        Some("_get_page_link") => with_post(ctx, call, p::_get_page_link),
        Some("get_attachment_link") => with_post(ctx, call, p::get_attachment_link),
        Some("get_post_comments_feed_link") => with_post(ctx, call, p::get_post_comments_feed_link),
        Some("get_year_link") => finish(p::get_year_link(ctx, &s("year"))),
        Some("get_month_link") => finish(p::get_month_link(
            ctx,
            &s("year"),
            call["month"].as_i64().unwrap_or(0),
        )),
        Some("get_day_link") => finish(p::get_day_link(
            ctx,
            &s("year"),
            call["month"].as_i64().unwrap_or(0),
            call["day"].as_i64().unwrap_or(0),
        )),
        Some("get_feed_link") => finish(p::get_feed_link(ctx, &s("feed"))),
        // empty( $query ) falls back to get_search_query(), which is empty outside a search.
        Some("get_search_link") => finish(p::get_search_link(ctx, &search_arg(&s("query")))),
        Some("get_search_feed_link") => finish(p::get_search_feed_link_for(
            ctx,
            &search_arg(&s("query")),
            &feed_arg(&s("feed")),
        )),
        Some("get_search_comments_feed_link") => finish(p::get_search_comments_feed_link(
            ctx,
            &search_arg(&s("query")),
            &feed_arg(&s("feed")),
        )),
        Some("get_category_feed_link") => opt(p::get_category_feed_link(
            ctx,
            call["id"].as_i64().unwrap_or(0),
        )),
        Some("get_tag_feed_link") => {
            opt(p::get_tag_feed_link(ctx, call["id"].as_i64().unwrap_or(0)))
        }
        Some("get_post_type_archive_link") => {
            opt(p::get_post_type_archive_link(ctx, &s("post_type")))
        }
        Some("get_post_type_archive_feed_link") => opt(p::get_post_type_archive_feed_link(
            ctx,
            &s("post_type"),
            &feed_arg(&s("feed")),
        )),
        Some("get_preview_post_link") => with_post(ctx, call, p::get_preview_post_link),
        Some("get_author_feed_link") => finish(p::get_author_feed_link(
            ctx,
            call["id"].as_i64().unwrap_or(0),
        )),
        Some("get_term_feed_link") => {
            match p::term_row(ctx, call["id"].as_i64().unwrap_or(0), &s("taxonomy")) {
                Ok(Some(term)) => finish(p::get_term_feed_link(ctx, &term)),
                Ok(None) => json!(false),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        Some("user_trailingslashit") => finish(p::user_trailingslashit(
            ctx,
            s("url").into_bytes(),
            &s("type"),
        )),
        Some(
            name @ ("set_url_scheme" | "site_url" | "get_site_url" | "network_site_url"
            | "home_url" | "get_home_url" | "network_home_url" | "admin_url"
            | "get_admin_url" | "network_admin_url" | "user_admin_url" | "self_admin_url"
            | "includes_url" | "content_url"),
        ) => site_url_call(ctx, name, call),
        Some("wp_force_plain_post_permalink") => {
            match p::post_row(ctx, call["id"].as_i64().unwrap_or(0)) {
                Ok(Some(post)) => p::force_plain(ctx, &post)
                    .map(|plain| json!(plain))
                    .unwrap_or_else(|e| json!({"error": e.to_string()})),
                // A missing post is forced plain.
                Ok(None) => json!(true),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        Some(
            name @ ("get_privacy_policy_url"
            | "get_the_privacy_policy_link"
            | "the_privacy_policy_link"),
        ) => privacy_call(ctx, name, call),
        other => json!({"error": format!("unknown fn {other:?}")}),
    }
}

/// Run each program: apply its `permalink_structure`, replay the calls, then
/// restore the stored option.
pub fn run(ctx: &mut Ctx, programs: &[Json]) -> Json {
    let original = wprs_options::get(ctx, "permalink_structure", None).unwrap_or(Value::Null);
    let privacy = wprs_options::get(ctx, "wp_page_for_privacy_policy", None).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for program in programs {
        let structure = program["permalink_structure"].as_str().unwrap_or("");
        let _ = wprs_options::update(
            ctx,
            "permalink_structure",
            Value::String(structure.as_bytes().to_vec()),
            &Value::Null,
        );
        let calls = program["calls"].as_array().cloned().unwrap_or_default();
        out.push(Json::Array(calls.iter().map(|c| call(ctx, c)).collect()));
    }
    let _ = wprs_options::update(ctx, "permalink_structure", original, &Value::Null);
    let _ = wprs_options::update(ctx, "wp_page_for_privacy_policy", privacy, &Value::Null);
    Json::Array(out)
}
