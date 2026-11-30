//! `wp-admin/includes/update.php` local update API and hooks.
//!
//! Ported from pinned WordPress 7.1.4 (offline/local DB/transient/HTML logic;
//! external wordpress.org HTTP calls are not performed).

use crate::upgrade_helpers::{__get_option, UpgradeDbContext};
use wprs_formatting::slug::sanitize_title_with_dashes;
use wprs_hooks::apply_filters;
use wprs_model::ModelError;
use wprs_options::site_transients;
use wprs_php::{Key, PhpArray, Value};

/// Pinned WordPress 7.1.4 `wp-includes/version.php::$wp_version`.
pub const WP_VERSION: &str = "7.1.4";

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn obj_props(val: &Value) -> Option<&PhpArray> {
    match val {
        Value::Object { properties, .. } => Some(properties),
        Value::Array(arr) => match arr.get(&key("__php_properties")) {
            Some(Value::Array(props)) => Some(props),
            _ => None,
        },
        _ => None,
    }
}

fn obj_prop<'a>(val: &'a Value, name: &str) -> Option<&'a Value> {
    obj_props(val).and_then(|props| props.get(&key(name)))
}

fn prop_str(val: &Value, name: &str) -> String {
    obj_prop(val, name)
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default()
}

fn version_compare_parts(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    let len = va.len().max(vb.len());
    for i in 0..len {
        let pa = va.get(i).copied().unwrap_or(0);
        let pb = vb.get(i).copied().unwrap_or(0);
        if pa != pb {
            return pa.cmp(&pb);
        }
    }
    std::cmp::Ordering::Equal
}

fn admin_url_path<C: UpgradeDbContext>(ctx: &mut C, path: &str) -> Result<String, ModelError> {
    let siteurl = __get_option(ctx, "siteurl")?;
    let base = String::from_utf8_lossy(&siteurl.to_string_bytes()).into_owned();
    let trimmed = base.trim_end_matches('/');
    Ok(format!("{trimmed}/wp-admin/{path}"))
}

fn wp_admin_notice_html(
    msg: &str,
    notice_type: &str,
    additional_classes: &[&str],
    paragraph_wrap: bool,
) -> String {
    let mut classes = String::from("notice");
    if !notice_type.is_empty() {
        classes.push_str(" notice-");
        classes.push_str(notice_type);
    }
    for cls in additional_classes {
        classes.push(' ');
        classes.push_str(cls);
    }
    if paragraph_wrap {
        format!("<div class=\"{classes}\"><p>{msg}</p></div>")
    } else {
        format!("<div class=\"{classes}\">{msg}</div>")
    }
}

/// `wp-admin/includes/update.php::get_core_updates()`.
pub fn get_core_updates<C: UpgradeDbContext>(
    ctx: &mut C,
    options: &PhpArray,
) -> Result<Value, ModelError> {
    let available = options
        .get(&key("available"))
        .map(Value::to_bool)
        .unwrap_or(true);
    let want_dismissed = options
        .get(&key("dismissed"))
        .map(Value::to_bool)
        .unwrap_or(false);

    let dismissed = match wprs_options::get(ctx, "dismissed_update_core", None)? {
        Value::Array(arr) => arr,
        _ => PhpArray::new(),
    };

    let from_api = site_transients::get(ctx, "update_core")?;
    let Some(Value::Array(updates)) = obj_prop(&from_api, "updates") else {
        return Ok(Value::Bool(false));
    };

    let mut result = PhpArray::new();
    let mut next_idx = 0i64;
    for (_, update) in updates.iter() {
        let Some(properties) = obj_props(update) else {
            continue;
        };
        let class = match update {
            Value::Object { class, .. } => class.clone(),
            _ => "stdClass".into(),
        };
        let response = prop_str(update, "response");
        if response == "autoupdate" {
            continue;
        }
        let current = prop_str(update, "current");
        let locale = prop_str(update, "locale");
        let dkey = key(&format!("{current}|{locale}"));
        let mut props = properties.clone();
        if dismissed.get(&dkey).is_some() {
            if want_dismissed {
                props.insert(key("dismissed"), Value::Bool(true));
                result.insert(
                    Key::Int(next_idx),
                    Value::Object {
                        class,
                        properties: props,
                    },
                );
                next_idx += 1;
            }
        } else if available {
            props.insert(key("dismissed"), Value::Bool(false));
            result.insert(
                Key::Int(next_idx),
                Value::Object {
                    class,
                    properties: props,
                },
            );
            next_idx += 1;
        }
    }
    Ok(Value::Array(result))
}

