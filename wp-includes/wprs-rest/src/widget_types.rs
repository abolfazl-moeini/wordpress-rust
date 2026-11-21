//! WP_REST_Widget_Types_Controller reads over the core widget classes.
use crate::url::rest_url;
use crate::{
    Links, Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, add_link,
    assoc, list, require_unhooked, text,
};
use serde_json::Value as Json;
use std::sync::OnceLock;
use wprs_php::Value;

fn unsupported<T>(part: impl Into<String>) -> Result<T, RestError> {
    Err(RestError::Unsupported(part.into()))
}

/// The core WP_Widget classes' id_base, name and widget_options, read from
/// the pinned classes (wp_widgets_init() order).
fn classes() -> &'static Vec<Json> {
    static DATA: OnceLock<Vec<Json>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/widget-types.json"))
            .expect("pinned widget types")
    })
}

/// check_read_permission().
pub(crate) fn read_permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if crate::can(ctx, b"edit_theme_options", &[])? {
        return Ok(Ok(()));
    }
    Ok(Err(RestErrorResponse {
        code: "rest_cannot_manage_widgets",
        message: "Sorry, you are not allowed to manage widgets on this site.",
        status: crate::auth_required_code(ctx),
    }))
}

fn invalid() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_widget_type_invalid",
        message: "Invalid widget type.",
        status: 404,
    }
}

/// get_widgets(): one entry per id_base of $wp_registered_widgets
/// (every core class registers at least its placeholder), ksort()ed.
fn get_widgets<C: RestContext>(ctx: &mut C) -> Result<Vec<&'static Json>, RestError> {
    if wprs_options::get(ctx, "link_manager_enabled", None)?.to_bool() {
        return unsupported("the Links widget type");
    }
    require_unhooked(ctx, "wp_register_sidebar_widget")?;
    let mut widgets: Vec<&Json> = classes().iter().collect();
    widgets.sort_by(|a, b| {
        a["id_base"]
            .as_str()
            .unwrap_or("")
            .cmp(b["id_base"].as_str().unwrap_or(""))
    });
    Ok(widgets)
}

/// html_entity_decode( $text, ENT_QUOTES, 'UTF-8' ) for the pinned names
/// and descriptions: numeric references and the XML named ones.
fn decode(value: &str) -> Result<String, RestError> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            break;
        };
        let name = &rest[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => match name.strip_prefix('#') {
                Some(n) => n
                    .parse::<u32>()
                    .ok()
                    .filter(|c| *c >= 0x20 && !(0x7f..=0x9f).contains(c))
                    .and_then(char::from_u32),
                None => return unsupported("named entities in widget type strings"),
            },
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn prepare<C: RestContext>(
    ctx: &mut C,
    widget: &Json,
    requested: Option<&[Vec<u8>]>,
) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_prepare_widget_type")?;
    let id = widget["id_base"].as_str().unwrap_or("");
    let options = &widget["widget_options"];
    let included = |name: &[u8]| requested.is_none_or(|f| crate::index::field_included(name, f));
    let mut fields = vec![("id", text(id.as_bytes()))];
    if included(b"name") {
        fields.push((
            "name",
            text(decode(widget["name"].as_str().unwrap_or(""))?.as_bytes()),
        ));
    }
    if included(b"description") {
        let description = match options.get("description") {
            Some(Json::String(d)) => decode(d)?,
            _ => String::new(),
        };
        fields.push(("description", text(description.as_bytes())));
    }
    if included(b"is_multi") {
        // (bool) $wp_widget_factory->get_widget_object( $id_base ).
        fields.push(("is_multi", Value::Bool(true)));
    }
    if included(b"classname") {
        let classname = options["classname"].as_str().unwrap_or("");
        fields.push(("classname", text(classname.as_bytes())));
    }
    let mut response = RestResponse::new(assoc(fields));
    if requested.is_none_or(|f| {
        f.is_empty()
            || crate::index::field_included(b"_links", f)
            || crate::index::field_included(b"_embedded", f)
    }) {
        let mut links = Links::new();
        let href = rest_url(ctx, b"/wp/v2/widget-types")?;
        add_link(&mut links, "collection", href, Vec::new());
        let href = rest_url(ctx, format!("/wp/v2/widget-types/{id}").as_bytes())?;
        add_link(&mut links, "self", href, Vec::new());
        response.links = links;
    }
    Ok(response)
}

fn require_plain(q: &crate::params::Query) -> Result<(), RestError> {
    if q.raw
        .get(&wprs_php::Key::from_bytes(b"_embed".to_vec()))
        .is_some()
    {
        return unsupported("embedded widget types");
    }
    Ok(())
}

/// get_items().
pub(crate) fn get_items<C: RestContext>(ctx: &mut C, q: &crate::params::Query) -> Outcome {
    require_plain(q)?;
    let requested = crate::params::requested_fields(&q.raw)?;
    let mut data = Vec::new();
    for widget in get_widgets(ctx)? {
        let response = prepare(ctx, widget, requested.as_deref())?;
        data.push(crate::for_collection(ctx, response)?);
    }
    Ok(Ok(RestResponse::new(list(data))))
}

/// get_item_permissions_check(): the read check, then the type must exist.
pub(crate) fn get_item_permission<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if let Err(denied) = read_permission(ctx)? {
        return Ok(Err(denied));
    }
    let id = matched.param("id").unwrap_or_default();
    if !get_widgets(ctx)?
        .iter()
        .any(|w| w["id_base"].as_str().unwrap_or("").as_bytes() == id)
    {
        return Ok(Err(invalid()));
    }
    Ok(Ok(()))
}

/// get_item().
pub(crate) fn get_item<C: RestContext>(
    ctx: &mut C,
    matched: &Matched,
    q: &crate::params::Query,
) -> Outcome {
    require_plain(q)?;
    let id = matched.param("id").unwrap_or_default().to_vec();
    let Some(widget) = get_widgets(ctx)?
        .into_iter()
        .find(|w| w["id_base"].as_str().unwrap_or("").as_bytes() == id.as_slice())
    else {
        return Ok(Err(invalid()));
    };
    let requested = crate::params::requested_fields(&q.raw)?;
    Ok(Ok(prepare(ctx, widget, requested.as_deref())?))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![
        Handler::new("/wp/v2/widget-types", READABLE, |ctx, c| {
            get_items(ctx, c.query)
        }),
        Handler::new(
            r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"#,
            READABLE,
            |ctx, c| get_item(ctx, c.matched, c.query),
        ),
    ]
}

/// The permission_callback of each endpoint.
pub(crate) fn permissions<C: RestContext>() -> Vec<crate::handlers::Permission<C>> {
    use crate::handlers::{Permission, READABLE};
    vec![
        Permission::new("/wp/v2/widget-types", READABLE, |ctx, _| {
            read_permission(ctx)
        }),
        Permission::new(
            r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"#,
            READABLE,
            |ctx, c| get_item_permission(ctx, c.matched),
        ),
    ]
}
