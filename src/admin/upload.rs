//! wp-admin/upload.php: the Media Library. The grid mode (the default) and
//! the list mode (media_list.rs) are ported; bulk actions and the result
//! messages refuse.
use super::edit_form_blocks::json;
use super::page::{Admin, lossy};
use super::{Result, require_unhooked, unsupported};
use crate::{Ctx, login};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext as _;

/// The query arguments upload.php reads that are ported.
pub(crate) struct Request {
    /// `mode`: 'grid' or 'list' when given and valid.
    pub mode: Option<&'static str>,
    /// `s`: _admin_search_query().
    pub search: Option<Vec<u8>>,
    /// Every argument (`$_REQUEST`), for the list mode.
    pub args: PhpArray,
}

/// The arguments the list mode reads; the grid mode reads only `mode`
/// and `s` (the others would become the grid's query variables).
const LIST_ARGS: [&str; 6] = [
    "paged",
    "orderby",
    "order",
    "m",
    "attachment-filter",
    "author",
];

impl Request {
    pub(crate) fn parse(query: &str) -> Result<Self> {
        let mut request = Request {
            mode: None,
            search: None,
            args: PhpArray::new(),
        };
        if query.is_empty() {
            return Ok(request);
        }
        let get = wprs_php::functions::parse_str(query.as_bytes()).ok_or("unparseable query")?;
        for (key, value) in get.iter() {
            let Key::String(name) = key else {
                return unsupported("upload.php numeric query arguments");
            };
            let Value::String(value) = value else {
                return unsupported("upload.php array query arguments");
            };
            match name.as_slice() {
                // in_array( $_GET['mode'], array( 'grid', 'list' ), true ).
                b"mode" => {
                    request.mode = match value.as_slice() {
                        b"grid" => Some("grid"),
                        b"list" => Some("list"),
                        _ => None,
                    }
                }
                b"s" => request.search = Some(value.clone()),
                other if LIST_ARGS.iter().any(|a| a.as_bytes() == other) => {}
                _ => {
                    return unsupported(&format!("upload.php query argument {}", lossy(name)));
                }
            }
        }
        request.args = get;
        Ok(request)
    }
}

/// The mode upload.php displays.
pub(crate) enum Mode {
    Grid,
    List(Box<super::media_list::Table>),
}

