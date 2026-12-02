//! Differential check for Slice 46 (`theme:tags-core-classes-batch11`):
//! - `wp-includes/admin-bar.php` (18 menu-builder functions)
//! - `wp-includes/fonts.php` (9 remaining functions)
//! - `wp-includes/pluggable.php` (14 remaining functions)
//! - `wp-includes/blocks.php` (10 remaining functions)

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use wprs_auth::pluggable::hash_password;
use wprs_auth::pluggable_compat::{
    auth_redirect, is_user_logged_in, sanitize_utf8_in_redirect, wp_authenticate,
    wp_clear_auth_cookie, wp_get_current_user, wp_logout, wp_password_needs_rehash, wp_redirect,
    wp_safe_redirect, wp_sanitize_redirect, wp_set_auth_cookie, wp_set_current_user,
    wp_set_password,
};
use wprs_blocks::blocks_compat::{
    apply_block_content_filters, apply_block_hooks_to_content_from_post_object,
    build_auto_register_blocks_script, get_block_asset_url,
    insert_hooked_blocks_into_rest_response, register_block_script_handle,
    register_block_script_module_id, register_block_style_handle,
    register_block_types_from_metadata_collection, update_ignored_hooked_blocks_postmeta,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;
use wprs_theme::admin_bar_menus::{
    wp_admin_bar_add_secondary_groups, wp_admin_bar_appearance_menu,
    wp_admin_bar_command_palette_menu, wp_admin_bar_comments_menu, wp_admin_bar_customize_menu,
    wp_admin_bar_edit_menu, wp_admin_bar_edit_site_menu, wp_admin_bar_my_account_item,
    wp_admin_bar_my_account_menu, wp_admin_bar_my_sites_menu, wp_admin_bar_new_content_menu,
    wp_admin_bar_recovery_mode_menu, wp_admin_bar_search_menu, wp_admin_bar_shortlink_menu,
    wp_admin_bar_sidebar_toggle, wp_admin_bar_site_menu, wp_admin_bar_updates_menu,
    wp_admin_bar_wp_menu,
};
use wprs_theme::class_wp_admin_bar::WpAdminBar;
use wprs_theme::fonts_api::{
    FontCollectionRegistry, after_delete_font_family_targets, before_delete_font_face_paths,
    filter_font_directory, get_style_variation_fonts, wp_font_dir, wp_get_font_dir,
};

fn hook_cb<F>(f: F, accepted_args: i64) -> Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "admin_bar_menus" => run_admin_bar_menus(ctx),
        "fonts_api" => run_fonts_api(ctx),
        "pluggable_compat" => Ok(run_pluggable_compat(ctx)),
        "blocks_compat" => run_blocks_compat(ctx),
        other => Err(format!("unknown core_classes_batch11 op: {other}")),
    }
}

fn node_ids(bar: &WpAdminBar) -> Vec<String> {
    let mut ids: Vec<String> = bar
        .get_nodes()
        .unwrap_or_default()
        .into_iter()
        .map(|n| n.id)
        .collect();
    ids.sort();
    ids
}

