//! wp-admin/options-privacy.php (Settings > Privacy): the settings tab and
//! its set-privacy-page action. Creating the policy page (its default
//! content) and the policy guide tab refuse.
use super::options::Request;
use super::page::{Admin, esc_url, option};
use super::profile::nonce_field;
use super::{Result, require_unhooked, unsupported};
use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_php::Value;
use wprs_query::{QueryContext as _, Row};

fn field(row: &Row, name: &str) -> Vec<u8> {
    wprs_feeds::content::field(row, name)
}

fn post_row(ctx: &mut Ctx, id: i64) -> Result<Option<Row>> {
    if id <= 0 {
        return Ok(None);
    }
    let p = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!("SELECT * FROM {p}posts WHERE ID = {id} LIMIT 1"))
        .map_err(|e| e.to_string())?
        .into_iter()
        .next())
}

/// options-privacy.php up to admin-header.php. Err(response) is a die page.
pub(crate) fn prepare(
    ctx: &mut Ctx,
    admin: &mut Admin,
    query: &str,
) -> Result<std::result::Result<(), Response>> {
    let request = Request::parse(ctx, query)?;
    if !admin.can(ctx, "manage_privacy_options")? {
        return Ok(Err(super::screens::die(
            ctx,
            admin,
            "Sorry, you are not allowed to manage privacy options on this site.",
            None,
            500,
        )?));
    }
    if let Some((key, _)) = request.get.iter().next() {
        if matches!(key, wprs_php::Key::String(k) if k == b"tab") {
            return unsupported("the privacy policy guide");
        }
        return unsupported("options-privacy.php with query arguments");
    }
    for hook in ["wp_dropdown_pages", "get_pages", "list_pages", "page_link"] {
        require_unhooked(ctx, hook)?;
    }
    admin.title = "Privacy".into();
    admin.admin_body_class = " privacy-settings ".into();
    admin.screen.help_tabs.push((
        "overview".into(),
        "Overview".into(),
        "<p>The Privacy screen lets you either build a new privacy-policy page or choose one you already have to show.</p><p>This screen includes suggestions to help you write your own privacy policy. However, it is your responsibility to use these resources correctly, to provide the information required by your privacy policy, and to keep this information current and accurate.</p>".into(),
    ));
    admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/settings-privacy-screen/\">Documentation on Privacy Settings</a></p>".into();
    let action = match request
        .post
        .get(&wprs_php::Key::from_bytes(b"action".to_vec()))
    {
        None => Vec::new(),
        Some(Value::String(a)) => a.clone(),
        Some(_) => return unsupported("array privacy actions"),
    };
    if !action.is_empty() {
        if !action
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return unsupported("privacy actions outside plain identifiers");
        }
        let action = super::page::lossy(&action);
        if let Some(response) =
            super::terms::check_admin_referer(ctx, admin, &request, &action, "_wpnonce")?
        {
            return Ok(Err(response));
        }
        match action.as_str() {
            "set-privacy-page" => set_privacy_page(ctx, admin, &request)?,
            "create-privacy-page" => {
                return create_privacy_page(ctx, admin).map(Err);
            }
            _ => {}
        }
    }
    // A selected page that is missing or trashed.
    let id = option(ctx, "wp_page_for_privacy_policy")?.to_int();
    if id != 0 {
        match post_row(ctx, id)? {
            None => admin.settings_errors.push((
                "page_for_privacy_policy".into(),
                "The currently selected Privacy Policy page does not exist. Please create or select a new page.".into(),
                "error".into(),
            )),
            Some(page) if field(&page, "post_status") == b"trash" => admin.settings_errors.push((
                "page_for_privacy_policy".into(),
                "The currently selected Privacy Policy page is in the Trash. Please create or select a new Privacy Policy page or <a href=\"edit.php?post_status=trash&post_type=page\">restore the current page</a>.".into(),
                "error".into(),
            )),
            Some(_) => {}
        }
    }
    admin.parent_file = "options-general.php".into();
    admin.enqueue_script("privacy-tools")?;
    Ok(Ok(()))
}

