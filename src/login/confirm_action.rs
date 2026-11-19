//! wp-login.php?action=confirmaction: a personal data request's emailed
//! confirmation link. wp_validate_user_request_key(), the
//! user_request_action_confirmed action's two core callbacks
//! (_wp_privacy_account_request_confirmed and
//! _wp_privacy_send_request_confirmation_notification, the "Action
//! Confirmed" email to the site administrator) and the confirmation page.
use super::{Ctx, Login, Result, WpError, die_page, option_bytes, require_unhooked, unsupported};
use wprs_feeds::Response;
use wprs_php::{Key, Value};

/// Callbacks on these would change the outcome; refused before any write.
const HOOKS: &[&str] = &[
    "user_request_key_expiration",
    "user_request_action_confirmed",
    "user_request_action_confirmed_message",
    "user_request_action_description",
    "user_request_confirmed_email_to",
    "user_request_confirmed_email_subject",
    "user_confirmed_action_email_content",
    "user_request_confirmed_email_content",
    "user_request_confirmed_email_headers",
];

/// wp_die( $message ): the default handler's 500 page.
fn die(ctx: &mut Ctx, message: &[u8], headers: Vec<(String, String)>) -> Result<Response> {
    let body = [
        b"<div class=\"wp-die-message\">".as_slice(),
        message,
        b"</div>",
    ]
    .concat();
    die_page(ctx, b"WordPress &rsaquo; Error", &body, 500, headers)
}

fn rest(error: wprs_rest::RestError) -> String {
    error.to_string()
}

/// wp_user_request_action_description( $action_name ).
fn action_description(action: &[u8]) -> Vec<u8> {
    match action {
        b"export_personal_data" => b"Export Personal Data".to_vec(),
        b"remove_personal_data" => b"Erase Personal Data".to_vec(),
        other => [b"Confirm the \"".as_slice(), other, b"\" action"].concat(),
    }
}

/// user.php::wp_validate_user_request_key(): Err is the WP_Error message.
fn validate_key(
    ctx: &mut Ctx,
    request: Option<&wprs_rest::UserRequest>,
    key: &[u8],
) -> Result<std::result::Result<(), &'static [u8]>> {
    // wp_validate_user_request_key() reads $request->confirm_key before its
    // `! $request` check, so a missing request emits PHP warnings ahead of
    // the error page; that output is not ported.
    let Some(request) = request else {
        return unsupported("confirmaction for a missing request (PHP warnings)");
    };
    if request.confirm_key.is_empty() || request.modified_timestamp == 0 {
        return Ok(Err(b"Invalid personal data request."));
    }
    if !matches!(
        request.status.as_slice(),
        b"request-pending" | b"request-failed"
    ) {
        return Ok(Err(b"This personal data request has expired."));
    }
    if key.is_empty() || key == b"0" {
        return Ok(Err(
            b"The confirmation key is missing from this personal data request.",
        ));
    }
    // apply_filters( 'user_request_key_expiration', DAY_IN_SECONDS ): refused
    // when hooked, so the default.
    let expiration = request.modified_timestamp + 86_400;
    if wprs_auth::fast_hash::wp_verify_fast_hash(key, &request.confirm_key) != Some(true) {
        return Ok(Err(
            b"The confirmation key is invalid for this personal data request.",
        ));
    }
    if wprs_auth::cookie::AuthContext::now(ctx) > expiration {
        return Ok(Err(
            b"The confirmation key has expired for this personal data request.",
        ));
    }
    Ok(Ok(()))
}

