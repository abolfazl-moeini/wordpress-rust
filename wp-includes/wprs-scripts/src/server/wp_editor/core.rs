//! Ports of the pure parts of `wp-includes/class-wp-editor.php` (`_WP_Editors`):
//! `get_translation`, `wp_mce_translation`, `default_settings`, `parse_settings`, `_parse_init`,
//! `get_mce_locale` and `get_baseurl`. The class statics live in [`EditorState`]; request
//! values the pinned code reads (locale, text direction, user settings, `includes_url()`) are
//! passed in.

use crate::editor_translation::TRANSLATION;
use wprs_blocks::registries::DoingItWrong;
use wprs_formatting::html401::html_entity_decode_quotes;
use wprs_formatting::query_arg::wp_parse_args;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::functions_php::wp_json_encode;
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn s(v: &str) -> Value {
    Value::String(v.as_bytes().to_vec())
}

fn php_empty(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        other => !other.to_bool(),
    }
}

/// The static properties of `_WP_Editors`.
#[derive(Debug, Default, Clone)]
pub struct EditorState {
    pub mce_locale: Option<String>,
    pub baseurl: Option<String>,
    pub this_tinymce: bool,
    pub this_quicktags: bool,
    pub has_tinymce: bool,
    pub has_quicktags: bool,
}

/// `_WP_Editors::get_translation()`: TinyMCE string => text, or `[text, shortcut label]`.
pub fn get_translation() -> PhpArray {
    let mut out = PhpArray::new();
    for (k, text, label) in TRANSLATION {
        let value = match label {
            Some(label) => {
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), s(text));
                pair.insert(Key::Int(1), s(label));
                Value::Array(pair)
            }
            None => s(text),
        };
        out.insert(key(k), value);
    }
    out
}

/// `_WP_Editors::wp_mce_translation( $mce_locale = '', $json_only = false )`
pub fn wp_mce_translation<C: HookContext>(
    ctx: &mut C,
    state: &mut EditorState,
    mce_locale: &str,
    json_only: bool,
    user_locale: &str,
    is_rtl: bool,
    includes_url: impl FnOnce() -> String,
) -> Vec<u8> {
    let mce_locale = if mce_locale.is_empty() || mce_locale == "0" {
        get_mce_locale(state, user_locale)
    } else {
        mce_locale.to_string()
    };
    let mut translation = PhpArray::new();
    for (k, value) in get_translation().iter() {
        let text = match value {
            Value::Array(pair) => pair.get(&Key::Int(0)).cloned().unwrap_or(Value::Null),
            other => other.clone(),
        };
        translation.insert(k.clone(), text);
    }
    let filtered = apply_filters(
        ctx,
        "wp_mce_translation",
        Value::Array(translation),
        &[s(&mce_locale)],
    );
    let Value::Array(filtered) = filtered else {
        return Vec::new();
    };
    let mut translation = filtered.clone();
    for (k, value) in filtered.iter() {
        let key_text = match k {
            Key::String(name) => name.clone(),
            Key::Int(n) => n.to_string().into_bytes(),
        };
        let text = value.to_string_bytes();
        if matches!(k, Key::String(_)) && matches!(value, Value::String(_)) && key_text == text {
            translation.remove(k);
            continue;
        }
        if text.contains(&b'&') {
            translation.insert(k.clone(), Value::String(html_entity_decode_quotes(&text)));
        }
    }
    if is_rtl {
        translation.insert(key("_dir"), s("rtl"));
    }
    let json = wp_json_encode(&Value::Array(translation), 0, 512).unwrap_or_default();
    if json_only {
        return json;
    }
    let baseurl = get_baseurl(state, includes_url);
    let mut out = format!("tinymce.addI18n( '{mce_locale}', ").into_bytes();
    out.extend(json);
    out.extend_from_slice(b");\n");
    out.extend_from_slice(
        format!("tinymce.ScriptLoader.markDone( '{baseurl}/langs/{mce_locale}.js' );\n").as_bytes(),
    );
    out
}

/// `_WP_Editors::get_mce_locale()` over `get_user_locale()`.
pub fn get_mce_locale(state: &mut EditorState, user_locale: &str) -> String {
    if state.mce_locale.as_deref().is_none_or(str::is_empty) {
        let locale = if user_locale.is_empty() {
            "en".to_string()
        } else {
            let head: Vec<u8> = user_locale.bytes().take(2).collect();
            String::from_utf8_lossy(&head).to_ascii_lowercase()
        };
        state.mce_locale = Some(locale);
    }
    state.mce_locale.clone().unwrap_or_default()
}