/// `wp-admin/includes/update.php::get_preferred_from_update_core()`.
pub fn get_preferred_from_update_core<C: UpgradeDbContext>(
    ctx: &mut C,
) -> Result<Value, ModelError> {
    let updates = get_core_updates(ctx, &PhpArray::new())?;
    let Value::Array(arr) = updates else {
        return Ok(Value::Bool(false));
    };
    if arr.is_empty() {
        let mut props = PhpArray::new();
        props.insert(key("response"), Value::String(b"latest".to_vec()));
        return Ok(Value::Object {
            class: "stdClass".into(),
            properties: props,
        });
    }
    Ok(arr.get(&Key::Int(0)).cloned().unwrap_or(Value::Null))
}

/// `wp-admin/includes/update.php::dismiss_core_update()`.
pub fn dismiss_core_update<C: UpgradeDbContext>(
    ctx: &mut C,
    update: &Value,
) -> Result<bool, ModelError> {
    let mut dismissed = match wprs_options::get(ctx, "dismissed_update_core", None)? {
        Value::Array(arr) => arr,
        _ => PhpArray::new(),
    };
    let current = prop_str(update, "current");
    let locale = prop_str(update, "locale");
    dismissed.insert(key(&format!("{current}|{locale}")), Value::Bool(true));
    Ok(wprs_options::update(
        ctx,
        "dismissed_update_core",
        Value::Array(dismissed),
        &Value::Null,
    )?)
}

/// `wp-admin/includes/update.php::undismiss_core_update()`.
pub fn undismiss_core_update<C: UpgradeDbContext>(
    ctx: &mut C,
    version: &str,
    locale: &str,
) -> Result<bool, ModelError> {
    let Value::Array(mut dismissed) = wprs_options::get(ctx, "dismissed_update_core", None)? else {
        return Ok(false);
    };
    let k = key(&format!("{version}|{locale}"));
    if dismissed.get(&k).is_none() {
        return Ok(false);
    }
    dismissed.remove(&k);
    Ok(wprs_options::update(
        ctx,
        "dismissed_update_core",
        Value::Array(dismissed),
        &Value::Null,
    )?)
}

/// `wp-admin/includes/update.php::find_core_update()`.
pub fn find_core_update<C: UpgradeDbContext>(
    ctx: &mut C,
    version: &str,
    locale: &str,
) -> Result<Value, ModelError> {
    let from_api = site_transients::get(ctx, "update_core")?;
    let Some(Value::Array(updates)) = obj_prop(&from_api, "updates") else {
        return Ok(Value::Bool(false));
    };
    for (_, update) in updates.iter() {
        if prop_str(update, "current") == version && prop_str(update, "locale") == locale {
            if let Some(props) = obj_props(update) {
                return Ok(Value::Object {
                    class: "stdClass".into(),
                    properties: props.clone(),
                });
            }
            return Ok(update.clone());
        }
    }
    Ok(Value::Bool(false))
}

/// `wp-admin/includes/update.php::core_update_footer()`.
pub fn core_update_footer<C: UpgradeDbContext>(ctx: &mut C) -> Result<String, ModelError> {
    if !ctx.upgrade_current_user_can("update_core") {
        return Ok(format!("Version {WP_VERSION}"));
    }
    let cur = get_preferred_from_update_core(ctx)?;
    let response = prop_str(&cur, "response");
    let current = prop_str(&cur, "current");
    if response == "upgrade" {
        let url = admin_url_path(ctx, "update-core.php")?;
        return Ok(format!(
            "<strong><a href=\"{url}\">Get Version {current}</a></strong>"
        ));
    }
    Ok(format!("Version {WP_VERSION}"))
}

/// `wp-admin/includes/update.php::update_nag()`.
/// Returns `Ok((ret_val, html_output))` matching PHP's return (`null`/`false`) and echoed HTML.
pub fn update_nag<C: UpgradeDbContext>(
    ctx: &mut C,
    pagenow: &str,
) -> Result<(Value, String), ModelError> {
    if pagenow == "update-core.php" {
        return Ok((Value::Null, String::new()));
    }
    let cur = get_preferred_from_update_core(ctx)?;
    if prop_str(&cur, "response") != "upgrade" {
        return Ok((Value::Bool(false), String::new()));
    }
    let current = prop_str(&cur, "current");
    let slug_bytes = sanitize_title_with_dashes::<()>(current.as_bytes(), true)
        .unwrap_or_else(|_| current.as_bytes().to_vec());
    let slug = String::from_utf8_lossy(&slug_bytes);
    let version_url =
        format!("https://wordpress.org/documentation/wordpress-version/version-{slug}/");
    let msg = if ctx.upgrade_current_user_can("update_core") {
        let update_url = admin_url_path(ctx, "update-core.php")?;
        format!(
            "<a href=\"{version_url}\">WordPress {current}</a> is available! <a href=\"{update_url}\" aria-label=\"Please update WordPress now\">Please update now</a>."
        )
    } else {
        format!(
            "<a href=\"{version_url}\">WordPress {current}</a> is available! Please notify the site administrator."
        )
    };
    let html = wp_admin_notice_html(&msg, "warning", &["update-nag", "inline"], false);
    Ok((Value::Null, html))
}

