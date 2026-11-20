//! wp-admin/update.php. Installing, upgrading and uploading plugins and
//! themes needs code wprs cannot run or download (SPEC §2.3, §6.21); the
//! installs reachable from the admin fail at the plugins_api()/themes_api()
//! call, which is what WordPress shows with the directory unreachable.
use super::options::Request;
use super::page;
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, Value};

const API_FAILED: &str = "An unexpected error occurred. Something may be wrong with WordPress.org or this server&#8217;s configuration. If you continue to have problems, please try the <a href=\"https://wordpress.org/support/forums/\">support forums</a>.";

fn text(value: Option<Value>) -> Result<Vec<u8>> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(super::options::unslash(&s)),
        Some(_) => unsupported("array update.php arguments"),
    }
}

pub(crate) fn serve(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let request = Request::parse(ctx, query)?;
    let mut admin = match super::screens::bootstrap(ctx, "update.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    let empty = |ctx: &mut Ctx, admin: &super::page::Admin| -> Result<Response> {
        let headers = page::response_headers(ctx, admin)?;
        Ok(Response {
            status: 200,
            headers,
            body: Vec::new(),
        })
    };
    if request
        .get
        .get(&Key::from_bytes(b"action".to_vec()))
        .is_none()
    {
        return empty(ctx, &admin);
    }
    let action = String::from_utf8_lossy(&text(request.request_value("action"))?).into_owned();
    match action.as_str() {
        "install-plugin" | "install-theme" => {
            let plugin = action == "install-plugin";
            let (cap, message) = if plugin {
                (
                    "install_plugins",
                    "Sorry, you are not allowed to install plugins on this site.",
                )
            } else {
                (
                    "install_themes",
                    "Sorry, you are not allowed to install themes on this site.",
                )
            };
            if !admin.can(ctx, cap)? {
                return super::screens::die(ctx, &admin, message, None, 500);
            }
            let slug = if plugin {
                String::from_utf8_lossy(text(request.request_value("plugin"))?.trim_ascii())
                    .into_owned()
            } else {
                // urldecode( $_REQUEST['theme'] ).
                let raw = text(request.request_value("theme"))?;
                String::from_utf8_lossy(&wprs_php::functions::urldecode(&raw)).into_owned()
            };
            let nonce_action = format!(
                "{}_{slug}",
                if plugin {
                    "install-plugin"
                } else {
                    "install-theme"
                }
            );
            if let Some(page) =
                super::terms::check_admin_referer(ctx, &admin, &request, &nonce_action, "_wpnonce")?
            {
                return Ok(page);
            }
            for hook in [
                "plugins_api_args",
                "plugins_api",
                "plugins_api_result",
                "themes_api_args",
                "themes_api",
                "themes_api_result",
                "pre_http_request",
            ] {
                require_unhooked(ctx, hook)?;
            }
            // wp_die( $api ): the blocked request's error.
            super::screens::die(ctx, &admin, API_FAILED, None, 500)
        }
        "update-selected"
        | "upgrade-plugin"
        | "activate-plugin"
        | "upload-plugin"
        | "upgrade-theme"
        | "update-selected-themes"
        | "upload-theme" => unsupported("update.php installs and upgrades"),
        other => {
            require_unhooked(ctx, &format!("update-custom_{other}"))?;
            empty(ctx, &admin)
        }
    }
}