/// The set-privacy-page action.
fn set_privacy_page(ctx: &mut Ctx, admin: &mut Admin, request: &Request) -> Result<()> {
    let previous = option(ctx, "wp_page_for_privacy_policy")?.to_int();
    let id = match request.request_value("page_for_privacy_policy") {
        Some(Value::String(v)) => Value::String(v).to_int(),
        Some(_) => return unsupported("array privacy page arguments"),
        None => 0,
    };
    require_unhooked(ctx, "update_option_wp_page_for_privacy_policy")?;
    wprs_options::update(
        ctx,
        "wp_page_for_privacy_policy",
        Value::Int(id),
        &Value::Null,
    )
    .map_err(|e| e.to_string())?;
    let (message, kind) = if id != 0 {
        // The "update your menus" variant needs current_theme_supports(
        // 'menus' ), which the bundled block themes never declare.
        ("Privacy Policy page updated successfully.", "success")
    } else if previous != 0 {
        ("Privacy Policy page removed.", "success")
    } else {
        ("No Privacy Policy page is currently set.", "info")
    };
    admin.settings_errors.push((
        "page_for_privacy_policy".into(),
        message.into(),
        kind.into(),
    ));
    Ok(())
}

/// options-privacy.php after admin-header.php.
pub(crate) fn render(ctx: &mut Ctx) -> Result<String> {
    let settings = login::admin_url(ctx, "options-privacy.php", "admin")?;
    let settings = esc_url(ctx, &settings)?;
    let guide = login::admin_url(ctx, "options-privacy.php?tab=policyguide", "admin")?;
    let guide = esc_url(ctx, &guide)?;
    let mut out = format!(
        "<div class=\"privacy-settings-header\">\n\t<div class=\"privacy-settings-title-section\">\n\t\t<h1>\n\t\t\tPrivacy\t\t</h1>\n\t</div>\n\n\t<nav class=\"privacy-settings-tabs-wrapper hide-if-no-js\" aria-label=\"Secondary menu\">\n\t\t<a href=\"{settings}\" class=\"privacy-settings-tab active\" aria-current=\"true\">\n\t\t\tSettings\t\t</a>\n\n\t\t<a href=\"{guide}\" class=\"privacy-settings-tab\">\n\t\t\tPolicy Guide\t\t</a>\n\t</nav>\n</div>\n\n<hr class=\"wp-header-end\">\n\n<div class=\"notice notice-error hide-if-js\"><p>The Privacy Settings require JavaScript.</p></div>\n<div class=\"privacy-settings-body hide-if-no-js\">\n\t<h2>Privacy Settings</h2>\n\t<p>\n\t\tAs a website owner, you may need to follow national or international privacy laws. For example, you may need to create and display a privacy policy.\t\tIf you already have a Privacy Policy page, please select it below. If not, please create one.\t</p>\n\t<p>\n\t\tThe new page will include help and suggestions for your privacy policy.\t\tHowever, it is your responsibility to use those resources correctly, to provide the information that your privacy policy requires, and to keep that information current and accurate.\t</p>\n\t<p>\n\t\tAfter your Privacy Policy page is set, you should edit it.\t\tYou should also review your privacy policy from time to time, especially after installing or updating any themes or plugins. There may be changes or new suggested information for you to consider adding to your policy.\t</p>\n\t<p>\n\t\t"
    );
    let id = option(ctx, "wp_page_for_privacy_policy")?.to_int();
    let page = if id != 0 { post_row(ctx, id)? } else { None };
    let exists = page
        .as_ref()
        .is_some_and(|p| field(p, "post_status") != b"trash");
    if let Some(page) = page.filter(|_| exists) {
        let edit = login::admin_url(ctx, "post.php", "admin")?;
        let edit = super::terms::add_args(
            ctx,
            &[
                ("post", Value::Int(id)),
                ("action", Value::String(b"edit".to_vec())),
            ],
            &edit,
        )?;
        let edit = esc_url(ctx, &edit)?;
        let view = wprs_feeds::content::get_permalink(ctx, &page).map_err(|e| e.to_string())?;
        let view = esc_url(ctx, &view)?;
        let verb = if field(&page, "post_status") == b"publish" {
            "view"
        } else {
            "preview"
        };
        out.push_str(&format!("\t\t\t\t<strong>\n\t\t\t\t<a href=\"{edit}\">Edit</a> or <a href=\"{view}\">{verb}</a> your Privacy Policy page content.\t\t\t\t</strong>\n\t\t\t"));
    }
    out.push_str(&format!("Need help putting together your new Privacy Policy page? <a href=\"{guide}\" >Check out the privacy policy guide</a> for recommendations on what content to include, along with policies suggested by your plugins and theme.\t</p>\n\t<hr>\n\t"));
    let p = ctx.table_prefix();
    let has_pages = !ctx
        .query_column(&format!("SELECT ID FROM {p}posts WHERE post_type = 'page' AND (post_status = 'publish' OR post_status = 'draft') LIMIT 1"))
        .map_err(|e| e.to_string())?
        .is_empty();
    let label = if has_pages {
        "Create a new Privacy Policy page"
    } else {
        "There are no pages."
    };
    let create_nonce = nonce_field(ctx, "create-privacy-page", "_wpnonce")?;
    out.push_str(&format!("\t<table class=\"form-table tools-privacy-policy-page\" role=\"presentation\">\n\t\t<tr>\n\t\t\t<th scope=\"row\">\n\t\t\t\t<label for=\"create-page\">\n\t\t\t\t{label}\t\t\t\t</label>\n\t\t\t</th>\n\t\t\t<td>\n\t\t\t\t<form class=\"wp-create-privacy-page\" method=\"post\">\n\t\t\t\t\t<input type=\"hidden\" name=\"action\" value=\"create-privacy-page\" />\n\t\t\t\t\t{create_nonce}<input type=\"submit\" name=\"submit\" id=\"create-page\" class=\"button\" value=\"Create\"  />\t\t\t\t</form>\n\t\t\t</td>\n\t\t</tr>\n\t\t"));
    if has_pages {
        let label = if exists {
            "Change your Privacy Policy page"
        } else {
            "Select a Privacy Policy page"
        };
        let options = super::edit::page_options_with_status(
            ctx,
            "post_title ASC",
            id,
            &["draft", "publish"],
        )?;
        let set_nonce = nonce_field(ctx, "set-privacy-page", "_wpnonce")?;
        out.push_str(&format!("\t\t<tr>\n\t\t\t<th scope=\"row\">\n\t\t\t\t<label for=\"page_for_privacy_policy\">\n\t\t\t\t\t{label}\t\t\t\t</label>\n\t\t\t</th>\n\t\t\t<td>\n\t\t\t\t<form method=\"post\">\n\t\t\t\t\t<input type=\"hidden\" name=\"action\" value=\"set-privacy-page\" />\n\t\t\t\t\t<select name='page_for_privacy_policy' id='page_for_privacy_policy'>\n\t<option value=\"0\">&mdash; Select &mdash;</option>\n{options}</select>\n{set_nonce}<input type=\"submit\" name=\"submit\" id=\"set-page\" class=\"button button-primary\" value=\"Use This Page\"  />\t\t\t\t</form>\n\t\t\t</td>\n\t\t</tr>\n\t\t\t"));
    }
    out.push_str("</table>\n</div>\n\n");
    Ok(out)
}

