//! Sidebar and widget registry helpers from pinned wp-includes/widgets.php:
//! `register_sidebar`, `register_sidebars`, `unregister_sidebar`,
//! `is_registered_sidebar`, `wp_get_widget_defaults`, `_get_widget_id_base`,
//! `wp_parse_widget_id` and `wp_widget_description`.
//!
//! `register_sidebar()` also calls `add_theme_support( 'widgets' )`; theme
//! feature state belongs to the theme layer, so callers record that themselves.
//! Messages are the English source strings.

use wprs_formatting::{
    escaping::{EscapeContext, esc_html},
    query_arg::wp_parse_args,
};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{Key, PhpArray, Value, functions::parse_str_arrays, pcre};

/// `$wp_registered_sidebars` and `$wp_registered_widgets`.
#[derive(Clone, Debug, Default)]
pub struct WidgetRegistry {
    pub sidebars: PhpArray,
    pub widgets: PhpArray,
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn bytes(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn array_key(value: &Value) -> Key {
    match value {
        Value::Int(n) => Key::Int(*n),
        Value::Bool(b) => Key::Int(i64::from(*b)),
        Value::Null => Key::from_bytes(Vec::new()),
        other => Key::from_bytes(other.to_string_bytes()),
    }
}

/// `sprintf( $format, $i )` for `%d`, `%s`, `%%` and their positional forms.
fn sprintf_one(format: &[u8], i: i64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < format.len() {
        if format[at] != b'%' {
            out.push(format[at]);
            at += 1;
            continue;
        }
        at += 1;
        let digits = format[at..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let positional = digits > 0 && format.get(at + digits) == Some(&b'$');
        if positional {
            at += digits + 1;
        }
        match format.get(at) {
            Some(b'%') if !positional => out.push(b'%'),
            Some(b'd') | Some(b's') => out.extend_from_slice(i.to_string().as_bytes()),
            _ => return Err("unsupported sprintf format".into()),
        }
        at += 1;
    }
    Ok(out)
}

/// wp-includes/widgets.php::is_registered_sidebar( $sidebar_id ).
pub fn is_registered_sidebar(registry: &WidgetRegistry, sidebar_id: &Value) -> bool {
    registry
        .sidebars
        .get(&array_key(sidebar_id))
        .is_some_and(|v| !matches!(v, Value::Null))
}

/// wp-includes/widgets.php::unregister_sidebar( $sidebar_id ).
pub fn unregister_sidebar(registry: &mut WidgetRegistry, sidebar_id: &Value) {
    registry.sidebars.remove(&array_key(sidebar_id));
}

/// wp-includes/widgets.php::register_sidebar( $args ): the registered ID.
pub fn register_sidebar<C: EscapeContext>(
    ctx: &mut C,
    registry: &mut WidgetRegistry,
    args: &Value,
) -> Value {
    let i = registry.sidebars.iter().count() as i64 + 1;
    let mut defaults = PhpArray::new();
    for (name, value) in [
        ("name", Value::String(format!("Sidebar {i}").into_bytes())),
        ("id", Value::String(format!("sidebar-{i}").into_bytes())),
        ("description", bytes("")),
        ("class", bytes("")),
        (
            "before_widget",
            bytes("<li id=\"%1$s\" class=\"widget %2$s\">"),
        ),
        ("after_widget", bytes("</li>\n")),
        ("before_title", bytes("<h2 class=\"widgettitle\">")),
        ("after_title", bytes("</h2>\n")),
        ("before_sidebar", bytes("")),
        ("after_sidebar", bytes("")),
        ("show_in_rest", Value::Bool(false)),
    ] {
        defaults.insert(key(name), value);
    }
    let defaults = apply_filters(
        ctx,
        "register_sidebar_defaults",
        Value::Array(defaults),
        &[],
    );
    let sidebar = wp_parse_args(ctx, args, &defaults);
    let id = sidebar.get_bytes(b"id").cloned().unwrap_or(Value::Null);
    registry
        .sidebars
        .insert(array_key(&id), Value::Array(sidebar.clone()));
    do_action(ctx, "register_sidebar", &[Value::Array(sidebar)]);
    id
}

/// wp-includes/widgets.php::register_sidebars( $number, $args ).
pub fn register_sidebars<C: EscapeContext>(
    ctx: &mut C,
    registry: &mut WidgetRegistry,
    number: i64,
    args: &Value,
) -> Result<(), String> {
    let args = match args {
        Value::String(query) => parse_str_arrays(query),
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    };
    let get = |name: &str| {
        args.get_bytes(name.as_bytes())
            .filter(|v| !matches!(v, Value::Null))
    };
    for i in 1..=number {
        let mut sidebar_args = args.clone();
        let name = if number > 1 {
            match get("name") {
                Some(format) => sprintf_one(&format.to_string_bytes(), i)?,
                None => format!("Sidebar {i}").into_bytes(),
            }
        } else {
            get("name").map_or_else(|| b"Sidebar".to_vec(), Value::to_string_bytes)
        };
        sidebar_args.insert(key("name"), Value::String(name));
        if let Some(id) = get("id") {
            let base = id.clone();
            sidebar_args.insert(key("id"), base.clone());
            let mut n = 2;
            while is_registered_sidebar(
                registry,
                sidebar_args.get_bytes(b"id").unwrap_or(&Value::Null),
            ) {
                let next = [base.to_string_bytes(), format!("-{n}").into_bytes()].concat();
                sidebar_args.insert(key("id"), Value::String(next));
                n += 1;
            }
        } else {
            let mut n = registry.sidebars.iter().count() as i64;
            loop {
                n += 1;
                let id = Value::String(format!("sidebar-{n}").into_bytes());
                let taken = is_registered_sidebar(registry, &id);
                sidebar_args.insert(key("id"), id);
                if !taken {
                    break;
                }
            }
        }
        register_sidebar(ctx, registry, &Value::Array(sidebar_args));
    }
    Ok(())
}

/// wp-includes/widgets.php::wp_get_widget_defaults().
pub fn wp_get_widget_defaults(registry: &WidgetRegistry) -> PhpArray {
    let mut defaults = PhpArray::new();
    for (index, _) in registry.sidebars.iter() {
        defaults.insert(index.clone(), Value::Array(PhpArray::new()));
    }
    defaults
}

/// wp-includes/widgets.php::_get_widget_id_base( $id ).
pub fn get_widget_id_base(id: &[u8]) -> Vec<u8> {
    pcre::preg_replace(b"/-[0-9]+$/", b"", id, None).map_or_else(|_| id.to_vec(), |(out, _)| out)
}

/// wp-includes/widgets.php::wp_parse_widget_id( $id ): `id_base`, and `number`
/// when the ID ends in `-N`.
pub fn wp_parse_widget_id(id: &[u8]) -> PhpArray {
    let mut parsed = PhpArray::new();
    if let Ok(Some(groups)) = pcre::preg_match(b"/^(.+)-(\\d+)$/", id)
        && let (Some(Some((b0, e0))), Some(Some((b1, e1)))) = (groups.get(1), groups.get(2))
    {
        parsed.insert(key("id_base"), Value::String(id[*b0..*e0].to_vec()));
        parsed.insert(
            key("number"),
            Value::Int(Value::String(id[*b1..*e1].to_vec()).to_int()),
        );
    } else {
        parsed.insert(key("id_base"), Value::String(id.to_vec()));
    }
    parsed
}

/// wp-includes/widgets.php::wp_widget_description( $id ): `None` is null.
pub fn wp_widget_description<C: EscapeContext>(
    ctx: &mut C,
    registry: &WidgetRegistry,
    id: &Value,
) -> Option<Value> {
    if matches!(id, Value::Array(_) | Value::Null | Value::Object { .. }) {
        return None;
    }
    let Some(Value::Array(widget)) = registry.widgets.get(&array_key(id)) else {
        return None;
    };
    let description = widget
        .get_bytes(b"description")
        .filter(|v| !matches!(v, Value::Null))?;
    esc_html(ctx, &description.to_string_bytes()).ok()
}
