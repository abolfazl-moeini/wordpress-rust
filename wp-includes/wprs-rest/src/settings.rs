//! WP_REST_Settings_Controller::get_item (rest-api/endpoints/
//! class-wp-rest-settings-controller.php) over the core settings registered
//! with show_in_rest: register_initial_settings (option.php) and the
//! site-logo block's site_logo/site_icon registrations on rest_api_init.
use crate::{Outcome, RestContext, RestError, RestErrorResponse, RestResponse, require_unhooked};
use wprs_php::{Key, PhpArray, Value};

enum Type {
    String,
    Integer,
    Boolean,
}

/// A REST-visible setting: (REST name, option name, type, schema default,
/// schema format, schema enum), in registration order.
struct Setting {
    name: &'static str,
    option: &'static str,
    ty: Type,
    default: Option<Value>,
    format: Option<&'static str>,
    choices: &'static [&'static str],
}

fn settings() -> Vec<Setting> {
    let s = |name, option, ty| Setting {
        name,
        option,
        ty,
        default: None,
        format: None,
        choices: &[],
    };
    vec![
        s("title", "blogname", Type::String),
        s("description", "blogdescription", Type::String),
        Setting {
            format: Some("uri"),
            ..s("url", "siteurl", Type::String)
        },
        Setting {
            format: Some("email"),
            ..s("email", "admin_email", Type::String)
        },
        s("timezone", "timezone_string", Type::String),
        s("date_format", "date_format", Type::String),
        s("time_format", "time_format", Type::String),
        s("start_of_week", "start_of_week", Type::Integer),
        Setting {
            default: Some(Value::String(b"en_US".to_vec())),
            ..s("language", "WPLANG", Type::String)
        },
        Setting {
            default: Some(Value::Bool(true)),
            ..s("use_smilies", "use_smilies", Type::Boolean)
        },
        s("default_category", "default_category", Type::Integer),
        s("default_post_format", "default_post_format", Type::String),
        Setting {
            default: Some(Value::Int(10)),
            ..s("posts_per_page", "posts_per_page", Type::Integer)
        },
        s("show_on_front", "show_on_front", Type::String),
        s("page_on_front", "page_on_front", Type::Integer),
        s("page_for_posts", "page_for_posts", Type::Integer),
        Setting {
            choices: &["open", "closed"],
            ..s("default_ping_status", "default_ping_status", Type::String)
        },
        Setting {
            choices: &["open", "closed"],
            ..s(
                "default_comment_status",
                "default_comment_status",
                Type::String,
            )
        },
        s("site_logo", "site_logo", Type::Integer),
        s("site_icon", "site_icon", Type::Integer),
    ]
}

/// get_item_permissions_check: current_user_can( 'manage_options' ).
pub(crate) fn permission<C: RestContext>(
    ctx: &mut C,
) -> Result<Result<(), RestErrorResponse>, RestError> {
    if crate::can(ctx, b"manage_options", &[])? {
        Ok(Ok(()))
    } else {
        Ok(Err(RestErrorResponse {
            code: "rest_forbidden",
            message: "Sorry, you are not allowed to do that.",
            status: crate::auth_required_code(ctx),
        }))
    }
}

/// rest_is_integer's numeric check and value.
fn integer(value: &Value) -> Option<i64> {
    let number = match value {
        Value::Int(n) => return Some(*n),
        Value::Float(f) => *f,
        Value::String(_) => match value.numeric_value()? {
            Value::Int(n) => return Some(n),
            Value::Float(f) => f,
            _ => return None,
        },
        _ => return None,
    };
    (number.round() == number).then_some(number as i64)
}

/// WP_REST_Settings_Controller::prepare_value: null unless the value
/// validates against the schema, then rest_sanitize_value_from_schema.
fn prepare_value<C: RestContext>(
    ctx: &mut C,
    value: Value,
    setting: &Setting,
) -> Result<Value, RestError> {
    Ok(match setting.ty {
        Type::Integer => match integer(&value) {
            Some(n) => Value::Int(n),
            None => Value::Null,
        },
        Type::Boolean => match &value {
            Value::Bool(b) => Value::Bool(*b),
            Value::Int(0) => Value::Bool(false),
            Value::Int(1) => Value::Bool(true),
            Value::String(s) => match s.to_ascii_lowercase().as_slice() {
                b"true" | b"1" => Value::Bool(true),
                b"false" | b"0" => Value::Bool(false),
                _ => Value::Null,
            },
            _ => Value::Null,
        },
        Type::String => {
            let Value::String(text) = value else {
                return Ok(Value::Null);
            };
            if !setting.choices.is_empty() && !setting.choices.iter().any(|c| c.as_bytes() == text)
            {
                return Ok(Value::Null);
            }
            match setting.format {
                Some("email") => {
                    if !wprs_formatting::email::is_email(ctx, &text).to_bool() {
                        return Ok(Value::Null);
                    }
                    // sanitize_email() validates, so sanitize_text_field runs.
                    wprs_formatting::text::sanitize_text_field(ctx, Value::String(text))
                        .map_err(|e| RestError::Unsupported(e.to_string()))?
                }
                Some(_) => {
                    let url =
                        wprs_formatting::url::sanitize_url(ctx, Value::String(text), Value::Null)
                            .map_err(|e| RestError::Unsupported(e.to_string()))?;
                    match url {
                        Value::String(_) => url,
                        _ => return crate::unsupported("non-string sanitize_url result"),
                    }
                }
                None => Value::String(text),
            }
        }
    })
}

/// WP_REST_Settings_Controller::get_item.
pub(crate) fn get_item<C: RestContext>(ctx: &mut C) -> Outcome {
    require_unhooked(ctx, "rest_pre_get_setting")?;
    require_unhooked(ctx, "register_setting_args")?;
    let mut data = PhpArray::new();
    for setting in settings() {
        // get_option( $option, $schema['default'] ).
        let value = wprs_options::get(
            ctx,
            setting.option,
            Some(setting.default.clone().unwrap_or(Value::Null)),
        )?;
        let value = prepare_value(ctx, value, &setting)?;
        data.insert(Key::from_bytes(setting.name.as_bytes().to_vec()), value);
    }
    Ok(Ok(RestResponse::new(Value::Array(data))))
}