/// `wp-admin/includes/update.php::update_right_now_message()`.
pub fn update_right_now_message<C: UpgradeDbContext>(
    ctx: &mut C,
    theme_name: &str,
) -> Result<String, ModelError> {
    let theme_display = if ctx.upgrade_current_user_can("switch_themes") {
        format!("<a href=\"themes.php\">{theme_name}</a>")
    } else {
        theme_name.to_owned()
    };

    let default_tpl = Value::String(b"WordPress %1$s running %2$s theme.".to_vec());
    let filtered = apply_filters(ctx, "update_right_now_text", default_tpl, &[]);
    let tpl = String::from_utf8_lossy(&filtered.to_string_bytes()).into_owned();
    let rendered_inner = tpl
        .replace("%1$s", WP_VERSION)
        .replace("%2$s", &theme_display);
    let mut msg = format!("<span id=\"wp-version\">{rendered_inner}</span>");

    if ctx.upgrade_current_user_can("update_core") {
        let cur = get_preferred_from_update_core(ctx)?;
        if prop_str(&cur, "response") == "upgrade" {
            let current = prop_str(&cur, "current");
            let label = if current.is_empty() {
                "Latest"
            } else {
                current.as_str()
            };
            let update_url = admin_url_path(ctx, "update-core.php")?;
            msg.push_str(&format!(
                "<a href=\"{update_url}\" class=\"button\" aria-describedby=\"wp-version\">Update to {label}</a>"
            ));
        }
    }

    Ok(format!("<p id='wp-version-message'>{msg}</p>"))
}

/// `wp-admin/includes/update.php::get_plugin_updates()`.
pub fn get_plugin_updates<C: UpgradeDbContext>(
    ctx: &mut C,
    all_plugins: &PhpArray,
) -> Result<PhpArray, ModelError> {
    let current = site_transients::get(ctx, "update_plugins")?;
    let mut upgrade_plugins = PhpArray::new();
    let Some(Value::Array(responses)) = obj_prop(&current, "response") else {
        return Ok(upgrade_plugins);
    };
    for (plugin_key, plugin_data) in all_plugins.iter() {
        if let Some(resp) = responses.get(plugin_key) {
            let mut props = match plugin_data {
                Value::Array(a) => a.clone(),
                Value::Object { properties, .. } => properties.clone(),
                _ => PhpArray::new(),
            };
            props.insert(key("update"), resp.clone());
            upgrade_plugins.insert(
                plugin_key.clone(),
                Value::Object {
                    class: "stdClass".into(),
                    properties: props,
                },
            );
        }
    }
    Ok(upgrade_plugins)
}

/// `wp-admin/includes/update.php::get_theme_updates()`.
/// Returns a map of `stylesheet => update_data` (the `->update` payload for each theme with an offer).
pub fn get_theme_updates<C: UpgradeDbContext>(ctx: &mut C) -> Result<PhpArray, ModelError> {
    let current = site_transients::get(ctx, "update_themes")?;
    let mut out = PhpArray::new();
    let Some(Value::Array(responses)) = obj_prop(&current, "response") else {
        return Ok(out);
    };
    for (stylesheet, data) in responses.iter() {
        out.insert(stylesheet.clone(), data.clone());
    }
    Ok(out)
}

/// `wp-admin/includes/update.php::wp_plugin_update_rows()`.
/// Returns the list of `after_plugin_row_{$file}` hook tags that would be registered.
pub fn wp_plugin_update_rows<C: UpgradeDbContext>(ctx: &mut C) -> Result<Vec<String>, ModelError> {
    if !ctx.upgrade_current_user_can("update_plugins") {
        return Ok(Vec::new());
    }
    let current = site_transients::get(ctx, "update_plugins")?;
    let Some(Value::Array(responses)) = obj_prop(&current, "response") else {
        return Ok(Vec::new());
    };
    let mut hooks = Vec::new();
    for (k, _) in responses.iter() {
        let file = match k {
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            Key::Int(n) => n.to_string(),
        };
        hooks.push(format!("after_plugin_row_{file}"));
    }
    Ok(hooks)
}