/// user.php::_wp_privacy_send_request_confirmation_notification( $request_id ).
fn send_confirmation_notification(ctx: &mut Ctx, id: i64) -> Result<()> {
    use wprs_mail::notify::{Quotes, wp_specialchars_decode};
    let Some(request) = wprs_rest::get_user_request(ctx, id).map_err(rest)? else {
        return Ok(());
    };
    if request.status != b"request-confirmed" {
        return Ok(());
    }
    if wprs_rest::user_request_admin_notified(ctx, id).map_err(rest)? {
        return Ok(());
    }
    // $manage_url is unset (an undefined-variable notice, then '') for
    // other action names.
    let manage_url = match request.action_name.as_slice() {
        b"export_personal_data" => super::admin_url(ctx, "export-personal-data.php", "admin")?,
        b"remove_personal_data" => super::admin_url(ctx, "erase-personal-data.php", "admin")?,
        _ => return unsupported("confirmation notices for custom request actions"),
    };
    let description = action_description(&request.action_name);
    // get_site_option( 'admin_email' ) on a single site.
    let admin_email = option_bytes(ctx, "admin_email")?;
    let sitename = wp_specialchars_decode(&option_bytes(ctx, "blogname")?, Quotes::Both);
    let siteurl = super::home_url(ctx, "")?;
    let subject = [
        b"[".as_slice(),
        &sitename,
        b"] Action Confirmed: ",
        &description,
    ]
    .concat();
    let sanitize_url = |ctx: &mut Ctx, url: &[u8]| -> Result<Vec<u8>> {
        match wprs_formatting::url::sanitize_url(ctx, Value::String(url.to_vec()), Value::Null) {
            Ok(Value::String(url)) => Ok(url),
            Ok(_) => unsupported("non-string sanitize_url result"),
            Err(error) => Err(format!("sanitize_url: {error:?}")),
        }
    };
    let manage_url = sanitize_url(ctx, &manage_url)?;
    let siteurl = sanitize_url(ctx, &siteurl)?;
    let content = b"Howdy,\n\nA user data privacy request has been confirmed on ###SITENAME###:\n\nUser: ###USER_EMAIL###\nRequest: ###DESCRIPTION###\n\nYou can view and manage these data privacy requests here:\n\n###MANAGE_URL###\n\nRegards,\nAll at ###SITENAME###\n###SITEURL###".to_vec();
    let content = str_replace(content, b"###SITENAME###", &sitename);
    let content = str_replace(content, b"###USER_EMAIL###", &request.email);
    let content = str_replace(content, b"###DESCRIPTION###", &description);
    let content = str_replace(content, b"###MANAGE_URL###", &manage_url);
    let content = str_replace(content, b"###SITEURL###", &siteurl);
    let sent = wprs_mail::wp_mail(
        ctx,
        Value::String(admin_email),
        Value::String(subject),
        Value::String(content),
        Value::String(Vec::new()),
        Value::Array(wprs_php::PhpArray::new()),
    )
    .map_err(|e| e.to_string())?;
    if sent.to_bool() {
        wprs_rest::mark_user_request_admin_notified(ctx, id).map_err(rest)?;
    }
    Ok(())
}

/// str_replace() of one byte string.
fn str_replace(text: Vec<u8>, needle: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(needle) {
            out.extend_from_slice(with);
            i += needle.len();
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

/// _wp_privacy_account_request_confirmed_message( $request_id ).
fn confirmed_message(request: Option<&wprs_rest::UserRequest>) -> Vec<u8> {
    match request.map(|r| r.action_name.as_slice()) {
        Some(b"export_personal_data") => b"<p class=\"success\">Thanks for confirming your export request.</p><p>The site administrator has been notified. You will receive a link to download your export via email when they fulfill your request.</p>".to_vec(),
        Some(b"remove_personal_data") => b"<p class=\"success\">Thanks for confirming your erasure request.</p><p>The site administrator has been notified. You will receive an email confirmation when they erase your data.</p>".to_vec(),
        _ => b"<p class=\"success\">Action has been confirmed.</p><p>The site administrator has been notified and will fulfill your request as soon as possible.</p>".to_vec(),
    }
}

impl Login {
    /// wp-login.php `case 'confirmaction'`: Some is a wp_die response, None
    /// means the page was written to `self.out`.
    pub(super) fn confirm_action(
        &mut self,
        ctx: &mut Ctx,
        headers: Vec<(String, String)>,
    ) -> Result<Option<Response>> {
        for hook in HOOKS {
            require_unhooked(ctx, hook)?;
        }
        let key = |name: &str| Key::from_bytes(name.as_bytes().to_vec());
        let Some(request_id) = self.query_get.get(&key("request_id")).cloned() else {
            return die(ctx, b"Missing request ID.", headers).map(Some);
        };
        let Some(confirm_key) = self.query_get.get(&key("confirm_key")).cloned() else {
            return die(ctx, b"Missing confirm key.", headers).map(Some);
        };
        let (Value::String(request_id), Value::String(confirm_key)) = (request_id, confirm_key)
        else {
            return unsupported("array confirmaction arguments");
        };
        // (int) $_GET['request_id'], then absint() in the validator.
        let id = Value::String(request_id).to_int().abs();
        // sanitize_text_field( wp_unslash( $_GET['confirm_key'] ) ).
        let confirm_key = wprs_formatting::comment::stripslashes(&confirm_key);
        let confirm_key =
            match wprs_formatting::text::sanitize_text_field(ctx, Value::String(confirm_key)) {
                Ok(Value::String(key)) => key,
                Ok(_) => return unsupported("non-string sanitize_text_field result"),
                Err(error) => return Err(format!("sanitize_text_field: {error:?}")),
            };
        let request = wprs_rest::get_user_request(ctx, id).map_err(rest)?;
        if let Err(message) = validate_key(ctx, request.as_ref(), &confirm_key)? {
            return die(ctx, message, headers).map(Some);
        }
        // do_action( 'user_request_action_confirmed', $request_id ).
        wprs_rest::wp_privacy_account_request_confirmed(ctx, id).map_err(rest)?;
        send_confirmation_notification(ctx, id)?;
        let request = wprs_rest::get_user_request(ctx, id).map_err(rest)?;
        let message = confirmed_message(request.as_ref());
        self.header(ctx, "User action confirmed.", &message, &WpError::default())?;
        self.footer(ctx, "")?;
        Ok(None)
    }
}