fn run_admin_bar_menus(ctx: &mut Ctx) -> Result<Json, String> {
    let home = match wprs_options::get(ctx, "home", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let site = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => home.clone(),
    };
    let admin_base = format!("{}/wp-admin/", site.trim_end_matches('/'));
    let home_slash = format!("{}/", home.trim_end_matches('/'));

    // 1. Logged-out toolbar menu builders
    let mut bar_out = WpAdminBar::new();
    wp_admin_bar_add_secondary_groups(ctx, &mut bar_out);
    wp_admin_bar_wp_menu(ctx, &mut bar_out, None, None);
    wp_admin_bar_sidebar_toggle(ctx, &mut bar_out, false);
    wp_admin_bar_my_account_item(ctx, &mut bar_out, 0, "", None, "");
    wp_admin_bar_my_account_menu(ctx, &mut bar_out, 0, "", "", None, "", "");
    wp_admin_bar_site_menu(
        ctx,
        &mut bar_out,
        false,
        false,
        false,
        false,
        "",
        &home_slash,
        &admin_base,
    );
    wp_admin_bar_my_sites_menu(&mut bar_out, false, false);
    wp_admin_bar_search_menu(ctx, &mut bar_out, false, &home_slash);
    wp_admin_bar_recovery_mode_menu(ctx, &mut bar_out, false, "");
    wp_admin_bar_command_palette_menu(ctx, &mut bar_out, false, false, "");
    let ids_out = node_ids(&bar_out);
    let search_parent = bar_out.get_node("search").and_then(|n| n.parent.clone());

    // 2. Logged-in admin menu builders (front-end, queried object = post 5)
    let mut bar_in = WpAdminBar::new();
    wp_admin_bar_add_secondary_groups(ctx, &mut bar_in);
    let about_url = format!("{admin_base}about.php");
    let contrib_url = format!("{admin_base}contribute.php");
    wp_admin_bar_wp_menu(ctx, &mut bar_in, Some(&about_url), Some(&contrib_url));
    wp_admin_bar_sidebar_toggle(ctx, &mut bar_in, false);
    let profile_url = format!("{admin_base}profile.php");
    wp_admin_bar_my_account_item(ctx, &mut bar_in, 1, "admin", Some(&profile_url), "");
    wp_admin_bar_my_account_menu(
        ctx,
        &mut bar_in,
        1,
        "admin",
        "admin",
        Some(&profile_url),
        "",
        &format!("{}/wp-login.php?action=logout", site.trim_end_matches('/')),
    );
    wp_admin_bar_site_menu(
        ctx,
        &mut bar_in,
        true,
        false,
        true,
        true,
        "Test",
        &home_slash,
        &admin_base,
    );
    wp_admin_bar_appearance_menu(
        ctx,
        &mut bar_in,
        true,
        true,
        false,
        false,
        false,
        false,
        &admin_base,
    );
    wp_admin_bar_edit_site_menu(
        ctx,
        &mut bar_in,
        true,
        true,
        false,
        &format!("{admin_base}site-editor.php"),
    );
    wp_admin_bar_customize_menu(ctx, &mut bar_in, true, false, true, false, "");
    wp_admin_bar_shortlink_menu(ctx, &mut bar_in, &format!("{home_slash}?p=5"));
    wp_admin_bar_edit_menu(
        ctx,
        &mut bar_in,
        "edit",
        "Edit Post",
        &format!("{admin_base}post.php?post=5&action=edit"),
    );
    wp_admin_bar_new_content_menu(
        ctx,
        &mut bar_in,
        &[
            ("post-new.php", "Post", "new-post"),
            ("media-new.php", "Media", "new-media"),
            ("post-new.php?post_type=page", "Page", "new-page"),
            ("user-new.php", "User", "new-user"),
        ],
        &admin_base,
    );
    wp_admin_bar_comments_menu(
        ctx,
        &mut bar_in,
        true,
        0,
        &format!("{admin_base}edit-comments.php"),
    );
    wp_admin_bar_updates_menu(ctx, &mut bar_in, 0, &format!("{admin_base}update-core.php"));
    wp_admin_bar_updates_menu(ctx, &mut bar_in, 2, &format!("{admin_base}update-core.php"));
    wp_admin_bar_recovery_mode_menu(ctx, &mut bar_in, false, "");

    // 3. Admin screen toolbar items (sidebar toggle + command palette)
    let mut bar_admin = WpAdminBar::new();
    wp_admin_bar_sidebar_toggle(ctx, &mut bar_admin, true);
    wp_admin_bar_command_palette_menu(ctx, &mut bar_admin, true, true, "Mozilla/5.0 (Macintosh)");

    let ids_in = node_ids(&bar_in);
    let ids_admin = node_ids(&bar_admin);
    let cp_has_mac = bar_admin
        .get_node("command-palette")
        .and_then(|n| n.title)
        .is_some_and(|t| t.contains("⌘K"));
    let updates_has_2 = bar_in
        .get_node("updates")
        .and_then(|n| n.title)
        .is_some_and(|t| t.contains("2 updates available"));

    Ok(json!({
        "ids_out": ids_out,
        "search_parent": search_parent,
        "ids_in": ids_in,
        "ids_admin": ids_admin,
        "cp_has_mac": cp_has_mac,
        "updates_has_2": updates_has_2,
        "wp_logo_about_href": bar_in.get_node("about").and_then(|n| n.href.clone()),
    }))
}

