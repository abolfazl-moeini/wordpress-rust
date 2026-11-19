//! wp-admin/user-edit.php's update action (also profile.php's), with
//! edit_user() and wp_update_user()/wp_insert_user() for an existing user,
//! and wp-admin/user-new.php up to its writes.
//!
//! The edit and add forms print a random initial password (`data-pw`), so
//! their screens refuse until the comparison has a rule for it; so does an
//! update that fails edit_user()'s checks, which re-renders the form.
//! Changes that send mail (password, email) refuse: wp_mail is not ported.
use super::options::{Request, unslash};
use super::page::{self, Admin, lossy};
use super::{Result, require_unhooked, unsupported};
use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_model::meta::{self, MetaType};
use wprs_php::{Key, Value};
use wprs_query::{QueryContext as _, Row};

fn field(row: &Row, name: &str) -> Vec<u8> {
    wprs_feeds::content::field(row, name)
}

fn can(ctx: &mut Ctx, cap: &str, args: &[Value]) -> Result<bool> {
    wprs_auth::capabilities::current_user_can(ctx, cap.as_bytes(), args).map_err(|e| e.to_string())
}

/// PHP addslashes().
fn addslashes(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for b in value {
        match b {
            b'\'' | b'"' | b'\\' => out.extend([b'\\', *b]),
            0 => out.extend(b"\\0"),
            _ => out.push(*b),
        }
    }
    out
}

/// PHP trim()'s default character list.
fn trim(value: &[u8]) -> Vec<u8> {
    wprs_auth::pluggable::php_trim(value).to_vec()
}

fn fmt_err(e: impl std::fmt::Debug) -> String {
    format!("user field filters: {e:?}")
}

/// sanitize_text_field() of a (slashed) string.
fn text_field(ctx: &mut Ctx, value: &[u8]) -> Result<Vec<u8>> {
    match wprs_formatting::text::sanitize_text_field(ctx, Value::String(value.to_vec()))
        .map_err(fmt_err)?
    {
        Value::String(s) => Ok(s),
        _ => unsupported("non-string sanitize_text_field result"),
    }
}

/// wp_filter_kses( $data ) under `$hook`: addslashes( wp_kses( stripslashes() ) ).
fn filter_kses(ctx: &mut Ctx, hook: &str, slashed: &[u8]) -> Result<Vec<u8>> {
    let kept = wprs_formatting::kses::kses_context(
        ctx,
        &unslash(slashed),
        &Value::String(hook.as_bytes().to_vec()),
    )
    .map_err(fmt_err)?;
    Ok(addslashes(&kept))
}

/// The pre_user_{display_name,first_name,last_name,nickname} defaults on a
/// slashed value: sanitize_text_field, wp_filter_kses, _wp_specialchars.
fn pre_user_name(ctx: &mut Ctx, hook: &str, slashed: &[u8]) -> Result<Vec<u8>> {
    require_unhooked(ctx, hook)?;
    let value = text_field(ctx, slashed)?;
    let value = filter_kses(ctx, hook, &value)?;
    wprs_formatting::escaping::specialchars(ctx, &value, &Value::Int(0), &Value::Bool(false), false)
        .map_err(fmt_err)
}

/// The fields a request's $_POST carries, slashed.
fn post(request: &Request, name: &str) -> Result<Option<Vec<u8>>> {
    match request.post.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => unsupported(&format!("array {name} form fields")),
    }
}

/// PHP empty() of a string.
fn empty(value: &[u8]) -> bool {
    value.is_empty() || value == b"0"
}

fn user_row(ctx: &mut Ctx, id: i64) -> Result<Option<Row>> {
    if id <= 0 {
        return Ok(None);
    }
    let p = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!("SELECT * FROM {p}users WHERE ID = {id} LIMIT 1"))
        .map_err(|e| e.to_string())?
        .into_iter()
        .next())
}

