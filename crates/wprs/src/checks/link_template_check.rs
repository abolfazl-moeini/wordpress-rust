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
        "get_theme_file_uri" => l::get_theme_file_uri(ctx, path),
        "get_parent_theme_file_uri" => l::get_parent_theme_file_uri(ctx, path),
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

/// The posts-page links: a main query with the call's `paged`, `max` and
/// single/singular flags, and `REQUEST_URI` set to the call's URI.
fn posts_links_call(ctx: &mut Ctx, name: &str, call: &Json) -> Json {
    use wprs_theme::posts_links as l;
    let mut main = wprs_query::wp_query::WpQuery::default();
    main.vars.insert(
        wprs_php::Key::from_bytes(b"paged".to_vec()),
        Value::Int(call["paged"].as_i64().unwrap_or(0)),
    );
    main.max_num_pages = call["max"].as_i64().unwrap_or(0);
    main.flags.is_single = call["single"].as_bool().unwrap_or(false);
    main.flags.is_singular = call["singular"].as_bool().unwrap_or(false);
    ctx.theme.main = Some(main);
    ctx.request_uri = call["uri"].as_str().unwrap_or("/").as_bytes().to_vec();
    let max = call["max_page"].as_i64().unwrap_or(0);
    let label = call["label"].as_str();
    let nav_args = wprs_theme::posts_links::PostsNavigationArgs {
        prev_text: call["prev_text"].as_str(),
        next_text: call["next_text"].as_str(),
        screen_reader_text: call["screen"].as_str(),
        aria_label: call["aria"].as_str(),
        class: call["class"].as_str(),
        mid_size: call["mid_size"].as_i64(),
        before_page_number: call["before"].as_str(),
        after_page_number: call["after"].as_str(),
    };
    let echoed = |ctx: &mut Ctx, r: Result<(), wprs_theme::ThemeError>| {
        let out = wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default();
        r.map(|()| out)
    };
    if name.ends_with("_link") && !name.starts_with("get_") || name.starts_with("the_posts_") {
        wprs_theme::classic::ob_start(ctx);
    }
    let r = match name {
        "get_next_posts_page_link" => l::get_next_posts_page_link(ctx, max),
        "get_previous_posts_page_link" => l::get_previous_posts_page_link(ctx),
        "next_posts" => l::next_posts(ctx, max).map(Some),
        "previous_posts" => l::previous_posts(ctx).map(Some),
        "get_next_posts_link" => l::get_next_posts_link(ctx, label, max),
        "get_previous_posts_link" => l::get_previous_posts_link(ctx, label),
        "next_posts_link" => {
            let r = l::next_posts_link(ctx, label, max);
            echoed(ctx, r).map(Some)
        }
        "previous_posts_link" => {
            let r = l::previous_posts_link(ctx, label);
            echoed(ctx, r).map(Some)
        }
        "get_the_posts_navigation" => l::get_the_posts_navigation(ctx, &nav_args).map(Some),
        "get_the_posts_pagination" => l::get_the_posts_pagination(ctx, &nav_args).map(Some),
        "the_posts_navigation" => {
            let r = l::the_posts_navigation(ctx, &nav_args);
            echoed(ctx, r).map(Some)
        }
        "the_posts_pagination" => {
            let r = l::the_posts_pagination(ctx, &nav_args);
            echoed(ctx, r).map(Some)
        }
        "get_posts_nav_link" => l::get_posts_nav_link(
            ctx,
            call["sep"].as_str(),
            call["prelabel"].as_str(),
            call["nxtlabel"].as_str(),
        )
        .map(Some),
        _ => {
            let r = l::posts_nav_link(
                ctx,
                call["sep"].as_str().unwrap_or(""),
                call["prelabel"].as_str().unwrap_or(""),
                call["nxtlabel"].as_str().unwrap_or(""),
            );
            echoed(ctx, r).map(Some)
        }
    };
    optn(r)
}