fn run_fonts_api(ctx: &mut Ctx) -> Result<Json, String> {
    let base_dir = "/tmp/wprs_uploads";
    let base_url = "http://127.0.0.1:8081/wp-content/uploads";
    let fd = wp_font_dir(ctx, base_dir, base_url, false);
    let gfd = wp_get_font_dir(ctx, base_dir, base_url);
    let filtered_direct = filter_font_directory(ctx, base_dir, base_url);

    // Filter hook on font_dir
    ctx.hooks().add(
        "font_dir",
        "wprs_b11_fd",
        20,
        hook_cb(
            |_ctx, a| {
                if let Some(Value::Array(arr)) = a.first() {
                    let mut cloned = arr.clone();
                    cloned.insert(
                        wprs_php::Key::from_bytes(b"subdir".to_vec()),
                        Value::String(b"/custom".to_vec()),
                    );
                    return Value::Array(cloned);
                }
                a.first().cloned().unwrap_or(Value::Null)
            },
            1,
        ),
    );
    let fd_filtered = wp_get_font_dir(ctx, base_dir, base_url);
    ctx.hooks().remove("font_dir", "wprs_b11_fd", 20);

    // Font collection registry
    let mut reg = FontCollectionRegistry::new();
    reg.register_default_font_collections();
    let has_google = reg
        .get("google-fonts")
        .is_some_and(|c| c.slug == "google-fonts");
    let reg_custom_ok = reg
        .register_font_collection(
            "wprs-b11-col",
            "Test Col",
            "Desc",
            vec![
                ("Sans Serif".to_string(), "sans-serif".to_string()),
                ("Serif".to_string(), "serif".to_string()),
            ],
        )
        .is_ok();
    let custom_cat_slugs: Vec<String> = reg
        .get("wprs-b11-col")
        .map(|c| c.categories.iter().map(|(_, slug)| slug.clone()).collect())
        .unwrap_or_default();
    let unreg_custom_ok = reg.unregister_font_collection("wprs-b11-col");
    let unreg_missing = reg.unregister_font_collection("wprs-b11-col");

    // Style variation fonts (resolves without error)
    let sv_fonts = get_style_variation_fonts(ctx).map_err(|e| format!("{e:?}"))?;
    let sv_ok = matches!(sv_fonts, Value::Array(_));

    // Deletion helpers
    let del_fam_wrong = after_delete_font_family_targets("post", &[10, 11]);
    let del_fam_match = after_delete_font_family_targets("wp_font_family", &[10, 11]);
    let del_face_wrong = before_delete_font_face_paths("post", &fd.basedir, &["a.woff2"]);
    let del_face_match = before_delete_font_face_paths("wp_font_face", &fd.basedir, &["a.woff2"]);

    Ok(json!({
        "fd_same": fd == gfd && fd == filtered_direct,
        "fd_ends_fonts": fd.basedir.ends_with("/fonts") && fd.baseurl.ends_with("/fonts"),
        "fd_subdir": fd.subdir,
        "fd_error": fd.error,
        "fd_filtered_subdir": fd_filtered.subdir,
        "has_google": has_google,
        "custom_cats": custom_cat_slugs,
        "reg_ops": [reg_custom_ok, unreg_custom_ok, unreg_missing],
        "sv_ok": sv_ok,
        "del_helpers": [
            del_fam_wrong.is_empty(),
            del_fam_match.len(),
            del_face_wrong.is_empty(),
            del_face_match[0].ends_with("/fonts/a.woff2"),
        ],
    }))
}

