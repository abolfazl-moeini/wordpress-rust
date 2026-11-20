//! wp-admin/comment.php: the moderation actions behind the comment row
//! links (delete, trash, untrash, spam, unspam, approve, unapprove), each
//! check_admin_referer()-protected and ending in a redirect. The edit form,
//! the confirmation screens and the POST forms are not ported.
use super::options::{Request, nonce_ays, unslash, verify_nonce};
use super::page::Admin;
use super::{Result, require_unhooked, unsupported};
use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_php::Value;
use wprs_query::QueryContext as _;

const ACTIONS: &[&str] = &[
    "deletecomment",
    "trashcomment",
    "untrashcomment",
    "spamcomment",
    "unspamcomment",
    "approvecomment",
    "unapprovecomment",
];

/// absint().
fn absint(value: &[u8]) -> i64 {
    Value::String(value.to_vec()).to_int().saturating_abs()
}

fn comment_post_status(ctx: &mut Ctx, id: i64) -> Result<Option<(i64, Vec<u8>)>> {
    let prefix = ctx.table_prefix();
    let rows = ctx
        .query_rows(&format!(
            "SELECT c.comment_post_ID, p.post_status FROM {prefix}comments AS c LEFT JOIN {prefix}posts AS p ON p.ID = c.comment_post_ID WHERE c.comment_ID = {id}"
        ))
        .map_err(|e| e.to_string())?;
    Ok(rows.into_iter().next().map(|row| {
        let get = |name: &str| {
            row.iter()
                .find(|(column, _)| column == name)
                .and_then(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        (
            Value::String(get("comment_post_ID")).to_int(),
            get("post_status"),
        )
    }))
}

/// wp_validate_redirect() for the referers the moderation links carry: a
/// root-relative path, or an absolute URL on the site's own host.
pub(crate) fn validated(ctx: &mut Ctx, referer: Vec<u8>) -> Result<Option<Vec<u8>>> {
    if referer.is_empty() {
        return Ok(None);
    }
    // wp_sanitize_redirect( trim( $location ) ).
    let Some(referer) = crate::login::validate_redirect_sanitized(&referer) else {
        return unsupported("comment.php referers with multibyte characters");
    };
    if referer.is_empty() {
        return Ok(None);
    }
    let home = super::page::option_bytes(ctx, "home")?;
    let origin_end = home
        .iter()
        .enumerate()
        .skip(8)
        .find(|(_, b)| **b == b'/')
        .map_or(home.len(), |(at, _)| at);
    let origin = home[..origin_end].to_vec();
    let path = if referer.starts_with(b"/") && !referer.starts_with(b"//") {
        &referer[..]
    } else if referer.starts_with(&origin) && referer[origin.len()..].starts_with(b"/") {
        &referer[origin.len()..]
    } else {
        return unsupported("comment.php referers outside the site");
    };
    if !path
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || b"/._-?=&%#".contains(b))
    {
        return unsupported("comment.php referers with unusual characters");
    }
    Ok(Some(referer))
}

/// wp_get_referer(): `_wp_http_referer`, else the Referer header, unless it
/// is the current request.
pub(crate) fn wp_get_referer(ctx: &mut Ctx, request: &Request) -> Result<Option<Vec<u8>>> {
    let raw = match request
        .request_slashed("_wp_http_referer")
        .filter(|v| !v.is_empty())
    {
        Some(value) => unslash(&value),
        None => match ctx.http_referer.clone().filter(|v| !v.is_empty()) {
            Some(value) => value,
            None => return Ok(None),
        },
    };
    let home = super::page::option_bytes(ctx, "home")?;
    let uri = ctx.request_uri.clone();
    if raw == uri || raw == [home.as_slice(), &uri].concat() {
        return Ok(None);
    }
    validated(ctx, raw)
}

pub(crate) fn handle(ctx: &mut Ctx, admin: &mut Admin, request: &Request) -> Result<Response> {
    if ctx.method != "GET" {
        return unsupported("comment.php form posts");
    }
    let action = request
        .request("action")
        .filter(|v| !v.is_empty())
        .unwrap_or_default();
    if !action
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return unsupported("comment.php actions that need sanitizing");
    }
    let action = String::from_utf8_lossy(&action).into_owned();
    if request.request("dt").is_some() || matches!(action.as_str(), "cdc" | "mac") {
        return unsupported("comment.php confirmation screens");
    }
    if let Some(c) = request.request("c") {
        let id = absint(&c);
        if let Some((_, status)) = comment_post_status(ctx, id)?
            && status == b"trash"
        {
            return super::screens::die(
                ctx,
                admin,
                "You cannot edit this comment because the associated post is in the Trash. Please restore the post first, then try again.",
                None,
                500,
            );
        }
    }
    if !ACTIONS.contains(&action.as_str()) {
        if matches!(
            action.as_str(),
            "editcomment" | "delete" | "approve" | "trash" | "spam" | "editedcomment"
        ) {
            return unsupported(&format!("the comment.php {action} screen"));
        }
        return super::screens::die(ctx, admin, "Unknown action.", None, 500);
    }
    let id = absint(&request.request("c").unwrap_or_default());
    let nonce_action = if matches!(action.as_str(), "approvecomment" | "unapprovecomment") {
        format!("approve-comment_{id}")
    } else {
        format!("delete-comment_{id}")
    };
    // check_admin_referer( $nonce_action ).
    require_unhooked(ctx, "check_admin_referer")?;
    if !verify_nonce(ctx, request, &nonce_action)? {
        let referer = request
            .request_slashed("_wp_http_referer")
            .filter(|v| !v.is_empty())
            .map(|v| unslash(&v))
            .or_else(|| ctx.http_referer.clone());
        return nonce_ays(ctx, admin, referer.as_deref());
    }
    let noredir = request.request("noredir").is_some();
    let Some((post_id, _)) = comment_post_status(ctx, id)? else {
        return unsupported("comment_footer_die() for missing comments");
    };
    let _ = &admin;
    if !wprs_auth::capabilities::current_user_can(ctx, b"edit_comment", &[Value::Int(id)])
        .map_err(|e| e.to_string())?
    {
        return unsupported("comment_footer_die() for comments the user cannot edit");
    }
    let referer = wp_get_referer(ctx, request)?;
    let original = match request
        .request_slashed("_wp_original_http_referer")
        .filter(|v| !v.is_empty())
    {
        Some(value) => validated(ctx, unslash(&value))?,
        None => None,
    };
    let redir = match (referer, original) {
        (Some(referer), _) if !noredir && !referer.windows(11).any(|w| w == b"comment.php") => {
            referer
        }
        (_, Some(original)) if !noredir => original,
        _ if matches!(action.as_str(), "approvecomment" | "unapprovecomment") => {
            login::admin_url(ctx, &format!("edit-comments.php?p={post_id}"), "admin")?
        }
        _ => login::admin_url(ctx, "edit-comments.php", "admin")?,
    };
    let removed: Vec<(Vec<u8>, Value)> = [
        "spammed",
        "unspammed",
        "trashed",
        "untrashed",
        "deleted",
        "ids",
        "approved",
        "unapproved",
    ]
    .iter()
    .map(|key| (key.as_bytes().to_vec(), Value::Bool(false)))
    .collect();
    let redir = wprs_formatting::query_arg::add_query_arg(ctx, &removed, &redir)
        .map_err(|e| e.to_string())?;
    let rest = |e: wprs_rest::RestError| e.to_string();
    let added: Vec<(&str, Value)> = match action.as_str() {
        "deletecomment" => {
            wprs_rest::delete_or_trash_comment(ctx, id).map_err(rest)?;
            vec![("deleted", Value::String(b"1".to_vec()))]
        }
        "trashcomment" => {
            wprs_rest::trash_comment(ctx, id).map_err(rest)?;
            vec![
                ("trashed", Value::String(b"1".to_vec())),
                ("ids", Value::Int(id)),
            ]
        }
        "untrashcomment" => {
            wprs_rest::untrash_comment(ctx, id).map_err(rest)?;
            vec![("untrashed", Value::String(b"1".to_vec()))]
        }
        "spamcomment" => {
            wprs_rest::spam_comment(ctx, id).map_err(rest)?;
            vec![
                ("spammed", Value::String(b"1".to_vec())),
                ("ids", Value::Int(id)),
            ]
        }
        "unspamcomment" => {
            wprs_rest::unspam_comment(ctx, id).map_err(rest)?;
            vec![("unspammed", Value::String(b"1".to_vec()))]
        }
        "approvecomment" => {
            wprs_rest::set_comment_status(ctx, id, b"approve").map_err(rest)?;
            vec![("approved", Value::Int(1))]
        }
        _ => {
            wprs_rest::set_comment_status(ctx, id, b"hold").map_err(rest)?;
            vec![("unapproved", Value::Int(1))]
        }
    };
    let added: Vec<(Vec<u8>, Value)> = added
        .into_iter()
        .map(|(k, v)| (k.as_bytes().to_vec(), v))
        .collect();
    let redir = wprs_formatting::query_arg::add_query_arg(ctx, &added, &redir)
        .map_err(|e| e.to_string())?;
    let headers = super::page::response_headers(ctx, admin)?;
    login::redirect(ctx, headers, redir, 302)
}