/// `wp-admin/includes/update.php::wp_theme_update_rows()`.
/// Returns the list of `after_theme_row_{$theme}` hook tags that would be registered.
pub fn wp_theme_update_rows<C: UpgradeDbContext>(ctx: &mut C) -> Result<Vec<String>, ModelError> {
    if !ctx.upgrade_current_user_can("update_themes") {
        return Ok(Vec::new());
    }
    let current = site_transients::get(ctx, "update_themes")?;
    let Some(Value::Array(responses)) = obj_prop(&current, "response") else {
        return Ok(Vec::new());
    };
    let mut hooks = Vec::new();
    for (k, _) in responses.iter() {
        let theme = match k {
            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            Key::Int(n) => n.to_string(),
        };
        hooks.push(format!("after_theme_row_{theme}"));
    }
    Ok(hooks)
}

/// `wp-admin/includes/update.php::maintenance_nag()`.
pub fn maintenance_nag<C: UpgradeDbContext>(
    ctx: &mut C,
    upgrading_set: bool,
) -> Result<(Value, String), ModelError> {
    let mut nag = upgrading_set;
    if !nag
        && let Value::Array(failed) = wprs_options::get(ctx, "auto_core_update_failed", None)?
        && let Some(attempted_v) = failed.get(&key("attempted"))
    {
        let attempted = String::from_utf8_lossy(&attempted_v.to_string_bytes()).into_owned();
        let critical = failed.get(&key("critical")).is_some_and(Value::to_bool);
        let ord = version_compare_parts(&attempted, WP_VERSION);
        if (critical && ord != std::cmp::Ordering::Less)
            || (!critical && ord == std::cmp::Ordering::Greater)
        {
            nag = true;
        }
    }
    if !nag {
        return Ok((Value::Bool(false), String::new()));
    }
    let msg = if ctx.upgrade_current_user_can("update_core") {
        "An automated WordPress update has failed to complete - <a href=\"update-core.php\">please attempt the update again now</a>."
    } else {
        "An automated WordPress update has failed to complete! Please notify the site administrator."
    };
    let html = wp_admin_notice_html(msg, "warning", &["update-nag", "inline"], false);
    Ok((Value::Null, html))
}

/// `wp-admin/includes/update.php::wp_print_admin_notice_templates()`.
pub fn wp_print_admin_notice_templates() -> &'static str {
    concat!(
        "\t<script id=\"tmpl-wp-updates-admin-notice\" type=\"text/html\">\n",
        "\t\t<div <# if ( data.id ) { #>id=\"{{ data.id }}\"<# } #> class=\"notice {{ data.className }}\"><p>{{{ data.message }}}</p></div>\n",
        "\t</script>\n",
        "\t<script id=\"tmpl-wp-bulk-updates-admin-notice\" type=\"text/html\">\n",
        "\t\t<div id=\"{{ data.id }}\" class=\"{{ data.className }} notice <# if ( data.errorMessage ) { #>notice-error<# } else { #>notice-success<# } #>\">\n",
        "\t\t\t<p>\n",
        "\t\t\t\t<# if ( data.successMessage ) { #>\n",
        "\t\t\t\t\t{{{ data.successMessage }}}\n",
        "\t\t\t\t<# } #>\n",
        "\t\t\t\t<# if ( data.errorMessage ) { #>\n",
        "\t\t\t\t\t<button class=\"button-link bulk-action-errors-collapsed\" aria-expanded=\"false\">\n",
        "\t\t\t\t\t\t{{{ data.errorMessage }}}\n",
        "\t\t\t\t\t\t<span class=\"screen-reader-text\">\n",
        "\t\t\t\t\t\t\tShow more details\t\t\t\t\t\t</span>\n",
        "\t\t\t\t\t\t<span class=\"toggle-indicator\" aria-hidden=\"true\"></span>\n",
        "\t\t\t\t\t</button>\n",
        "\t\t\t\t<# } #>\n",
        "\t\t\t</p>\n",
        "\t\t\t<# if ( data.errorMessages ) { #>\n",
        "\t\t\t\t<ul class=\"bulk-action-errors hidden\">\n",
        "\t\t\t\t\t<# _.each( data.errorMessages, function( errorMessage ) { #>\n",
        "\t\t\t\t\t\t<li>{{ errorMessage }}</li>\n",
        "\t\t\t\t\t<# } ); #>\n",
        "\t\t\t\t</ul>\n",
        "\t\t\t<# } #>\n",
        "\t\t</div>\n",
        "\t</script>\n",
        "\t"
    )
}

