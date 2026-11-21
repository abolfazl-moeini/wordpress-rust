//! WP_REST_Plugins_Controller for the compiled-in plugin model (SPEC §2.3).
use crate::handlers::{self, Check, Handler, Permission, Validate, Validator, Verdict};
use crate::{
    Matched, Outcome, RestContext, RestError, RestErrorResponse, RestResponse, assoc,
    auth_required_code, can, list, require_unhooked, text,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_theme::classic::hierarchy::{normalize_path, validate_file};

const COLLECTION: &str = "/wp/v2/plugins";
const ITEM: &str = r"/wp/v2/plugins/(?P<plugin>[^.\/]+(?:\/[^.\/]+)?)";
const MANAGE: &str = "Sorry, you are not allowed to manage plugins for this site.";

fn plugin_arg<'a>(args: &'a PhpArray, matched: &'a Matched) -> Option<&'a [u8]> {
    match args.get(&Key::from_bytes(b"plugin".to_vec())) {
        None | Some(Value::Null) => matched.param("plugin"),
        Some(Value::String(file)) => Some(file),
        _ => None,
    }
}

fn basename(file: &[u8]) -> Vec<u8> {
    let normalized = normalize_path(file);
    let start = normalized.iter().position(|&byte| byte != b'/');
    let end = normalized.iter().rposition(|&byte| byte != b'/');
    start
        .zip(end)
        .map_or_else(Vec::new, |(start, end)| normalized[start..=end].to_vec())
}

fn validate_item<C: RestContext>(
    _ctx: &mut C,
    request: &Validate<'_>,
) -> Result<Option<RestResponse>, RestError> {
    if plugin_arg(request.args, request.matched).is_some_and(|file| {
        std::str::from_utf8(file).is_ok()
            && file.iter().any(|byte| !matches!(byte, b'.' | b'/'))
            && validate_file(&basename(file)) == 0
    }) {
        return Ok(None);
    }
    let mut response = RestResponse::new(assoc(vec![
        ("code", text(b"rest_invalid_param")),
        ("message", text(b"Invalid parameter(s): plugin")),
        (
            "data",
            assoc(vec![
                ("status", Value::Int(400)),
                (
                    "params",
                    assoc(vec![("plugin", text(b"Invalid parameter."))]),
                ),
                ("details", list(vec![])),
            ]),
        ),
    ]));
    response.status = 400;
    Ok(Some(response))
}

fn not_found() -> RestErrorResponse {
    RestErrorResponse {
        code: "rest_plugin_not_found",
        message: "Plugin not found.",
        status: 404,
    }
}

fn denied<C: RestContext>(ctx: &C, code: &'static str, message: &'static str) -> RestErrorResponse {
    RestErrorResponse {
        code,
        message,
        status: auth_required_code(ctx),
    }
}

fn list_permission<C: RestContext>(ctx: &mut C, _: &Check<'_>) -> Verdict {
    if !can(ctx, b"activate_plugins", &[])? {
        return Ok(Err(denied(ctx, "rest_cannot_view_plugins", MANAGE)));
    }
    Ok(Ok(()))
}

fn create_permission<C: RestContext>(ctx: &mut C, _: &Check<'_>) -> Verdict {
    if !can(ctx, b"install_plugins", &[])? {
        return Ok(Err(denied(
            ctx,
            "rest_cannot_install_plugin",
            "Sorry, you are not allowed to install plugins on this site.",
        )));
    }
    Ok(Ok(()))
}

fn item_permission<C: RestContext>(
    ctx: &mut C,
    request: &Check<'_>,
    read: bool,
    delete: bool,
) -> Verdict {
    if !can(ctx, b"activate_plugins", &[])? {
        let code = if read {
            "rest_cannot_view_plugin"
        } else {
            "rest_cannot_manage_plugins"
        };
        return Ok(Err(denied(ctx, code, MANAGE)));
    }
    if delete && !can(ctx, b"delete_plugins", &[])? {
        return Ok(Err(denied(
            ctx,
            "rest_cannot_manage_plugins",
            "Sorry, you are not allowed to delete plugins for this site.",
        )));
    }
    let args = if request.args.is_empty() {
        &request.query.raw
    } else {
        request.args
    };
    let Some(file) = plugin_arg(args, request.matched) else {
        return Ok(Err(not_found()));
    };
    let file = crate::string_of(
        wprs_formatting::text::sanitize_text_field(ctx, text(&[file, b".php"].concat()))
            .map_err(|error| RestError::Unsupported(error.to_string()))?,
        "the sanitized plugin name",
    )?;
    if basename(&file) != b"index.php" {
        return Ok(Err(not_found()));
    }
    Ok(Ok(()))
}

fn get_items<C: RestContext>(ctx: &mut C, _: &handlers::Call<'_>) -> Outcome {
    require_unhooked(ctx, "extra_plugin_headers")?;
    Ok(Ok(RestResponse::new(list(vec![]))))
}

fn get_item<C: RestContext>(ctx: &mut C, _: &handlers::Call<'_>) -> Outcome {
    require_unhooked(ctx, "extra_plugin_headers")?;
    Ok(Err(not_found()))
}

pub(crate) fn handlers<C: RestContext>() -> Vec<Handler<C>> {
    vec![
        Handler::new(COLLECTION, handlers::READABLE, get_items::<C>),
        Handler::new(ITEM, handlers::READABLE, get_item::<C>),
    ]
}

pub(crate) fn permissions<C: RestContext>() -> Vec<Permission<C>> {
    vec![
        Permission::new(COLLECTION, handlers::READABLE, list_permission::<C>),
        Permission::new(COLLECTION, handlers::CREATABLE, create_permission::<C>),
        Permission::new(ITEM, handlers::READABLE, |ctx, req| {
            item_permission(ctx, req, true, false)
        }),
        Permission::new(ITEM, handlers::EDITABLE, |ctx, req| {
            item_permission(ctx, req, false, false)
        }),
        Permission::new(ITEM, handlers::DELETABLE, |ctx, req| {
            item_permission(ctx, req, false, true)
        }),
    ]
}

pub(crate) fn validators<C: RestContext>() -> Vec<Validator<C>> {
    vec![Validator::new(ITEM, handlers::READABLE, validate_item::<C>)]
}