fn run_pluggable_compat(ctx: &mut Ctx) -> Json {
    // 1. Redirect sanitization + _wp_sanitize_utf8_in_redirect
    let utf8_enc = String::from_utf8_lossy(&sanitize_utf8_in_redirect("é".as_bytes())).into_owned();
    let san1 = wp_sanitize_redirect("http://example.com/hello world/café?a=1%0d%0aSet-Cookie:x");
    let san2 = wp_sanitize_redirect("http://example.com/<script>alert(1)</script>");

    // 2. wp_redirect & wp_safe_redirect (with filter)
    let redir_ok = wp_redirect(ctx, "http://127.0.0.1:8081/ok", 301, Some("WordPress"))
        .ok()
        .flatten();
    let redir_empty = wp_redirect(ctx, "", 302, Some("WordPress")).ok().flatten();
    let redir_bad_status =
        wp_redirect(ctx, "http://127.0.0.1:8081/x", 200, Some("WordPress")).is_err();
    let safe_local = wp_safe_redirect(
        ctx,
        "/local-page",
        302,
        Some("WordPress"),
        "http://127.0.0.1:8081/wp-admin/",
        "127.0.0.1",
    )
    .ok()
    .flatten()
    .map(|r| r.location);
    let safe_evil = wp_safe_redirect(
        ctx,
        "http://evil.example.org/phish",
        302,
        Some("WordPress"),
        "http://127.0.0.1:8081/wp-admin/",
        "127.0.0.1",
    )
    .ok()
    .flatten()
    .map(|r| r.location);

    // 3. wp_password_needs_rehash
    let fresh_hash =
        String::from_utf8_lossy(&hash_password(b"test_pw").unwrap_or_default()).into_owned();
    let rehash_fresh = wp_password_needs_rehash(ctx, &fresh_hash, "1", false);
    let rehash_unprefixed = wp_password_needs_rehash(ctx, &fresh_hash[3..], "1", false);
    let rehash_legacy =
        wp_password_needs_rehash(ctx, "$P$B123456789012345678901234567890", "1", false);

    // 4. Current user & auth lifecycle hooks
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    for hook in [
        "set_current_user",
        "wp_login_failed",
        "set_auth_cookie",
        "set_logged_in_cookie",
        "clear_auth_cookie",
        "wp_logout",
        "auth_redirect",
        "wp_set_password",
    ] {
        let ev = events.clone();
        let name = hook.to_string();
        ctx.hooks().add(
            hook,
            "wprs_b11_ev",
            20,
            hook_cb(
                move |_ctx, _a| {
                    ev.lock().unwrap().push(name.clone());
                    Value::Null
                },
                1,
            ),
        );
    }

    let mut cur_uid = 0u64;
    let logged_out = is_user_logged_in(cur_uid);
    let u_zero = wp_get_current_user(cur_uid);
    let _ = wp_set_current_user(ctx, &mut cur_uid, 1);
    let logged_in = is_user_logged_in(cur_uid);
    let u_one = wp_get_current_user(cur_uid);
    let auth_fail = wp_authenticate(ctx, "nobody_b11", "bad").is_err();
    wp_set_auth_cookie(ctx, 1, false, "tok1");
    wp_logout(ctx, &mut cur_uid);
    let logged_out_after = !is_user_logged_in(cur_uid);
    let auth_redir_out = auth_redirect(ctx, cur_uid, "http://127.0.0.1:8081/wp-login.php")
        .ok()
        .flatten()
        .is_some();
    let set_pw_ok = wp_set_password(ctx, "newpass", 1)
        .map(|h| h.starts_with("$wp$2y$"))
        .unwrap_or(false);
    wp_clear_auth_cookie(ctx);

    for hook in [
        "set_current_user",
        "wp_login_failed",
        "set_auth_cookie",
        "set_logged_in_cookie",
        "clear_auth_cookie",
        "wp_logout",
        "auth_redirect",
        "wp_set_password",
    ] {
        ctx.hooks().remove(hook, "wprs_b11_ev", 20);
    }

    json!({
        "utf8_enc": utf8_enc,
        "san": [san1, san2],
        "redir": [
            redir_ok.as_ref().map(|r| (&r.location, r.status, &r.x_redirect_by)),
            redir_empty.is_some(),
            redir_bad_status,
            safe_local,
            safe_evil,
        ],
        "rehash": [rehash_fresh, rehash_unprefixed, rehash_legacy],
        "auth_states": [logged_out, u_zero, logged_in, u_one, auth_fail, logged_out_after, auth_redir_out, set_pw_ok],
        "events": *events.lock().unwrap(),
    })
}