/// update_user_option( $user_id, $option, $value ): the blog-prefixed user
/// meta, written only when the stored value differs.
fn update_user_option(ctx: &mut Ctx, user_id: u64, name: &str, value: &str) -> Result<()> {
    for hook in [
        "update_user_metadata",
        "get_user_metadata",
        "sanitize_user_meta_media_library_mode",
        "update_user_meta",
        "updated_user_meta",
        "add_user_meta",
        "added_user_meta",
        "add_user_metadata",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let p = ctx.table_prefix();
    let key = format!("{p}{name}");
    let rows = ctx
        .query_column(&format!(
            "SELECT meta_value FROM {p}usermeta WHERE user_id = {user_id} AND meta_key = '{key}'"
        ))
        .map_err(|e| e.to_string())?;
    if rows.is_empty() {
        ctx.query_rows(&format!(
            "INSERT INTO {p}usermeta (user_id, meta_key, meta_value) VALUES ({user_id}, '{key}', '{value}')"
        ))
        .map_err(|e| e.to_string())?;
    } else if !(rows.len() == 1 && rows[0] == value.as_bytes()) {
        ctx.query_rows(&format!(
            "UPDATE {p}usermeta SET meta_value = '{value}' WHERE user_id = {user_id} AND meta_key = '{key}'"
        ))
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// upload.php up to admin-header.php. Err(message) is the wp_die().
pub(crate) fn prepare(
    ctx: &mut Ctx,
    admin: &mut Admin,
    request: &Request,
) -> Result<std::result::Result<Mode, String>> {
    if !admin.can(ctx, "upload_files")? {
        return Ok(Err("Sorry, you are not allowed to upload files.".into()));
    }
    let mode = match request.mode {
        Some(mode) => {
            update_user_option(ctx, admin.user_id, "media_library_mode", mode)?;
            mode
        }
        None => match super::page::user_option(ctx, admin.user_id, "media_library_mode")? {
            Value::String(s) if s == b"list" => "list",
            Value::String(s) if s == b"grid" => "grid",
            value if !value.to_bool() => "grid",
            _ => return unsupported("media_library_mode values other than grid and list"),
        },
    };
    if mode == "list" {
        let table = super::media_list::prepare(ctx, admin, &request.args)?;
        return Ok(Ok(Mode::List(Box::new(table))));
    }
    if request
        .args
        .iter()
        .any(|(k, _)| matches!(k, Key::String(n) if LIST_ARGS.iter().any(|a| a.as_bytes() == n.as_slice())))
    {
        return unsupported("upload.php grid query variables");
    }
    require_unhooked(ctx, "removable_query_args")?;
    super::media_enqueue::wp_enqueue_media(ctx, admin, None)?;
    admin.enqueue_script("media-grid")?;
    admin.enqueue_script("media")?;
    // wp_edit_attachments_query_vars() of a query without `s`: every value
    // left is empty or ignored, so queryVars is an empty object.
    for hook in ["upload_per_page", "edit_posts_per_page", "request"] {
        require_unhooked(ctx, hook)?;
    }
    let admin_url = login::admin_url(ctx, "", "admin")?;
    // parse_url( self_admin_url(), PHP_URL_PATH ).
    let after_scheme = admin_url
        .windows(3)
        .position(|w| w == b"://")
        .map_or(0, |at| at + 3);
    let path = admin_url[after_scheme..]
        .iter()
        .position(|b| *b == b'/')
        .map_or(Vec::new(), |at| admin_url[after_scheme + at..].to_vec());
    let mut settings = PhpArray::new();
    settings.insert(Key::from_bytes(b"adminUrl".to_vec()), Value::String(path));
    let settings = json(&Value::Array(settings))?;
    // (object) $query_vars: an empty object.
    let settings = format!("{},\"queryVars\":{{}}}}", &settings[..settings.len() - 1]);
    admin
        .scripts
        .localize_raw("media-grid", "_wpMediaGridSettings", &settings);
    admin.screen.help_tabs.push((
        "overview".into(),
        "Overview".into(),
        "<p>All the files you&#8217;ve uploaded are listed in the Media Library, with the most recent uploads listed first.</p><p>You can view your media in a simple visual grid or a list with columns. Switch between these views using the icons to the left above the media.</p><p>To delete media items, click the <strong>Bulk select</strong> button at the top of the screen. Select any items you wish to delete, then click the <strong>Delete permanently</strong> button. Clicking the <strong>Cancel</strong> button takes you back to viewing your media.</p>".into(),
    ));
    admin.screen.help_tabs.push((
        "attachment-details".into(),
        "Attachment Details".into(),
        "<p>Clicking an item will display an Attachment Details dialog, which allows you to preview media and make quick edits. Any changes you make to the attachment details will be automatically saved.</p><p>Use the buttons at the top of the dialog, or <code>alt</code>/<code>option</code> plus the left or right arrow keys on your keyboard, to navigate between media items quickly.</p><p>You can also delete individual items and access the extended edit screen from the details dialog.</p>".into(),
    ));
    admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/media-library-screen/\">Documentation on Media Library</a></p><p><a href=\"https://wordpress.org/support/forums/\">Support forums</a></p>".into();
    admin.title = "Media Library".into();
    admin.parent_file = "upload.php".into();
    Ok(Ok(Mode::Grid))
}

/// The grid mode after admin-header.php.
pub(crate) fn render(ctx: &mut Ctx, admin: &mut Admin, request: &Request) -> Result<String> {
    for hook in ["wp_admin_notice_args", "wp_admin_notice_markup", "esc_html"] {
        require_unhooked(ctx, hook)?;
    }
    let search = match &request.search {
        // esc_attr( wp_unslash( $_REQUEST['s'] ) ).
        Some(s) => super::page::esc_attr(ctx, s)?,
        None => String::new(),
    };
    let mut out = format!(
        "\t<div class=\"wrap\" id=\"wp-media-grid\" data-search=\"{search}\">\n\t\t<h1 class=\"wp-heading-inline\">Media Library</h1>\n\n\t\t"
    );
    if admin.can(ctx, "upload_files")? {
        let new = lossy(&login::admin_url(ctx, "media-new.php", "admin")?);
        out.push_str(&format!(
            "\t\t\t<a href=\"{new}\" class=\"page-title-action aria-button-if-js\">Add Media File</a>\n\t\t\t"
        ));
    }
    out.push_str("\n\t\t<hr class=\"wp-header-end\">\n\n\t\t<div class=\"notice error hide-if-js\"><p>The grid view for the Media Library requires JavaScript. <a href=\"upload.php?mode=list\">Switch to the list view</a>.</p></div>\t</div>\n\t");
    Ok(out)
}