/// The create-privacy-page action: a draft page with the default policy
/// content, then the editor. A failed insert is not ported.
fn create_privacy_page(ctx: &mut Ctx, admin: &mut Admin) -> Result<Response> {
    for hook in [
        "wp_get_default_privacy_policy_content",
        "bloginfo_url",
        "home_url",
    ] {
        require_unhooked(ctx, hook)?;
    }
    // get_bloginfo( 'url', 'display' ): home_url() through the bloginfo
    // display filters, which leave a plain site URL unchanged.
    let home = super::page::option_bytes(ctx, "home")?;
    if !home
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || b":/.-_".contains(b))
    {
        return unsupported("privacy policy content for site URLs the display filters change");
    }
    let content = wprs_admin::upgrade::default_privacy_policy_content(&home);
    let author = i64::try_from(admin.user_id).map_err(|_| "user IDs past i64")?;
    let Some(id) = wprs_rest::wp_insert_draft_page(ctx, author, b"Privacy Policy", &content)
        .map_err(|e| e.to_string())?
    else {
        return unsupported("the privacy page creation error");
    };
    require_unhooked(ctx, "update_option_wp_page_for_privacy_policy")?;
    wprs_options::update(
        ctx,
        "wp_page_for_privacy_policy",
        Value::Int(id),
        &Value::Null,
    )
    .map_err(|e| e.to_string())?;
    let location = login::admin_url(ctx, &format!("post.php?post={id}&action=edit"), "admin")?;
    let headers = super::page::response_headers(ctx, admin)?;
    login::redirect(ctx, headers, location, 302)
}
