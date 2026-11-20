//! wp-includes/theme.php switch_theme() and check_theme_switched(): the
//! activation request's option writes, then the next request's
//! `after_switch_theme` callbacks (_wp_menus_changed, _wp_sidebars_changed
//! through retrieve_widgets( true )) and flush_rewrite_rules().
//!
//! Ported for the compiled-in block themes, which register no sidebars and
//! no menu locations, under plain permalinks. Anything else refuses.
use super::page::lossy;
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::bundled;
use wprs_theme::theme_info::file_header;

fn opt(ctx: &mut Ctx, name: &str) -> Result<Value> {
    wprs_options::get(ctx, name, None).map_err(|e| e.to_string())
}

fn update(ctx: &mut Ctx, name: &str, value: Value, autoload: &Value) -> Result<()> {
    wprs_options::update(ctx, name, value, autoload).map_err(|e| e.to_string())?;
    Ok(())
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => lossy(s),
        _ => String::new(),
    }
}

/// get_theme_mods() for the theme named by the `stylesheet` option.
fn theme_mods(ctx: &mut Ctx) -> Result<PhpArray> {
    let slug = text(&opt(ctx, "stylesheet")?);
    match opt(ctx, &format!("theme_mods_{slug}"))? {
        Value::Array(mods) => Ok(mods),
        Value::Bool(false) => {
            // The deprecated mods_{name} location.
            let name = match opt(ctx, "current_theme")? {
                Value::Bool(false) => bundled::by_stylesheet(&slug)
                    .map(|t| file_header(t, "Name"))
                    .unwrap_or_default(),
                other => text(&other),
            };
            if opt(ctx, &format!("mods_{name}"))? != Value::Bool(false) {
                return unsupported("deprecated mods_{name} theme modifications");
            }
            Ok(PhpArray::new())
        }
        _ => Ok(PhpArray::new()),
    }
}

/// get_theme_mod( $name ) without a default.
pub(super) fn theme_mod(ctx: &mut Ctx, name: &str) -> Result<Value> {
    require_unhooked(ctx, &format!("theme_mod_{name}"))?;
    Ok(theme_mods(ctx)?
        .get(&Key::from_bytes(name.as_bytes().to_vec()))
        .cloned()
        .unwrap_or(Value::Bool(false)))
}

/// set_theme_mod( $name, $value ).
pub(crate) fn set_theme_mod(ctx: &mut Ctx, name: &str, value: Value) -> Result<()> {
    require_unhooked(ctx, &format!("pre_set_theme_mod_{name}"))?;
    let mut mods = theme_mods(ctx)?;
    mods.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    let slug = text(&opt(ctx, "stylesheet")?);
    update(
        ctx,
        &format!("theme_mods_{slug}"),
        Value::Array(mods),
        &Value::Null,
    )
}

fn require_hooks(ctx: &mut Ctx) -> Result<()> {
    for hook in [
        "switch_theme",
        "after_switch_theme",
        "sidebars_widgets",
        "widgets_init",
        "register_sidebar",
        "wp_register_sidebar_widget",
        "flush_rewrite_rules_hard",
        "rewrite_rules_array",
        "option_theme_switched",
        "pre_option_theme_switched",
    ] {
        require_unhooked(ctx, hook)?;
    }
    Ok(())
}