/// `_WP_Editors::get_baseurl()`: `includes_url( 'js/tinymce' )`, cached.
pub fn get_baseurl(state: &mut EditorState, includes_url: impl FnOnce() -> String) -> String {
    if state.baseurl.as_deref().is_none_or(str::is_empty) {
        state.baseurl = Some(includes_url());
    }
    state.baseurl.clone().unwrap_or_default()
}

/// `_WP_Editors::default_settings()` for a request with the given TinyMCE version, locales and
/// URL helper (`includes_url( $path )`).
pub fn default_settings(
    tinymce_version: &str,
    mce_locale: &str,
    bloginfo_language: &str,
    wp_version: &str,
    script_debug: bool,
    includes_url: impl Fn(&str) -> String,
) -> PhpArray {
    let mut shortcut_labels = PhpArray::new();
    for (name, value) in get_translation().iter() {
        if let Value::Array(pair) = value {
            shortcut_labels.insert(
                name.clone(),
                pair.get(&Key::Int(1)).cloned().unwrap_or(Value::Null),
            );
        }
    }
    let mut settings = PhpArray::new();
    let mut put = |name: &str, value: Value| settings.insert(key(name), value);
    put("theme", s("modern"));
    put("skin", s("lightgray"));
    put("language", s(mce_locale));
    put(
        "formats",
        s(concat!(
            "{",
            "alignleft: [",
            "{selector: \"p,h1,h2,h3,h4,h5,h6,td,th,div,ul,ol,li\", styles: {textAlign:\"left\"}},",
            "{selector: \"img,table,dl.wp-caption\", classes: \"alignleft\"}",
            "],",
            "aligncenter: [",
            "{selector: \"p,h1,h2,h3,h4,h5,h6,td,th,div,ul,ol,li\", styles: {textAlign:\"center\"}},",
            "{selector: \"img,table,dl.wp-caption\", classes: \"aligncenter\"}",
            "],",
            "alignright: [",
            "{selector: \"p,h1,h2,h3,h4,h5,h6,td,th,div,ul,ol,li\", styles: {textAlign:\"right\"}},",
            "{selector: \"img,table,dl.wp-caption\", classes: \"alignright\"}",
            "],",
            "strikethrough: {inline: \"del\"}",
            "}"
        )),
    );
    put("relative_urls", Value::Bool(false));
    put("remove_script_host", Value::Bool(false));
    put("convert_urls", Value::Bool(false));
    put("browser_spellcheck", Value::Bool(true));
    put("fix_list_elements", Value::Bool(true));
    put("entities", s("38,amp,60,lt,62,gt"));
    put("entity_encoding", s("raw"));
    put("keep_styles", Value::Bool(false));
    put("cache_suffix", s(&format!("wp-mce-{tinymce_version}")));
    put("resize", s("vertical"));
    put("menubar", Value::Bool(false));
    put("branding", Value::Bool(false));
    put(
        "preview_styles",
        s("font-family font-size font-weight font-style text-decoration text-transform"),
    );
    put("end_container_on_empty_block", Value::Bool(true));
    put("wpeditimage_html5_captions", Value::Bool(true));
    put("wp_lang_attr", s(bloginfo_language));
    put(
        "wp_shortcut_labels",
        Value::String(wp_json_encode(&Value::Array(shortcut_labels), 0, 512).unwrap_or_default()),
    );
    let suffix = if script_debug { "" } else { ".min" };
    let version = format!("ver={wp_version}");
    let content_css = format!(
        "{},{}",
        includes_url(&format!("css/dashicons{suffix}.css?{version}")),
        includes_url(&format!(
            "js/tinymce/skins/wordpress/wp-content.css?{version}"
        ))
    );
    settings.insert(key("content_css"), s(&content_css));
    settings
}

/// The request values `parse_settings()` reads.
pub struct ParseSettingsEnv {
    /// `user_can_richedit()`
    pub user_can_richedit: bool,
    /// `(int) get_user_setting( 'ed_size' )`
    pub ed_size: i64,
}