/// Adjacent-post functions with the global post `post` and a single main query.
fn adjacent_call(ctx: &mut Ctx, name: &str, call: &Json) -> Json {
    use wprs_theme::adjacent_posts as a;
    ctx.current_user = call["user"].as_u64().unwrap_or(0);
    let post = match p::post_row(ctx, call["post"].as_i64().unwrap_or(0)) {
        Ok(post) => post,
        Err(e) => return json!({"error": e.to_string()}),
    };
    let attachment = post
        .as_ref()
        .is_some_and(|r| wprs_feeds::content::field(r, "post_type") == b"attachment");
    let mut main = wprs_query::wp_query::WpQuery::default();
    main.flags.is_single = true;
    main.flags.is_singular = true;
    main.flags.is_attachment = attachment;
    ctx.theme.main = Some(main);
    ctx.feed.post = post;
    let s = |n: &str| call[n].as_str();
    let same = call["same"].as_bool().unwrap_or(false);
    let excluded = s("excluded").unwrap_or("");
    let taxonomy = s("taxonomy").unwrap_or("category");
    let post_json = |r: Result<Option<wprs_query::Row>, wprs_theme::ThemeError>| match r {
        Ok(Some(row)) => json!(wprs_query::wp_query::post_id(&row)),
        Ok(None) => Json::Null,
        Err(e) => json!({"error": e.to_string()}),
    };
    let bytes = |r: Result<Vec<u8>, wprs_theme::ThemeError>| match r {
        Ok(b) => text(b),
        Err(e) => json!({"error": e.to_string()}),
    };
    match name {
        "get_boundary_post" => match a::get_boundary_post(
            ctx,
            same,
            excluded,
            call["start"].as_bool().unwrap_or(true),
            taxonomy,
        ) {
            Ok(rows) => json!(
                rows.iter()
                    .map(wprs_query::wp_query::post_id)
                    .collect::<Vec<_>>()
            ),
            Err(e) => json!({"error": e.to_string()}),
        },
        "get_next_post" => post_json(a::get_next_post(ctx, same, excluded, taxonomy)),
        "get_previous_post" => post_json(a::get_previous_post(ctx, same, excluded, taxonomy)),
        "get_next_post_link" | "next_post_link" => bytes(a::get_next_post_link(
            ctx,
            s("format"),
            s("link"),
            same,
            excluded,
            taxonomy,
        )),
        "get_previous_post_link" | "previous_post_link" => bytes(a::get_previous_post_link(
            ctx,
            s("format"),
            s("link"),
            same,
            excluded,
            taxonomy,
        )),
        "get_adjacent_post_link" | "adjacent_post_link" => bytes(a::get_adjacent_post_link(
            ctx,
            s("format").unwrap_or("").as_bytes(),
            s("link").unwrap_or("").as_bytes(),
            same,
            excluded,
            call["previous"].as_bool().unwrap_or(true),
            taxonomy,
        )),
        "get_adjacent_post_rel_link" | "next_post_rel_link" | "prev_post_rel_link" => {
            let previous = match name {
                "next_post_rel_link" => false,
                "prev_post_rel_link" => true,
                _ => call["previous"].as_bool().unwrap_or(true),
            };
            match a::get_adjacent_post_rel_link(
                ctx,
                s("title").unwrap_or("%title"),
                same,
                excluded,
                previous,
                taxonomy,
            ) {
                Ok(Some(b)) => text(b),
                // The echoing wrappers print nothing for a missing link.
                Ok(None) if name == "get_adjacent_post_rel_link" => Json::Null,
                Ok(None) => json!(""),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        "adjacent_posts_rel_link" => bytes(a::adjacent_posts_rel_link(
            ctx,
            s("title").unwrap_or("%title"),
            same,
            excluded,
            taxonomy,
        )),
        "adjacent_posts_rel_link_wp_head" => bytes(a::adjacent_posts_rel_link_wp_head(ctx)),
        "_navigation_markup" => bytes(a::navigation_markup(
            ctx,
            s("links").unwrap_or("").as_bytes(),
            s("class").unwrap_or("posts-navigation"),
            s("screen").unwrap_or(""),
            s("aria").unwrap_or(""),
        )),
        _ => bytes(a::get_the_post_navigation(
            ctx,
            &a::NavigationArgs {
                prev_text: s("prev_text"),
                next_text: s("next_text"),
                in_same_term: same,
                excluded_terms: excluded,
                taxonomy: s("taxonomy"),
                screen_reader_text: s("screen"),
                aria_label: s("aria"),
                class: s("class"),
            },
        )),
    }
}

/// Echoing link helpers for the global post and for terms.
fn echo_call(ctx: &mut Ctx, name: &str, call: &Json) -> Json {
    use wprs_theme::{classic, link_echo as e};
    ctx.current_user = call["user"].as_u64().unwrap_or(0);
    let id = call["id"].as_i64().unwrap_or(0);
    let post = match p::post_row(ctx, call["post"].as_i64().unwrap_or(0)) {
        Ok(post) => post,
        Err(error) => return json!({"error": error.to_string()}),
    };
    if name == "get_delete_post_link" {
        return match post {
            None => Json::Null,
            Some(post) => match crate::link_template::get_delete_post_link(
                ctx,
                &post,
                call["force"].as_bool().unwrap_or(false),
            ) {
                Ok(Some(b)) => text(b),
                Ok(None) => Json::Null,
                Err(error) => json!({"error": error}),
            },
        };
    }
    if name == "edit_comment_link" {
        let comment = match wprs_query::cache::get_comment(ctx, id) {
            Ok(Some(comment)) => comment,
            Ok(None) => return Json::Null,
            Err(e) => return json!({"error": e.to_string()}),
        };
        let s = |n: &str| call[n].as_str().unwrap_or("");
        classic::ob_start(ctx);
        let r = classic::comment_template::edit_comment_link(
            ctx,
            &comment,
            if s("text").is_empty() {
                b"Edit This"
            } else {
                s("text").as_bytes()
            },
            s("before").as_bytes(),
            s("after").as_bytes(),
        );
        let out = classic::ob_get_clean(ctx).unwrap_or_default();
        return match r {
            Ok(()) => text(out),
            Err(error) => json!({"error": error.to_string()}),
        };
    }
    ctx.theme.main = Some(wprs_query::wp_query::WpQuery::default());
    ctx.feed.post = post;
    let s = |n: &str| call[n].as_str().unwrap_or("");
    classic::ob_start(ctx);
    let r = match name {
        "the_permalink" => classic::post::the_permalink(ctx),
        "permalink_anchor" => e::permalink_anchor(ctx, s("mode")),
        "the_shortlink" => e::the_shortlink(ctx, s("text"), s("before"), s("after")),
        "post_comments_feed_link" => e::post_comments_feed_link(ctx, s("text"), id, s("feed")),
        "the_feed_link" => e::the_feed_link(ctx, s("text"), s("feed")),
        "edit_term_link" => e::echo_edit_term_link(ctx, s("text"), s("before"), s("after"), id),
        "edit_tag_link" => e::edit_tag_link(ctx, s("text"), s("before"), s("after"), id),
        _ => classic::post::edit_post_link(
            ctx,
            if s("text").is_empty() {
                b"Edit This"
            } else {
                s("text").as_bytes()
            },
            s("before").as_bytes(),
            s("after").as_bytes(),
        ),
    };
    let out = classic::ob_get_clean(ctx).unwrap_or_default();
    match r {
        Ok(()) => text(out),
        Err(error) => json!({"error": error.to_string()}),
    }
}

/// wp_get_canonical_url() for the global post with an optional queried object.
fn canonical_call(ctx: &mut Ctx, call: &Json) -> Json {
    ctx.current_user = 0;
    let post = match p::post_row(ctx, call["post"].as_i64().unwrap_or(0)) {
        Ok(Some(post)) => post,
        Ok(None) => return Json::Null,
        Err(e) => return json!({"error": e.to_string()}),
    };
    let mut main = wprs_query::wp_query::WpQuery::default();
    for name in ["page", "cpage"] {
        main.vars.insert(
            wprs_php::Key::from_bytes(name.as_bytes().to_vec()),
            Value::Int(call[name].as_i64().unwrap_or(0)),
        );
    }
    if call["queried"].as_bool().unwrap_or(false) {
        main.queried_post = Some(post.clone());
        main.queried_object_id = Some(wprs_query::wp_query::post_id(&post));
    }
    ctx.theme.main = Some(main);
    ctx.feed.post = Some(post.clone());
    match wprs_theme::link_echo::wp_get_canonical_url(ctx, &post) {
        Ok(Some(b)) => text(b),
        Ok(None) => json!(false),
        Err(e) => json!({"error": e.to_string()}),
    }
}

const ECHO_FNS: &[&str] = &[
    "the_permalink",
    "permalink_anchor",
    "the_shortlink",
    "post_comments_feed_link",
    "the_feed_link",
    "edit_term_link",
    "edit_tag_link",
    "edit_post_link",
    "get_delete_post_link",
    "edit_comment_link",
];

const ADJACENT_FNS: &[&str] = &[
    "get_boundary_post",
    "get_next_post",
    "get_previous_post",
    "get_next_post_link",
    "next_post_link",
    "get_previous_post_link",
    "previous_post_link",
    "get_adjacent_post_link",
    "adjacent_post_link",
    "get_adjacent_post_rel_link",
    "next_post_rel_link",
    "prev_post_rel_link",
    "adjacent_posts_rel_link",
    "adjacent_posts_rel_link_wp_head",
    "_navigation_markup",
    "get_the_post_navigation",
    "the_post_navigation",
];

fn call(ctx: &mut Ctx, call: &Json) -> Json {
    if call["fn"].as_str() == Some("wp_get_canonical_url") {
        return canonical_call(ctx, call);
    }
    if let Some(name) = call["fn"].as_str().filter(|n| ECHO_FNS.contains(n)) {
        return echo_call(ctx, name, call);
    }
    if let Some(name) = call["fn"].as_str().filter(|n| ADJACENT_FNS.contains(n)) {
        return adjacent_call(ctx, name, call);
    }
    if let Some(
        name @ ("get_next_posts_page_link"
        | "get_previous_posts_page_link"
        | "next_posts"
        | "previous_posts"
        | "get_next_posts_link"
        | "get_previous_posts_link"
        | "next_posts_link"
        | "previous_posts_link"
        | "get_posts_nav_link"
        | "posts_nav_link"
        | "get_the_posts_navigation"
        | "get_the_posts_pagination"
        | "the_posts_navigation"
        | "the_posts_pagination"),
    ) = call["fn"].as_str()
    {
        return posts_links_call(ctx, name, call);
    }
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
        Some("get_post_permalink") => with_post(ctx, call, p::get_post_permalink),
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
        Some("get_preview_post_link_with") => {
            let args = call["query_args"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.as_bytes().to_vec(), Value::from_json(value.clone())))
                .collect::<Vec<_>>();
            match p::post_row(ctx, id) {
                Ok(Some(post)) => finish(p::get_preview_post_link_with(
                    ctx,
                    &post,
                    &args,
                    s("preview_link").as_bytes(),
                )),
                Ok(None) => Json::Null,
                Err(error) => json!({"error": error.to_string()}),
            }
        }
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
            name @ ("set_url_scheme"
            | "site_url"
            | "get_site_url"
            | "network_site_url"
            | "home_url"
            | "get_home_url"
            | "network_home_url"
            | "admin_url"
            | "get_admin_url"
            | "network_admin_url"
            | "user_admin_url"
            | "self_admin_url"
            | "includes_url"
            | "content_url"
            | "get_theme_file_uri"
            | "get_parent_theme_file_uri"),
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