/// The pattern cache site transient of a theme. WP_Theme::$cache_hash is
/// md5( theme root path . '/' . stylesheet ), a path wprs does not have; the
/// cached entry is recognized by its pattern slugs instead.
pub(crate) fn delete_pattern_cache(ctx: &mut Ctx, stylesheet: &str) -> Result<()> {
    use wprs_query::QueryContext as _;
    let p = ctx.table_prefix();
    let rows = ctx
        .query_rows(&format!(
            "SELECT option_name, option_value FROM {p}options WHERE option_name LIKE '\\_site\\_transient\\_wp\\_theme\\_files\\_patterns-%'"
        ))
        .map_err(|e| e.to_string())?;
    let prefix = format!("{stylesheet}/");
    for row in rows {
        let name = lossy(&wprs_feeds::content::field(&row, "option_name"));
        let value = wprs_php::decode_stored(&wprs_feeds::content::field(&row, "option_value"));
        let Value::Array(data) = value else {
            return unsupported("non-array theme pattern caches");
        };
        let Some(Value::Array(patterns)) = data.get(&Key::from_bytes(b"patterns".to_vec())) else {
            return unsupported("theme pattern caches without patterns");
        };
        let mut owners = patterns.iter().map(|(_, p)| match p {
            Value::Array(p) => text(
                p.get(&Key::from_bytes(b"slug".to_vec()))
                    .unwrap_or(&Value::Null),
            ),
            _ => String::new(),
        });
        let Some(first) = owners.next() else {
            return unsupported("empty theme pattern caches");
        };
        if first.starts_with(&prefix) {
            let transient = name.trim_start_matches("_site_transient_");
            wprs_options::site_transients::delete(ctx, transient).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// switch_theme( $stylesheet ) from wp-admin for a bundled theme.
pub(crate) fn switch_theme(ctx: &mut Ctx, stylesheet: &str) -> Result<()> {
    require_hooks(ctx)?;
    let new_theme = bundled::by_stylesheet(stylesheet).ok_or("switch_theme of a missing theme")?;
    let old = text(&opt(ctx, "stylesheet")?);
    let Some(old_theme) = bundled::by_stylesheet(&old) else {
        return unsupported("switching from a theme that is not compiled in");
    };
    if text(&opt(ctx, "template")?) != old {
        return unsupported("switching from a child theme");
    }
    // validate_theme_requirements(): the bundled themes' requirements hold.
    // The loaded $sidebars_widgets (wp_get_sidebars_widgets()) is kept in
    // the old theme's modifications.
    require_unhooked(ctx, "sidebars_widgets")?;
    let mut sidebars = match opt(ctx, "sidebars_widgets")? {
        Value::Array(a) => a,
        _ => return unsupported("non-array sidebars_widgets on a theme switch"),
    };
    sidebars.remove(&Key::from_bytes(b"array_version".to_vec()));
    let mut saved = PhpArray::new();
    saved.insert(
        Key::from_bytes(b"time".to_vec()),
        Value::Int(wprs_auth::cookie::AuthContext::now(ctx)),
    );
    saved.insert(Key::from_bytes(b"data".to_vec()), Value::Array(sidebars));
    set_theme_mod(ctx, "sidebars_widgets", Value::Array(saved))?;
    let locations = theme_mod(ctx, "nav_menu_locations")?;
    update(
        ctx,
        "theme_switch_menu_locations",
        locations.clone(),
        &Value::Bool(true),
    )?;
    let template = stylesheet.to_string();
    update(
        ctx,
        "template",
        Value::String(template.into_bytes()),
        &Value::Null,
    )?;
    update(
        ctx,
        "stylesheet",
        Value::String(stylesheet.as_bytes().to_vec()),
        &Value::Null,
    )?;
    wprs_options::delete(ctx, "template_root").map_err(|e| e.to_string())?;
    wprs_options::delete(ctx, "stylesheet_root").map_err(|e| e.to_string())?;
    let name = file_header(new_theme, "Name");
    update(
        ctx,
        "current_theme",
        Value::String(name.clone().into_bytes()),
        &Value::Null,
    )?;
    // is_admin(): migrate from the old mods_{name} option.
    if opt(ctx, &format!("theme_mods_{stylesheet}"))? == Value::Bool(false) {
        // ( array ) get_option( 'mods_' . $new_name ).
        let mut defaults = match opt(ctx, &format!("mods_{name}"))? {
            Value::Array(a) => a,
            Value::Bool(false) => {
                let mut a = PhpArray::new();
                a.insert(Key::Int(0), Value::Bool(false));
                a
            }
            _ => return unsupported("scalar deprecated theme modifications"),
        };
        if locations.to_bool()
            && !defaults
                .get(&Key::from_bytes(b"nav_menu_locations".to_vec()))
                .is_some_and(Value::to_bool)
        {
            defaults.insert(
                Key::from_bytes(b"nav_menu_locations".to_vec()),
                locations.clone(),
            );
        }
        wprs_options::add(
            ctx,
            &format!("theme_mods_{stylesheet}"),
            Value::Array(defaults),
            &Value::Null,
        )
        .map_err(|e| e.to_string())?;
    }
    // Block themes keep the classic sidebars (none are registered).
    set_theme_mod(ctx, "wp_classic_sidebars", Value::Array(PhpArray::new()))?;
    update(
        ctx,
        "theme_switched",
        Value::String(old_theme.stylesheet.as_bytes().to_vec()),
        &Value::Null,
    )?;
    delete_pattern_cache(ctx, stylesheet)?;
    delete_pattern_cache(ctx, old_theme.stylesheet)?;
    let mut autoload = PhpArray::new();
    autoload.insert(
        Key::from_bytes(format!("theme_mods_{stylesheet}").into_bytes()),
        Value::String(b"yes".to_vec()),
    );
    autoload.insert(
        Key::from_bytes(format!("theme_mods_{}", old_theme.stylesheet).into_bytes()),
        Value::String(b"no".to_vec()),
    );
    wprs_options::set_autoload_values(ctx, &autoload).map_err(|e| e.to_string())?;
    Ok(())
}

/// The core widgets wp_widgets_init() registers, as (id_base, option name).
const CORE_WIDGETS: [&str; 18] = [
    "pages",
    "calendar",
    "archives",
    "media_audio",
    "media_image",
    "media_gallery",
    "media_video",
    "meta",
    "search",
    "text",
    "categories",
    "recent-posts",
    "recent-comments",
    "rss",
    "tag_cloud",
    "nav_menu",
    "custom_html",
    "block",
];

/// wp_widgets_init() on `init` (priority 1), as far as the database goes:
/// each core widget's WP_Widget::get_settings() saves a missing option as
/// `['_multiwidget' => 1]` (taking a legacy option's settings first), so
/// every request on an installed site creates the ones a fresh site lacks.
pub(crate) fn wp_widgets_init(ctx: &mut Ctx) -> Result<()> {
    if opt(ctx, "link_manager_enabled")?.to_bool() {
        return unsupported("the Links widget");
    }
    for base in CORE_WIDGETS {
        let name = format!("widget_{base}");
        if opt(ctx, &name)? != Value::Bool(false) {
            continue;
        }
        let alt = match base {
            "recent-posts" => Some("widget_recent_entries"),
            "recent-comments" => Some("widget_recent_comments"),
            _ => None,
        };
        if let Some(alt) = alt
            && opt(ctx, alt)? != Value::Bool(false)
        {
            return unsupported("legacy widget options");
        }
        let mut saved = PhpArray::new();
        saved.insert(Key::from_bytes(b"_multiwidget".to_vec()), Value::Int(1));
        update(ctx, &name, Value::Array(saved), &Value::Null)?;
    }
    Ok(())
}

/// array_keys( $wp_registered_widgets ) after widgets_init: each core
/// widget's stored instance numbers, or its `-1` template.
fn registered_widget_ids(ctx: &mut Ctx) -> Result<Vec<String>> {
    if opt(ctx, "link_manager_enabled")?.to_bool() {
        return unsupported("the Links widget");
    }
    let mut ids = Vec::new();
    for base in CORE_WIDGETS {
        let settings = match opt(ctx, &format!("widget_{base}"))? {
            Value::Array(a) => a,
            // wp_widgets_init() created it at the start of the request.
            Value::Bool(false) => return unsupported("missing widget options"),
            _ => PhpArray::new(),
        };
        if !settings.is_empty()
            && settings
                .get(&Key::from_bytes(b"_multiwidget".to_vec()))
                .is_none()
        {
            return unsupported("single-instance widget settings");
        }
        let mut numbers = Vec::new();
        for (key, _) in settings.iter() {
            match key {
                Key::Int(n) => numbers.push(n.to_string()),
                Key::String(s) if s == b"_multiwidget" || s == b"__i__" => {}
                Key::String(_) => return unsupported("non-numeric widget instance keys"),
            }
        }
        if numbers.is_empty() {
            ids.push(format!("{base}-1"));
        } else {
            ids.extend(numbers.into_iter().map(|n| format!("{base}-{n}")));
        }
    }
    Ok(ids)
}

fn key_name(key: &Key) -> String {
    match key {
        Key::String(s) => lossy(s),
        Key::Int(n) => n.to_string(),
    }
}

/// array_intersect( $widgets, $allowed ) for a widget list, keys kept.
fn intersect(widgets: &PhpArray, allowed: &[String]) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in widgets.iter() {
        if matches!(v, Value::String(s) if allowed.iter().any(|a| a.as_bytes() == s.as_slice())) {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// _wp_remove_unregistered_widgets(): array sidebars keep only registered IDs.
fn remove_unregistered(sidebars: &PhpArray, allowed: &[String]) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in sidebars.iter() {
        let v = match v {
            Value::Array(w) => Value::Array(intersect(w, allowed)),
            other => other.clone(),
        };
        out.insert(k.clone(), v);
    }
    out
}

/// array_merge() of lists: values renumbered.
fn merge_lists(lists: &[&PhpArray]) -> PhpArray {
    let mut out = PhpArray::new();
    let mut i = 0;
    for list in lists {
        for (k, v) in list.iter() {
            match k {
                Key::Int(_) => {
                    out.insert(Key::Int(i), v.clone());
                    i += 1;
                }
                Key::String(_) => out.insert(k.clone(), v.clone()),
            }
        }
    }
    out
}

fn as_list(value: &Value) -> PhpArray {
    match value {
        Value::Array(a) => a.clone(),
        Value::Null => PhpArray::new(),
        other => {
            let mut a = PhpArray::new();
            a.insert(Key::Int(0), other.clone());
            a
        }
    }
}

/// _wp_sidebars_changed(): retrieve_widgets( true ) with no registered
/// sidebars.
fn sidebars_changed(ctx: &mut Ctx) -> Result<()> {
    let registered = registered_widget_ids(ctx)?;
    // wp_get_sidebars_widgets() without array_version.
    let mut sidebars = match opt(ctx, "sidebars_widgets")? {
        Value::Array(a) => a,
        Value::Bool(false) => PhpArray::new(),
        _ => return unsupported("non-array sidebars_widgets"),
    };
    sidebars.remove(&Key::from_bytes(b"array_version".to_vec()));
    let mod_sidebars = theme_mod(ctx, "sidebars_widgets")?;
    if !matches!(mod_sidebars, Value::Array(_)) && sidebars.is_empty() {
        return Ok(());
    }
    // The sorted sidebar keys never equal the (empty) registered sidebars.
    let existing = remove_unregistered(&sidebars, &registered);
    // wp_map_sidebars_widgets().
    let inactive_key = Key::from_bytes(b"wp_inactive_widgets".to_vec());
    let mut inactive = PhpArray::new();
    let mut leftover = Vec::new();
    for (sidebar, widgets) in existing.iter() {
        let name = key_name(sidebar);
        if name == "wp_inactive_widgets" || name.starts_with("orphaned_widgets") {
            inactive = merge_lists(&[&inactive, &as_list(widgets)]);
        } else if let Value::Array(w) = widgets
            && !w.is_empty()
        {
            leftover.push(w.clone());
        }
    }
    for widgets in &leftover {
        inactive = merge_lists(&[&inactive, widgets]);
    }
    let mut mapped = PhpArray::new();
    mapped.insert(inactive_key.clone(), Value::Array(inactive));
    // Sidebars from when this theme was previously active.
    let old = match &mod_sidebars {
        Value::Array(m) => m.get(&Key::from_bytes(b"data".to_vec())).cloned(),
        _ => None,
    };
    if let Some(Value::Array(old)) = old {
        let mut old_sidebars = PhpArray::new();
        for (k, v) in old.iter() {
            if v.to_bool() && !key_name(k).starts_with("orphaned_widgets") {
                old_sidebars.insert(k.clone(), v.clone());
            }
        }
        if let Some(Value::Array(new_inactive)) = mapped.get(&inactive_key)
            && !new_inactive.is_empty()
        {
            old_sidebars.remove(&inactive_key);
        }
        let mut old_sidebars = remove_unregistered(&old_sidebars, &registered);
        let mut new_inactive = match mapped.get(&inactive_key) {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        // A widget active in an old sidebar leaves the inactive list.
        for (_, old_widgets) in old_sidebars.iter() {
            let Value::Array(old_widgets) = old_widgets else {
                return unsupported("non-array saved sidebars");
            };
            for (_, widget) in old_widgets.iter() {
                let at = new_inactive
                    .iter()
                    .find(|(_, v)| *v == widget)
                    .map(|(k, _)| k.clone());
                if let Some(at) = at {
                    new_inactive.remove(&at);
                }
            }
        }
        mapped.insert(inactive_key.clone(), Value::Array(new_inactive));
        for (k, v) in std::mem::take(&mut old_sidebars).iter() {
            if matches!(k, Key::Int(_)) {
                return unsupported("numeric saved sidebar names");
            }
            mapped.insert(k.clone(), v.clone());
        }
    } else if old.is_some() {
        return unsupported("non-array saved sidebars");
    }
    // retrieve_widgets(): non-array values become empty, then lost
    // multi-widget instances (numbers of 2 and above) become inactive.
    let mut shown = Vec::new();
    let keys: Vec<Key> = mapped.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        let v = mapped.get(&k).cloned().unwrap_or(Value::Null);
        if let Value::Array(a) = &v {
            for (_, w) in a.iter() {
                if let Value::String(w) = w {
                    shown.push(lossy(w));
                }
            }
        } else {
            mapped.insert(k, Value::Array(PhpArray::new()));
        }
    }
    let mut lost = PhpArray::new();
    for (i, id) in registered.iter().enumerate() {
        if shown.contains(id) {
            continue;
        }
        let number = id.rsplit_once('-').map_or("", |(_, n)| n);
        if !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && number.parse::<i64>().is_ok_and(|n| n < 2)
        {
            continue;
        }
        lost.insert(Key::Int(i as i64), Value::String(id.clone().into_bytes()));
    }
    let inactive = match mapped.get(&inactive_key) {
        Some(v) => as_list(v),
        None => PhpArray::new(),
    };
    mapped.insert(inactive_key, Value::Array(merge_lists(&[&lost, &inactive])));
    // wp_set_sidebars_widgets().
    if mapped
        .get(&Key::from_bytes(b"array_version".to_vec()))
        .is_none()
    {
        mapped.insert(Key::from_bytes(b"array_version".to_vec()), Value::Int(3));
    }
    update(ctx, "sidebars_widgets", Value::Array(mapped), &Value::Null)
}

/// check_theme_switched() on init: the `after_switch_theme` callbacks and
/// flush_rewrite_rules() once after a switch.
pub fn check_theme_switched(ctx: &mut Ctx) -> Result<()> {
    let switched = opt(ctx, "theme_switched")?;
    if !switched.to_bool() {
        return Ok(());
    }
    require_hooks(ctx)?;
    let old = text(&switched);
    if bundled::by_stylesheet(&old).is_none() {
        return unsupported("theme switches from themes that are not compiled in");
    }
    if opt(ctx, "theme_switched_via_customizer")?.to_bool() {
        return unsupported("theme switches from the Customizer");
    }
    let current = text(&opt(ctx, "stylesheet")?);
    if bundled::by_stylesheet(&current).is_none() || text(&opt(ctx, "template")?) != current {
        return unsupported("switches to themes that are not compiled in");
    }
    // _wp_menus_changed(): no menu locations are registered, so the mapped
    // locations are empty.
    let old_locations = match wprs_options::get(
        ctx,
        "theme_switch_menu_locations",
        Some(Value::Array(PhpArray::new())),
    )
    .map_err(|e| e.to_string())?
    {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let _ = old_locations;
    set_theme_mod(ctx, "nav_menu_locations", Value::Array(PhpArray::new()))?;
    wprs_options::delete(ctx, "theme_switch_menu_locations").map_err(|e| e.to_string())?;
    sidebars_changed(ctx)?;
    // flush_rewrite_rules() on wp_loaded: refresh_rewrite_rules() stores the
    // regenerated rules ('' under plain permalinks). The hard flush writes no
    // .htaccess: got_mod_rewrite() is false off Apache.
    require_unhooked(ctx, "got_rewrite")?;
    let rewrite = wprs_query::rewrite::Rewrite::load(ctx).map_err(|e| e.to_string())?;
    let rules = if rewrite.using_permalinks() {
        wprs_query::rewrite::rules_to_value(&rewrite.rewrite_rules())
    } else {
        Value::String(Vec::new())
    };
    update(ctx, "rewrite_rules", rules, &Value::Null)?;
    update(ctx, "theme_switched", Value::Bool(false), &Value::Null)
}