fn run_blocks_compat(ctx: &mut Ctx) -> Result<Json, String> {
    let site = match wprs_options::get(ctx, "siteurl", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let inc_url = format!("{}/wp-includes/", site.trim_end_matches('/'));
    let theme_uri = format!(
        "{}/wp-content/themes/twentytwentyfive",
        site.trim_end_matches('/')
    );
    let plugins_url = format!("{}/wp-content/plugins", site.trim_end_matches('/'));

    let url_empty = get_block_asset_url(
        "",
        "/wp/wp-includes",
        &inc_url,
        "/wp/themes/tt5",
        &theme_uri,
        None,
        None,
        "/wp/plugins",
        &plugins_url,
    );
    let url_inc = get_block_asset_url(
        "/wp/wp-includes/blocks/paragraph/style.css",
        "/wp/wp-includes",
        &inc_url,
        "/wp/themes/tt5",
        &theme_uri,
        None,
        None,
        "/wp/plugins",
        &plugins_url,
    );
    let url_theme = get_block_asset_url(
        "/wp/themes/tt5/blocks/hero/view.js",
        "/wp/wp-includes",
        &inc_url,
        "/wp/themes/tt5",
        &theme_uri,
        None,
        None,
        "/wp/plugins",
        &plugins_url,
    );

    let mut meta = Map::new();
    meta.insert("name".into(), Json::String("my-plugin/card".into()));
    meta.insert(
        "viewScriptModule".into(),
        Json::String("my-module-handle".into()),
    );
    meta.insert(
        "editorScript".into(),
        Json::String("my-script-handle".into()),
    );
    meta.insert("style".into(), Json::String("my-style-handle".into()));

    let mod_id = register_block_script_module_id(&meta, "viewScriptModule", 0);
    let mod_missing = register_block_script_module_id(&meta, "missingField", 0);
    let script_h = register_block_script_handle(&meta, "editorScript", 0);
    let style_h = register_block_style_handle(&meta, "style", 0, false, true);
    let style_core_skip = register_block_style_handle(&meta, "style", 0, true, false);

    let col_files =
        register_block_types_from_metadata_collection("/plugins/my/blocks", &["card", "hero"]);

    let hooked_classic =
        apply_block_hooks_to_content_from_post_object("<p>Classic</p>", "post", &[]);
    let hooked_blocks = apply_block_hooks_to_content_from_post_object(
        "<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->",
        "post",
        &[],
    );

    let meta_skip = update_ignored_hooked_blocks_postmeta(0, Some("post"), Some("x"), &[], &[]);
    let meta_merged = update_ignored_hooked_blocks_postmeta(
        5,
        Some("post"),
        Some("<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->"),
        &["plugin/old".to_string()],
        &["plugin/new".to_string(), "plugin/old".to_string()],
    );

    let rest_empty = insert_hooked_blocks_into_rest_response(None, "post");
    let rest_block = insert_hooked_blocks_into_rest_response(
        Some("<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->"),
        "post",
    );

    let mut seen = BTreeSet::new();
    let filtered =
        apply_block_content_filters("hello", Some(&mut seen), Some(42), |s| s.to_string());
    let seen_empty_after = seen.is_empty();

    let auto_reg_none = build_auto_register_blocks_script(&[("core/paragraph", false, true)]);
    let auto_reg_some = build_auto_register_blocks_script(&[
        ("core/paragraph", false, true),
        ("wprs-b11/auto", true, true),
        ("wprs-b11/nocb", true, false),
    ]);

    Ok(json!({
        "urls": [url_empty, url_inc, url_theme],
        "handles": [mod_id, mod_missing, script_h, style_h, style_core_skip],
        "col_files": col_files,
        "hooked": [hooked_classic, hooked_blocks],
        "meta": [meta_skip, meta_merged],
        "rest": [rest_empty, rest_block],
        "content_filters": [filtered, seen_empty_after],
        "auto_reg": [auto_reg_none, auto_reg_some],
    }))
}