/// get_user_meta( $id, $key, true ) as text.
fn meta_text(ctx: &mut Ctx, id: u64, key: &str) -> Result<Vec<u8>> {
    Ok(match page::user_meta(ctx, id, key)? {
        None => Vec::new(),
        Some(Value::String(s)) => s,
        Some(Value::Int(n)) => n.to_string().into_bytes(),
        Some(Value::Bool(false)) => Vec::new(),
        Some(_) => return unsupported(&format!("non-scalar {key} user meta")),
    })
}

/// The values edit_user() collects for an update, slashed as $_POST is.
#[derive(Default)]
struct Edit {
    role: Option<Vec<u8>>,
    user_email: Option<Vec<u8>>,
    user_url: Option<Vec<u8>>,
    first_name: Option<Vec<u8>>,
    last_name: Option<Vec<u8>>,
    nickname: Option<Vec<u8>>,
    display_name: Option<Vec<u8>>,
    description: Option<Vec<u8>>,
    locale: Option<Vec<u8>>,
    rich_editing: Vec<u8>,
    syntax_highlighting: Vec<u8>,
    infinite_scrolling: Vec<u8>,
    admin_color: Vec<u8>,
    show_admin_bar_front: Vec<u8>,
    comment_shortcuts: Vec<u8>,
    use_ssl: bool,
}