/// `_WP_Editors::parse_settings( $editor_id, $settings )`
pub fn parse_settings<C: HookContext>(
    ctx: &mut C,
    state: &mut EditorState,
    editor_id: &[u8],
    settings: &Value,
    env: &ParseSettingsEnv,
    notices: &mut Vec<DoingItWrong>,
) -> Value {
    let settings = apply_filters(
        ctx,
        "wp_editor_settings",
        settings.clone(),
        &[Value::String(editor_id.to_vec())],
    );
    let mut defaults = PhpArray::new();
    defaults.insert(key("wpautop"), Value::Bool(true));
    defaults.insert(key("media_buttons"), Value::Bool(true));
    defaults.insert(key("default_editor"), s(""));
    defaults.insert(key("drag_drop_upload"), Value::Bool(false));
    defaults.insert(key("textarea_name"), Value::String(editor_id.to_vec()));
    defaults.insert(key("textarea_rows"), Value::Int(20));
    defaults.insert(key("tabindex"), s(""));
    defaults.insert(key("tabfocus_elements"), s(":prev,:next"));
    defaults.insert(key("editor_css"), s(""));
    defaults.insert(key("editor_class"), s(""));
    defaults.insert(key("teeny"), Value::Bool(false));
    defaults.insert(key("_content_editor_dfw"), Value::Bool(false));
    defaults.insert(key("tinymce"), Value::Bool(true));
    defaults.insert(key("quicktags"), Value::Bool(true));
    let mut set = wp_parse_args(ctx, &settings, &Value::Array(defaults));

    let tinymce = set.get(&key("tinymce")).cloned().unwrap_or(Value::Null);
    state.this_tinymce =
        tinymce.to_bool() && env.user_can_richedit && !php_empty_array_false(&tinymce);
    if state.this_tinymce && editor_id.contains(&b'[') {
        state.this_tinymce = false;
        notices.push(DoingItWrong {
            function: "wp_editor()".into(),
            message: "TinyMCE editor IDs cannot have brackets.".into(),
            version: "3.9.0".into(),
        });
    }
    state.this_quicktags = set.get(&key("quicktags")).is_some_and(Value::to_bool);
    if state.this_tinymce {
        state.has_tinymce = true;
    }
    if state.this_quicktags {
        state.has_quicktags = true;
    }
    let height = set
        .get(&key("editor_height"))
        .cloned()
        .unwrap_or(Value::Null);
    if php_empty(&height) {
        return Value::Array(set);
    }
    let autoresize = match &tinymce {
        Value::Array(t) => t.get(&key("wp_autoresize_on")).is_some_and(Value::to_bool),
        _ => false,
    };
    let mut height = height;
    if editor_id == b"content" && !autoresize && env.ed_size != 0 {
        height = Value::Int(env.ed_size);
    }
    let numeric = height.to_number();
    let below = match &numeric {
        Value::Int(n) => *n < 50,
        Value::Float(f) => *f < 50.0,
        _ => false,
    };
    let above = match &numeric {
        Value::Int(n) => *n > 5000,
        Value::Float(f) => *f > 5000.0,
        _ => false,
    };
    if below {
        height = Value::Int(50);
    } else if above {
        height = Value::Int(5000);
    }
    set.insert(key("editor_height"), height);
    Value::Array(set)
}

/// An array (even an empty one) is truthy to `$set['tinymce'] && ...` only when non-empty; this
/// keeps the `&&` of `parse_settings()` exact for array values.
fn php_empty_array_false(v: &Value) -> bool {
    matches!(v, Value::Array(a) if a.is_empty())
}

/// `_WP_Editors::_parse_init( $init )`
pub fn parse_init(init: &PhpArray) -> Vec<u8> {
    let mut options = Vec::new();
    for (k, value) in init.iter() {
        let name = match k {
            Key::String(name) => name.clone(),
            Key::Int(n) => n.to_string().into_bytes(),
        };
        if let Value::Bool(b) = value {
            options.extend_from_slice(&name);
            options.extend_from_slice(if *b { b":true," } else { b":false," });
            continue;
        }
        if let Value::String(text) = value
            && !php_empty(value)
        {
            let first = text.first().copied();
            let last = text.last().copied();
            let wrapped = (first == Some(b'{') && last == Some(b'}'))
                || (first == Some(b'[') && last == Some(b']'))
                || is_function_prefix(text);
            if wrapped {
                options.extend_from_slice(&name);
                options.push(b':');
                options.extend_from_slice(text);
                options.push(b',');
                continue;
            }
        }
        options.extend_from_slice(&name);
        options.extend_from_slice(b":\"");
        options.extend(value.to_string_bytes());
        options.extend_from_slice(b"\",");
    }
    // trim( $options, ' ,' )
    let set = b" ,";
    let start = options
        .iter()
        .position(|b| !set.contains(b))
        .unwrap_or(options.len());
    let end = options
        .iter()
        .rposition(|b| !set.contains(b))
        .map_or(start, |i| i + 1);
    let mut out = vec![b'{'];
    out.extend_from_slice(&options[start..end]);
    out.push(b'}');
    out
}

/// `preg_match( '/^\(?function ?\(/', $value )`
fn is_function_prefix(text: &[u8]) -> bool {
    let rest = text.strip_prefix(b"(").unwrap_or(text);
    let Some(rest) = rest.strip_prefix(b"function") else {
        return false;
    };
    let rest = rest.strip_prefix(b" ").unwrap_or(rest);
    rest.starts_with(b"(")
}
