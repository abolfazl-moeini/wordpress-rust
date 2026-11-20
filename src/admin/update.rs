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
        "upgrade-plugin" | "upgrade-theme" => {
            let plugin = action == "upgrade-plugin";
            let (cap, slug) = if plugin {
                (
                    "update_plugins",
                    String::from_utf8_lossy(text(request.request_value("plugin"))?.trim_ascii())
                        .into_owned(),
                )
            } else {
                let raw = text(request.request_value("theme"))?;
                (
                    "update_themes",
                    String::from_utf8_lossy(&wprs_php::functions::urldecode(&raw)).into_owned(),
                )
            };
            if !admin.can(ctx, cap)? {
                let message = if plugin {
                    "Sorry, you are not allowed to update plugins for this site."
                } else {
                    "Sorry, you are not allowed to update themes for this site."
                };
                return super::screens::die(ctx, &admin, message, None, 500);
            }
            let nonce_action = format!("{action}_{slug}");
            if let Some(page) =
                super::terms::check_admin_referer(ctx, &admin, &request, &nonce_action, "_wpnonce")?
            {
                return Ok(page);
            }
            // WP_Upgrader::init(): schedule_temp_backup_cleanup().
            if super::cron::next_scheduled(ctx, "wp_delete_temp_updater_backups")?.is_none() {
                super::cron::schedule_event_at(ctx, 0, "weekly", "wp_delete_temp_updater_backups")?;
            }
            // Plugin_Upgrader::upgrade() / Theme_Upgrader::upgrade(): no
            // stored offer for the item, so the skin reports up_to_date.
            let transient = if plugin {
                "update_plugins"
            } else {
                "update_themes"
            };
            let stored =
                wprs_options::site_transients::get(ctx, transient).map_err(|e| e.to_string())?;
            let offered = super::themes::stored_object(&stored).is_some_and(|(_, p)| {
                matches!(p.get(&Key::from_bytes(b"response".to_vec())), Some(Value::Array(r)) if r.get(&Key::from_bytes(slug.as_bytes().to_vec())).is_some())
            });
            if offered {
                return unsupported("update.php upgrades of items with a stored offer");
            }
            for hook in [
                "update_plugin_complete_actions",
                "update_theme_complete_actions",
                "upgrader_pre_download",
            ] {
                require_unhooked(ctx, hook)?;
            }
            let (title, kind, page_file, page_label) = if plugin {
                (
                    "Update Plugin",
                    "plugin",
                    "plugins.php",
                    "Go to Plugins page",
                )
            } else {
                ("Update Theme", "theme", "themes.php", "Go to Themes page")
            };
            admin.title = title.into();
            admin.parent_file = page_file.into();
            admin.submenu_file = Some(page_file.into());
            admin.enqueue_script("updates")?;
            super::themes::update_settings(ctx, &mut admin)?;
            let menu_html = super::menu::output(ctx, &mut admin)?;
            let mut body = page::header(ctx, &mut admin, &menu_html)?;
            let url = crate::login::admin_url(ctx, page_file, "admin")?;
            let link = page::esc_url(ctx, &url)?;
            body.extend(format!("<div class=\"wrap\"><h1>{title}</h1><p>The {kind} is at the latest version.</p>\n<p><a href=\"{link}\" target=\"_parent\">{page_label}</a></p>\n\n").into_bytes());
            body.extend(page::footer(ctx, &mut admin)?);
            let headers = page::response_headers(ctx, &admin)?;
            Ok(Response {
                status: 200,
                headers,
                body,
            })
        }
        "activate-plugin" => {
            if !admin.can(ctx, "update_plugins")? {
                return super::screens::die(
                    ctx,
                    &admin,
                    "Sorry, you are not allowed to update plugins for this site.",
                    None,
                    500,
                );
            }
            let slug = String::from_utf8_lossy(text(request.request_value("plugin"))?.trim_ascii())
                .into_owned();
            if let Some(page) = super::terms::check_admin_referer(
                ctx,
                &admin,
                &request,
                &format!("activate-plugin_{slug}"),
                "_wpnonce",
            )? {
                return Ok(page);
            }
            let has = |name: &str| {
                request
                    .get
                    .get(&Key::from_bytes(name.as_bytes().to_vec()))
                    .is_some()
            };
            if has("failure") {
                // The frame includes the plugin file with display_errors on.
                return unsupported("the plugin reactivation failure frame");
            }
            if has("success") {
                admin.drop_admin_bar(ctx);
                admin.enqueue_script("wp-a11y")?;
                let mut body = page::iframe_header(ctx, &mut admin, "Plugin Reactivation")?;
                body.extend_from_slice(b"<p>Plugin reactivated successfully.</p>");
                body.extend(page::iframe_footer(ctx, &mut admin)?);
                let headers = page::response_headers(ctx, &admin)?;
                return Ok(Response {
                    status: 200,
                    headers,
                    body,
                });
            }
            // activate_plugin() of a plugin that is not installed fails
            // validate_plugin(); the success redirect follows either way.
            if super::page::option(ctx, "active_plugins")?.to_bool() {
                return unsupported("active plugins");
            }
            let token = String::from_utf8_lossy(&text(
                request
                    .get
                    .get(&Key::from_bytes(b"_wpnonce".to_vec()))
                    .cloned(),
            )?)
            .into_owned();
            let encoded =
                String::from_utf8_lossy(&wprs_formatting::query_arg::urlencode(slug.as_bytes()))
                    .into_owned();
            let location = crate::login::admin_url(
                ctx,
                &format!(
                    "update.php?action=activate-plugin&success=true&plugin={encoded}&_wpnonce={token}"
                ),
                "admin",
            )?;
            let headers = page::response_headers(ctx, &admin)?;
            crate::login::redirect(ctx, headers, location, 302)
        }
        "upload-plugin" | "upload-theme" => {
            let plugin = action == "upload-plugin";
            let (cap, nonce_action) = if plugin {
                ("upload_plugins", "plugin-upload")
            } else {
                ("upload_themes", "theme-upload")
            };
            if !admin.can(ctx, cap)? {
                let message = if plugin {
                    "Sorry, you are not allowed to install plugins on this site."
                } else {
                    "Sorry, you are not allowed to install themes on this site."
                };
                return super::screens::die(ctx, &admin, message, None, 500);
            }
            if let Some(page) =
                super::terms::check_admin_referer(ctx, &admin, &request, nonce_action, "_wpnonce")?
            {
                return Ok(page);
            }
            // File_Upload_Upgrader: a zip would install code wprs cannot run
            // (PHP plugins) or load (themes are compiled in).
            let multipart = ctx
                .rest_body
                .1
                .as_ref()
                .is_some_and(|t| t.starts_with(b"multipart/"));
            if multipart
                || request
                    .get
                    .get(&Key::from_bytes(b"package".to_vec()))
                    .is_some()
            {
                return unsupported("installing uploaded plugins and themes");
            }
            super::screens::die(ctx, &admin, "Please select a file", None, 500)
        }
        "upload-plugin-cancel-overwrite" | "upload-theme-cancel-overwrite" => {
            let plugin = action == "upload-plugin-cancel-overwrite";
            let cap = if plugin {
                "upload_plugins"
            } else {
                "upload_themes"
            };
            if !admin.can(ctx, cap)? {
                let message = if plugin {
                    "Sorry, you are not allowed to install plugins on this site."
                } else {
                    "Sorry, you are not allowed to install themes on this site."
                };
                return super::screens::die(ctx, &admin, message, None, 500);
            }
            let nonce_action = if plugin {
                "plugin-upload-cancel-overwrite"
            } else {
                "theme-upload-cancel-overwrite"
            };
            if let Some(page) =
                super::terms::check_admin_referer(ctx, &admin, &request, nonce_action, "_wpnonce")?
            {
                return Ok(page);
            }
            if request
                .get
                .get(&Key::from_bytes(b"package".to_vec()))
                .is_some_and(|v| v.to_bool())
            {
                return unsupported("cancelling an uploaded package");
            }
            let location = crate::login::admin_url(
                ctx,
                if plugin {
                    "plugin-install.php"
                } else {
                    "theme-install.php"
                },
                "admin",
            )?;
            let headers = page::response_headers(ctx, &admin)?;
            crate::login::redirect(ctx, headers, location, 302)
        }
        "update-selected" | "update-selected-themes" => {
            unsupported("bulk update frames (iframe_header and the bulk upgrader skins)")
        }
        other => {
            require_unhooked(ctx, &format!("update-custom_{other}"))?;
            empty(ctx, &admin)
        }
    }
}