/// edit_user( $user_id ) for an existing user: Ok(true) when the update ran.
/// Every branch that would return errors, or that mails, refuses before the
/// first write. Err(response) is a wp_die() page.
fn edit_user(
    ctx: &mut Ctx,
    admin: &mut Admin,
    request: &Request,
    user_id: i64,
    old: &Row,
) -> Result<std::result::Result<(), Response>> {
    for hook in [
        "check_passwords",
        "illegal_user_logins",
        "user_profile_update_errors",
        "user_contactmethods",
        "wp_set_password",
        "send_password_change_email",
        "send_email_change_email",
        "pre_user_login",
        "pre_user_nicename",
        "pre_user_email",
        "pre_user_url",
        "pre_user_description",
        "wp_pre_insert_user_data",
        "insert_user_meta",
        "insert_custom_user_meta",
        "profile_update",
        "clean_user_cache",
        "editable_roles",
        "update_user_metadata",
        "update_user_meta",
        "updated_user_meta",
        "add_user_metadata",
        "add_user_meta",
        "added_user_meta",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut edit = Edit::default();
    let pass1 = post(request, "pass1")?
        .map(|p| trim(&p))
        .unwrap_or_default();
    let pass2 = post(request, "pass2")?
        .map(|p| trim(&p))
        .unwrap_or_default();
    if !pass1.is_empty() || !pass2.is_empty() {
        return unsupported("changing a password from the user edit form (mail is not ported)");
    }
    if let Some(role) = post(request, "role")?
        && admin.can(ctx, "promote_users")?
        && can(ctx, "promote_user", &[Value::Int(user_id)])?
    {
        let new_role = text_field(ctx, &role)?;
        let roles = super::users::editable_roles(ctx)?;
        let known = roles
            .iter()
            .find(|(r, _, _)| r.as_bytes() == new_role.as_slice());
        if !empty(&new_role) && known.is_none() {
            return Ok(Err(super::screens::die(
                ctx,
                admin,
                "Sorry, you are not allowed to give users that role.",
                None,
                403,
            )?));
        }
        let promotes = known.is_some_and(|(_, _, caps)| {
            caps.get(&Key::from_bytes(b"promote_users".to_vec()))
                .is_some_and(Value::to_bool)
        });
        let current = i64::try_from(admin.user_id).map_err(|_| "user IDs past i64")?;
        if current != user_id || promotes {
            edit.role = Some(new_role);
        }
    }
    if let Some(email) = post(request, "email")? {
        let email = unslash(&email);
        if !wprs_formatting::email::is_email(ctx, &email).to_bool() {
            return unsupported("the invalid email error of the user edit form");
        }
        edit.user_email = Some(email);
    }
    if let Some(url) = post(request, "url")? {
        edit.user_url = Some(if empty(&url) || url == b"http://" {
            Vec::new()
        } else {
            let sanitized =
                match wprs_formatting::url::esc_url_raw(ctx, Value::String(url), Value::Null)
                    .map_err(|e| format!("sanitize_url: {e:?}"))?
                {
                    Value::String(s) => s,
                    _ => Vec::new(),
                };
            let protocols = wprs_formatting::protocols::allowed_protocols(ctx)
                .map_err(|e| format!("allowed protocols: {e:?}"))?;
            let lower = sanitized.to_ascii_lowercase();
            let has_protocol = protocols.iter().any(|(_, p)| match p {
                Value::String(p) => {
                    lower.starts_with(&p.to_ascii_lowercase()) && lower.get(p.len()) == Some(&b':')
                }
                _ => false,
            });
            if has_protocol {
                sanitized
            } else {
                [b"http://".as_slice(), &sanitized].concat()
            }
        });
    }
    for (name, slot) in [
        ("first_name", &mut edit.first_name),
        ("last_name", &mut edit.last_name),
        ("nickname", &mut edit.nickname),
        ("display_name", &mut edit.display_name),
    ] {
        if let Some(value) = post(request, name)? {
            *slot = Some(text_field(ctx, &value)?);
        }
    }
    if let Some(description) = post(request, "description")? {
        edit.description = Some(trim(&description));
    }
    if let Some(locale) = post(request, "locale")? {
        let locale = text_field(ctx, &locale)?;
        let locale = match locale.as_slice() {
            b"site-default" => Vec::new(),
            b"" => b"en_US".to_vec(),
            _ => {
                // No languages are installed; installing one is not ported.
                if super::profile::can_install_translations(ctx, admin)? {
                    return unsupported("installing a language pack from the user edit form");
                }
                Vec::new()
            }
        };
        edit.locale = Some(locale);
    }
    let flag = |request: &Request, name: &str, on: &[u8]| -> Result<bool> {
        Ok(post(request, name)?.is_some_and(|v| v == on))
    };
    edit.rich_editing = if flag(request, "rich_editing", b"false")? {
        b"false".to_vec()
    } else {
        b"true".to_vec()
    };
    edit.syntax_highlighting = if flag(request, "syntax_highlighting", b"false")? {
        b"false".to_vec()
    } else {
        b"true".to_vec()
    };
    edit.infinite_scrolling = if flag(request, "infinite_scrolling", b"false")? {
        b"false".to_vec()
    } else {
        b"true".to_vec()
    };
    edit.admin_color = match post(request, "admin_color")? {
        Some(color) => text_field(ctx, &color)?,
        None => b"modern".to_vec(),
    };
    edit.show_admin_bar_front = if post(request, "admin_bar_front")?.is_some() {
        b"true".to_vec()
    } else {
        b"false".to_vec()
    };
    edit.comment_shortcuts = if flag(request, "comment_shortcuts", b"true")? {
        b"true".to_vec()
    } else {
        Vec::new()
    };
    edit.use_ssl = post(request, "use_ssl")?.is_some_and(|v| !empty(&v));
    if edit.use_ssl {
        return unsupported("turning on use_ssl from the user edit form");
    }
    // The nickname check.
    if edit.nickname.as_ref().is_none_or(|n| empty(n)) {
        return unsupported("the empty nickname error of the user edit form");
    }
    // The email checks.
    let old_email = field(old, "user_email");
    let email = edit
        .user_email
        .clone()
        .unwrap_or_else(|| addslashes(&old_email));
    if empty(&email) {
        return unsupported("the empty email error of the user edit form");
    }
    if let Some(owner) = wprs_model::user::email_exists(ctx, &email).map_err(|e| e.to_string())?
        && owner as i64 != user_id
    {
        return unsupported("the email exists error of the user edit form");
    }
    // pre_user_email (trim, sanitize_email, wp_filter_kses) must keep the
    // stored address.
    match wprs_formatting::email::sanitize_email(ctx, &trim(&old_email)) {
        Value::String(clean) if clean == old_email => {}
        _ => return unsupported("updating users whose stored email pre_user_email would change"),
    }
    // wp_update_user(): an email that differs from the slashed stored one
    // sends the email change notice.
    if email != addslashes(&old_email) {
        return unsupported("changing a user's email (mail is not ported)");
    }
    update_user(ctx, user_id, old, &edit)?;
    Ok(Ok(()))
}

/// wp_update_user() then wp_insert_user()'s update branch, for the fields
/// edit_user() sets. `$user` merges the slashed stored fields under the
/// edited ones.
fn update_user(ctx: &mut Ctx, user_id: i64, old: &Row, edit: &Edit) -> Result<()> {
    let uid = u64::try_from(user_id).map_err(|_| "negative user ID")?;
    let stored = |ctx: &mut Ctx, key: &str| -> Result<Vec<u8>> {
        Ok(addslashes(&meta_text(ctx, uid, key)?))
    };
    let login = field(old, "user_login");
    if login.is_empty()
        || !login
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'@' | b'-' | b' '))
    {
        return unsupported("updating users whose login sanitize_user() would change");
    }
    // The nicename: sanitize_user(), sanitize_title() of the stored one.
    let nicename = field(old, "user_nicename");
    if nicename.is_empty()
        || !nicename
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
    {
        return unsupported("updating users whose nicename sanitize_title() would change");
    }
    let p = ctx.table_prefix();
    let taken = ctx
        .query_column(&format!(
            "SELECT ID FROM {p}users WHERE user_nicename = '{}' AND user_login != '{}' LIMIT 1",
            lossy(&wprs_db::esc_sql(&nicename)),
            lossy(&wprs_db::esc_sql(&login))
        ))
        .map_err(|e| e.to_string())?;
    if !taken.is_empty() {
        return unsupported("nicename suffixes on user updates");
    }
    // pre_user_url: wp_strip_all_tags, sanitize_url, wp_filter_kses.
    let raw_url = match &edit.user_url {
        Some(url) => url.clone(),
        None => addslashes(&field(old, "user_url")),
    };
    let url = wprs_formatting::text::strip_all_tags::<std::convert::Infallible>(
        &Value::String(raw_url),
        false,
    )
    .map_err(fmt_err)?;
    let url = match wprs_formatting::url::esc_url_raw(ctx, Value::String(url), Value::Null)
        .map_err(|e| format!("sanitize_url: {e:?}"))?
    {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    let url = filter_kses(ctx, "pre_user_url", &url)?;
    if String::from_utf8_lossy(&url).chars().count() > 100 {
        return unsupported("the user_url_too_long error");
    }
    // Meta values, slashed until update_user_meta() unslashes them.
    let nickname = match &edit.nickname {
        Some(n) if !empty(n) => n.clone(),
        _ => addslashes(&login),
    };
    let nickname = pre_user_name(ctx, "pre_user_nickname", &nickname)?;
    let text = |ctx: &mut Ctx, edited: &Option<Vec<u8>>, key: &str| -> Result<Vec<u8>> {
        let value = match edited {
            Some(v) => v.clone(),
            None => stored(ctx, key)?,
        };
        Ok(if empty(&value) { Vec::new() } else { value })
    };
    let first_name = text(ctx, &edit.first_name, "first_name")?;
    let first_name = pre_user_name(ctx, "pre_user_first_name", &first_name)?;
    let last_name = text(ctx, &edit.last_name, "last_name")?;
    let last_name = pre_user_name(ctx, "pre_user_last_name", &last_name)?;
    let display_name = match &edit.display_name {
        Some(d) if !empty(d) => d.clone(),
        Some(_) => addslashes(&login),
        None => {
            let d = addslashes(&field(old, "display_name"));
            if empty(&d) { addslashes(&login) } else { d }
        }
    };
    let display_name = pre_user_name(ctx, "pre_user_display_name", &display_name)?;
    let description = text(ctx, &edit.description, "description")?;
    let description = filter_kses(ctx, "pre_user_description", &description)?;
    let or_true = |v: &[u8]| {
        if empty(v) {
            b"true".to_vec()
        } else {
            v.to_vec()
        }
    };
    let comment_shortcuts = if empty(&edit.comment_shortcuts) || edit.comment_shortcuts == b"false"
    {
        b"false".to_vec()
    } else {
        b"true".to_vec()
    };
    let admin_color = if empty(&edit.admin_color) {
        b"modern".to_vec()
    } else {
        edit.admin_color.clone()
    };
    let admin_color: Vec<u8> = admin_color
        .into_iter()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'.' | b'-' | b'@'))
        .collect();
    let locale = match &edit.locale {
        Some(l) => l.clone(),
        None => stored(ctx, "locale")?,
    };
    let meta_values: Vec<(&str, Vec<u8>)> = vec![
        ("nickname", nickname),
        ("first_name", first_name),
        ("last_name", last_name),
        ("description", description),
        ("rich_editing", or_true(&edit.rich_editing)),
        ("syntax_highlighting", or_true(&edit.syntax_highlighting)),
        ("infinite_scrolling", or_true(&edit.infinite_scrolling)),
        ("comment_shortcuts", comment_shortcuts),
        ("admin_color", admin_color),
        ("use_ssl", b"0".to_vec()),
        ("show_admin_bar_front", or_true(&edit.show_admin_bar_front)),
        ("locale", locale),
    ];
    // The users row: wp_unslash() of the compacted fields; the email and
    // password are unchanged, so the activation key stays.
    let display_name = unslash(&display_name);
    let url = unslash(&url);
    ctx.query_rows(&format!(
        "UPDATE `{p}users` SET `user_url` = '{}', `display_name` = '{}' WHERE `ID` = {user_id}",
        lossy(&wprs_db::esc_sql(&url)),
        lossy(&wprs_db::esc_sql(&display_name))
    ))
    .map_err(|e| e.to_string())?;
    for (key, value) in meta_values {
        meta::update(
            ctx,
            MetaType::User,
            uid,
            key.as_bytes(),
            Value::String(unslash(&value)),
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(role) = &edit.role {
        wprs_model::user::set_role(ctx, uid, role).map_err(|e| e.to_string())?;
    }
    // profile_update: default_password_nag_edit_user acts only on a
    // password change.
    Ok(())
}

/// user-edit.php (and profile.php through it): the update action, and the
/// die pages a GET reaches before the form.
pub(crate) fn serve(ctx: &mut Ctx, pagenow: &'static str, query: &str) -> Result<Response> {
    let request = Request::parse(ctx, query)?;
    let mut admin = match super::screens::bootstrap(ctx, pagenow, "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    for hook in [
        "personal_options_update",
        "edit_user_profile_update",
        "wp_is_application_passwords_available",
        "wp_is_application_passwords_available_for_user",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let request_text = |name: &str| -> Result<Vec<u8>> {
        match request.request_value(name) {
            None => Ok(Vec::new()),
            Some(Value::String(s)) => Ok(s),
            Some(_) => unsupported(&format!("array {name} arguments")),
        }
    };
    let action = request_text("action")?;
    let action = if empty(&action) {
        Vec::new()
    } else {
        text_field(ctx, &action)?
    };
    let raw_id = request_text("user_id")?;
    let mut user_id = if empty(&raw_id) {
        0
    } else {
        Value::String(raw_id).to_int().abs()
    };
    let current = i64::try_from(admin.user_id).map_err(|_| "user IDs past i64")?;
    let profile = pagenow == "profile.php" || user_id == current;
    if user_id == 0 && profile {
        user_id = current;
    }
    let old = if user_id == 0 {
        None
    } else {
        user_row(ctx, user_id)?
    };
    let Some(old) = old else {
        return super::screens::die(ctx, &admin, "Invalid user ID.", None, 500);
    };
    // sanitize_url( $_REQUEST['wp_http_referer'] ), then remove_query_arg(
    // array( 'update', 'delete_count', 'user_id' ) ).
    let referer = request_text("wp_http_referer")?;
    let referer = if empty(&referer) {
        Vec::new()
    } else {
        let clean =
            match wprs_formatting::url::esc_url_raw(ctx, Value::String(referer), Value::Null)
                .map_err(|e| format!("sanitize_url: {e:?}"))?
            {
                Value::String(s) => s,
                _ => Vec::new(),
            };
        super::terms::remove_args(ctx, &["update", "delete_count", "user_id"], &clean)?
    };
    if profile
        && (request
            .get
            .get(&Key::from_bytes(b"newuseremail".to_vec()))
            .is_some()
            || request
                .get
                .get(&Key::from_bytes(b"dismiss".to_vec()))
                .is_some())
    {
        return unsupported("email change confirmations");
    }
    if action == b"update" {
        if let Some(response) = super::terms::check_admin_referer(
            ctx,
            &admin,
            &request,
            &format!("update-user_{user_id}"),
            "_wpnonce",
        )? {
            return Ok(response);
        }
        if !can(ctx, "edit_user", &[Value::Int(user_id)])? {
            return super::screens::die(
                ctx,
                &admin,
                "Sorry, you are not allowed to edit this user.",
                None,
                500,
            );
        }
        if profile {
            // send_confirmation_on_profile_email (personal_options_update):
            // a different email mails a confirmation.
            if let Some(email) = post(&request, "email")?
                && unslash(&email) != field(&old, "user_email")
            {
                return unsupported("profile email change confirmations (mail is not ported)");
            }
        }
        if let Err(response) = edit_user(ctx, &mut admin, &request, user_id, &old)? {
            return Ok(response);
        }
        // add_query_arg( 'updated', true, get_edit_user_link( $user_id ) ).
        require_unhooked(ctx, "get_edit_user_link")?;
        require_unhooked(ctx, "edit_profile_url")?;
        let link = if user_id == current {
            login::admin_url(ctx, "profile.php", "admin")?
        } else {
            let base = login::admin_url(ctx, "user-edit.php", "admin")?;
            super::terms::add_args(ctx, &[("user_id", Value::Int(user_id))], &base)?
        };
        let mut location = super::terms::add_args(ctx, &[("updated", Value::Bool(true))], &link)?;
        if !referer.is_empty() {
            let encoded = wprs_formatting::query_arg::urlencode(&referer);
            location = super::terms::add_args(
                ctx,
                &[("wp_http_referer", Value::String(encoded))],
                &location,
            )?;
        }
        let headers = page::response_headers(ctx, &admin)?;
        return login::redirect(ctx, headers, location, 302);
    }
    if !can(ctx, "edit_user", &[Value::Int(user_id)])? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to edit this user.",
            None,
            500,
        );
    }
    unsupported("the user edit form for another user (its random data-pw needs a comparison rule)")
}