/// `wp-admin/includes/update.php::wp_print_update_row_templates()`.
pub fn wp_print_update_row_templates() -> &'static str {
    concat!(
        "\t<script id=\"tmpl-item-update-row\" type=\"text/template\">\n",
        "\t\t<tr class=\"plugin-update-tr update\" id=\"{{ data.slug }}-update\" data-slug=\"{{ data.slug }}\" <# if ( data.plugin ) { #>data-plugin=\"{{ data.plugin }}\"<# } #>>\n",
        "\t\t\t<td colspan=\"{{ data.colspan }}\" class=\"plugin-update colspanchange\">\n",
        "\t\t\t\t{{{ data.content }}}\n",
        "\t\t\t</td>\n",
        "\t\t</tr>\n",
        "\t</script>\n",
        "\t<script id=\"tmpl-item-deleted-row\" type=\"text/template\">\n",
        "\t\t<tr class=\"plugin-deleted-tr inactive deleted\" id=\"{{ data.slug }}-deleted\" data-slug=\"{{ data.slug }}\" <# if ( data.plugin ) { #>data-plugin=\"{{ data.plugin }}\"<# } #>>\n",
        "\t\t\t<td colspan=\"{{ data.colspan }}\" class=\"plugin-update colspanchange\">\n",
        "\t\t\t\t<# if ( data.plugin ) { #>\n",
        "\t\t\t\t\t<strong>{{{ data.name }}}</strong> was successfully deleted.\t\t\t\t<# } else { #>\n",
        "\t\t\t\t\t<strong>{{{ data.name }}}</strong> was successfully deleted.\t\t\t\t<# } #>\n",
        "\t\t\t</td>\n",
        "\t\t</tr>\n",
        "\t</script>\n",
        "\t"
    )
}

/// `wp-admin/includes/update.php::wp_recovery_mode_nag()`.
pub fn wp_recovery_mode_nag(is_recovery_mode: bool, exit_url: Option<&str>) -> String {
    if !is_recovery_mode {
        return String::new();
    }
    let url = exit_url.unwrap_or("");
    let msg = format!(
        "You are in recovery mode. This means there may be an error with a theme or plugin. To exit recovery mode, log out or use the Exit button. <a href=\"{url}\">Exit Recovery Mode</a>"
    );
    wp_admin_notice_html(&msg, "info", &[], true)
}

/// `wp-includes/load.php::wp_is_file_mod_allowed()`.
pub fn wp_is_file_mod_allowed<C: UpgradeDbContext>(ctx: &mut C, context: &str) -> bool {
    let file_mod_allowed = !ctx.upgrade_constant_defined("DISALLOW_FILE_MODS");
    apply_filters(
        ctx,
        "file_mod_allowed",
        Value::Bool(file_mod_allowed),
        &[Value::String(context.as_bytes().to_vec())],
    )
    .to_bool()
}

/// `wp-admin/includes/class-wp-automatic-updater.php::WP_Automatic_Updater::is_disabled()`.
pub fn automatic_updater_is_disabled<C: UpgradeDbContext>(ctx: &mut C) -> bool {
    if !wp_is_file_mod_allowed(ctx, "automatic_updater") {
        return true;
    }
    if ctx.option_flags().installing {
        return true;
    }
    let disabled = ctx.upgrade_constant_defined("AUTOMATIC_UPDATER_DISABLED");
    apply_filters(
        ctx,
        "automatic_updater_disabled",
        Value::Bool(disabled),
        &[],
    )
    .to_bool()
}

/// `wp-admin/includes/update.php::wp_is_auto_update_enabled_for_type()`.
pub fn wp_is_auto_update_enabled_for_type<C: UpgradeDbContext>(ctx: &mut C, kind: &str) -> bool {
    let enabled = !automatic_updater_is_disabled(ctx);
    match kind {
        "plugin" => apply_filters(
            ctx,
            "plugins_auto_update_enabled",
            Value::Bool(enabled),
            &[],
        )
        .to_bool(),
        "theme" => {
            apply_filters(ctx, "themes_auto_update_enabled", Value::Bool(enabled), &[]).to_bool()
        }
        _ => false,
    }
}

/// `wp-admin/includes/update.php::wp_is_auto_update_forced_for_item()`.
pub fn wp_is_auto_update_forced_for_item<C: UpgradeDbContext>(
    ctx: &mut C,
    kind: &str,
    update: Value,
    item: Value,
) -> Value {
    apply_filters(ctx, &format!("auto_update_{kind}"), update, &[item])
}
