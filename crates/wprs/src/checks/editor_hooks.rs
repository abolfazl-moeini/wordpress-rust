//! Differential probes for all 11 `wp-includes/block-editor.php` hooks and
//! all 26 `wp-includes/class-wp-editor.php` hooks.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_php::{Key, PhpArray, Value};

fn hook_cb(
    f: impl Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
    accepted_args: i64,
) -> wprs_hooks::Callback<Ctx> {
    wprs_hooks::Callback {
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
        "block_editor_hooks" => block_editor_hooks(ctx),
        "wp_editor_full_hooks" => wp_editor_full_hooks(ctx),
        "wp_editor_teeny_hooks" => wp_editor_teeny_hooks(ctx),
        other => Err(format!("unknown editor_hooks op: {other}")),
    }
}

fn block_editor_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use crate::block_states_editor as bse;

    let mut post_props = PhpArray::new();
    post_props.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(1));
    let post_val = Value::Object {
        class: "WP_Post".into(),
        properties: post_props,
    };
    let mut ctx_props = PhpArray::new();
    ctx_props.insert(
        Key::from_bytes(b"name".to_vec()),
        Value::String(b"core/edit-post".to_vec()),
    );
    ctx_props.insert(Key::from_bytes(b"post".to_vec()), post_val.clone());
    let editor_ctx = Value::Object {
        class: "WP_Block_Editor_Context".into(),
        properties: ctx_props,
    };

    let trace: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let push_hook = |ctx: &mut Ctx, hook: &'static str, tag: &'static str, nargs: i64| {
        let t = Arc::clone(&trace);
        ctx.hooks.add(
            hook,
            tag,
            10,
            hook_cb(
                move |_, a| {
                    t.lock().unwrap().push(hook.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    };

    // 1. block_categories_all & block_categories
    push_hook(ctx, "block_categories_all", "be_1", 2);
    push_hook(ctx, "block_categories", "be_2", 2);
    let cats = bse::get_block_categories(ctx, editor_ctx.clone(), Some(post_val.clone()));
    ctx.hooks.remove("block_categories_all", "be_1", 10);
    ctx.hooks.remove("block_categories", "be_2", 10);

    // 2. allowed_block_types_all & allowed_block_types
    push_hook(ctx, "allowed_block_types_all", "be_3", 2);
    push_hook(ctx, "allowed_block_types", "be_4", 2);
    let allowed = bse::get_allowed_block_types(ctx, editor_ctx.clone(), Some(post_val.clone()));
    ctx.hooks.remove("allowed_block_types_all", "be_3", 10);
    ctx.hooks.remove("allowed_block_types", "be_4", 10);

    // 3. image_size_names_choose
    push_hook(ctx, "image_size_names_choose", "be_5", 1);
    let sizes = bse::get_default_image_size_names(ctx);
    ctx.hooks.remove("image_size_names_choose", "be_5", 10);

    // 4. widget_types_to_hide_from_legacy_widget_block
    push_hook(
        ctx,
        "widget_types_to_hide_from_legacy_widget_block",
        "be_6",
        1,
    );
    let legacy = bse::get_legacy_widget_block_editor_settings(ctx);
    ctx.hooks
        .remove("widget_types_to_hide_from_legacy_widget_block", "be_6", 10);

    // 5. enqueue_block_assets
    push_hook(ctx, "enqueue_block_assets", "be_7", 0);
    wprs_scripts::loader_functions::wp_common_block_enqueue_assets(ctx);
    ctx.hooks.remove("enqueue_block_assets", "be_7", 10);

    // 6. block_editor_settings_all & block_editor_settings
    push_hook(ctx, "block_editor_settings_all", "be_8", 2);
    push_hook(ctx, "block_editor_settings", "be_9", 2);
    let settings = bse::filter_block_editor_settings(
        ctx,
        Value::Array(PhpArray::new()),
        editor_ctx.clone(),
        Some(post_val.clone()),
    );
    ctx.hooks.remove("block_editor_settings_all", "be_8", 10);
    ctx.hooks.remove("block_editor_settings", "be_9", 10);

    // 7. block_editor_rest_api_preload_paths & block_editor_preload_paths
    push_hook(ctx, "block_editor_rest_api_preload_paths", "be_10", 2);
    push_hook(ctx, "block_editor_preload_paths", "be_11", 2);
    let paths = bse::filter_block_editor_preload_paths(
        ctx,
        Value::Array(PhpArray::new()),
        editor_ctx,
        Some(post_val),
    );
    ctx.hooks
        .remove("block_editor_rest_api_preload_paths", "be_10", 10);
    ctx.hooks.remove("block_editor_preload_paths", "be_11", 10);

    Ok(json!({
        "cats_nonempty": matches!(cats, Value::Array(ref a) if !a.is_empty()),
        "allowed_bool": allowed.to_bool(),
        "sizes_has_full": sizes.get(&Key::from_bytes(b"full".to_vec())).is_some(),
        "legacy_has_key": legacy.get(&Key::from_bytes(b"widgetTypesToHideFromLegacyWidgetBlock".to_vec())).is_some(),
        "settings_is_arr": matches!(settings, Value::Array(_)),
        "paths_is_arr": matches!(paths, Value::Array(_)),
        "trace": *trace.lock().unwrap(),
    }))
}

fn wp_editor_full_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use crate::editor as ec;

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let rec = |ctx: &mut Ctx, hook: &'static str, nargs: i64| {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "ed_full",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(hook.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                nargs,
            ),
        );
    };

    // External plugins must return non-empty so mce_external_languages runs
    let f_ep = Arc::clone(&fired);
    ctx.hooks.add(
        "mce_external_plugins",
        "ed_full",
        10,
        hook_cb(
            move |_, _| {
                f_ep.lock().unwrap().push("mce_external_plugins".into());
                let mut m = PhpArray::new();
                m.insert(
                    Key::from_bytes(b"wprs_ext".to_vec()),
                    Value::String(b"https://example.com/ext.js".to_vec()),
                );
                Value::Array(m)
            },
            2,
        ),
    );
    for (h, n) in [
        ("media_buttons", 1),
        ("the_editor", 1),
        ("the_editor_content", 2),
        ("richedit_pre", 1),
        ("quicktags_settings", 2),
        ("tiny_mce_plugins", 2),
        ("mce_external_languages", 2),
        ("disable_captions", 1),
        ("mce_css", 1),
        ("mce_buttons", 2),
        ("mce_buttons_2", 2),
        ("mce_buttons_3", 2),
        ("mce_buttons_4", 2),
        ("tiny_mce_before_init", 2),
        ("wp_enqueue_editor", 1),
        ("print_default_editor_scripts", 0),
        ("before_wp_tiny_mce", 1),
        ("wp_tiny_mce_init", 1),
        ("after_wp_tiny_mce", 1),
        ("wp_link_query_args", 1),
        ("wp_link_query", 2),
    ] {
        rec(ctx, h, n);
    }

    let _ = ec::editor_render_hooks(ctx, "wprs_ed_full", "Hello", "tinymce", true);
    let _ = ec::editor_settings_hooks(ctx, "wprs_ed_full", false);
    ec::enqueue_editor_action(ctx, true, true);
    let mut ed_state = ec::EditorState::default();
    let mut ps = crate::tinymce_scripts::PrintState::default();
    let penv = crate::tinymce_scripts::PrintEnv {
        user_can_richedit: true,
        is_rtl: false,
        user_locale: "en_US",
        script_debug: false,
        nonce: "n",
        tinymce_version: "49110",
        bloginfo_language: "en-US",
        wp_version: "7.1.4",
    };
    let _ = crate::tinymce_scripts::print_default_editor_scripts(
        ctx,
        &mut ed_state,
        &mut ps,
        &penv,
        |p| format!("http://example.com/wp-includes/{p}"),
        Vec::new,
    );
    ec::editor_js_hooks(ctx, Value::Array(PhpArray::new()));
    let mut lq = PhpArray::new();
    lq.insert(
        Key::from_bytes(b"s".to_vec()),
        Value::String(b"Hello".to_vec()),
    );
    let _ = ec::wp_link_query_hooks(ctx, lq, PhpArray::new());

    for h in [
        "mce_external_plugins",
        "media_buttons",
        "the_editor",
        "the_editor_content",
        "richedit_pre",
        "quicktags_settings",
        "tiny_mce_plugins",
        "mce_external_languages",
        "disable_captions",
        "mce_css",
        "mce_buttons",
        "mce_buttons_2",
        "mce_buttons_3",
        "mce_buttons_4",
        "tiny_mce_before_init",
        "wp_enqueue_editor",
        "print_default_editor_scripts",
        "before_wp_tiny_mce",
        "wp_tiny_mce_init",
        "after_wp_tiny_mce",
        "wp_link_query_args",
        "wp_link_query",
    ] {
        ctx.hooks.remove(h, "ed_full", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({ "fired": uniq }))
}

fn wp_editor_teeny_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use crate::editor as ec;

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    for (h, n) in [
        ("htmledit_pre", 1),
        ("teeny_mce_plugins", 2),
        ("teeny_mce_buttons", 2),
        ("teeny_mce_before_init", 2),
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            h,
            "ed_teeny",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push(h.to_string());
                    a.first().cloned().unwrap_or(Value::Null)
                },
                n,
            ),
        );
    }

    let (_, content) = ec::editor_render_hooks(ctx, "wprs_ed_teeny", "Hi", "html", false);
    let _ = ec::editor_settings_hooks(ctx, "wprs_ed_teeny", true);

    for h in [
        "htmledit_pre",
        "teeny_mce_plugins",
        "teeny_mce_buttons",
        "teeny_mce_before_init",
    ] {
        ctx.hooks.remove(h, "ed_teeny", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    Ok(json!({
        "content": String::from_utf8_lossy(&content),
        "fired": uniq,
    }))
}