/// user-new.php: the permission check, then the createuser action up to
/// its writes. Creating a user always sends the admin notification mail
/// (wp_send_new_user_notifications), so it refuses.
pub(crate) fn user_new(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let request = Request::parse(ctx, query)?;
    let admin = match super::screens::bootstrap(ctx, "user-new.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    let mut admin = admin;
    if !admin.can(ctx, "create_users")? {
        return super::terms::permission_die(
            ctx,
            &admin,
            "Sorry, you are not allowed to create users.",
        );
    }
    let action = match request.request_value("action") {
        Some(Value::String(a)) => a,
        Some(_) => return unsupported("array user-new.php actions"),
        None => Vec::new(),
    };
    match action.as_slice() {
        b"adduser" => {
            if let Some(response) = super::terms::check_admin_referer(
                ctx,
                &admin,
                &request,
                "add-user",
                "_wpnonce_add-user",
            )? {
                return Ok(response);
            }
            unsupported("adding an existing user on a single site")
        }
        b"createuser" => {
            if let Some(response) = super::terms::check_admin_referer(
                ctx,
                &admin,
                &request,
                "create-user",
                "_wpnonce_create-user",
            )? {
                return Ok(response);
            }
            if !admin.can(ctx, "create_users")? {
                return super::terms::permission_die(
                    ctx,
                    &admin,
                    "Sorry, you are not allowed to create users.",
                );
            }
            unsupported("creating a user (the new user notification mail is not ported)")
        }
        _ => unsupported("the Add User form (its random data-pw needs a comparison rule)"),
    }
}
