//! wp-admin/import.php: the importer list. No importer plugin is installed
//! and wordpress.org is never asked for the popular importers (SPEC §6.21),
//! so the list is wp_get_popular_importers()'s built-in one, as WordPress
//! shows it when that request fails.
use super::options::Request;
use super::page::{self, esc_attr, esc_html, esc_url, lossy, nonce};
use super::routes::Screen;
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, Value};

/// wp_get_popular_importers()'s fallback: (key, name, description, plugin
/// slug, importer ID).
const POPULAR: [(&str, &str, &str, &str, &str); 7] = [
    (
        "blogger",
        "Blogger",
        "Import posts, comments, and users from a Blogger blog.",
        "blogger-importer",
        "blogger",
    ),
    (
        "wpcat2tag",
        "Categories and Tags Converter",
        "Convert existing categories to tags or tags to categories, selectively.",
        "wpcat2tag-importer",
        "wp-cat2tag",
    ),
    (
        "livejournal",
        "LiveJournal",
        "Import posts from LiveJournal using their API.",
        "livejournal-importer",
        "livejournal",
    ),
    (
        "movabletype",
        "Movable Type and TypePad",
        "Import posts and comments from a Movable Type or TypePad blog.",
        "movabletype-importer",
        "mt",
    ),
    (
        "rss",
        "RSS",
        "Import posts from an RSS feed.",
        "rss-importer",
        "rss",
    ),
    (
        "tumblr",
        "Tumblr",
        "Import posts &amp; media from Tumblr using their API.",
        "tumblr-importer",
        "tumblr",
    ),
    (
        "wordpress",
        "WordPress",
        "Import posts, pages, comments, custom fields, categories, and tags from a WordPress export file.",
        "wordpress-importer",
        "wordpress",
    ),
];

/// The screens this module serves.
pub(crate) const SCREENS: &[Screen] = &[
    Screen::get("import.php", |ctx, _, query| serve(ctx, query)),
    Screen::get_post("admin.php", |ctx, _, query| {
        super::wxr_import::serve_admin(ctx, query)
    }),
];

pub(crate) fn serve(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let request = Request::parse(ctx, query)?;
    for (key, _) in request.get.iter() {
        if !matches!(key, Key::String(k) if k == b"invalid") {
            return unsupported("import.php arguments other than invalid");
        }
    }
    let mut admin = match super::screens::bootstrap(ctx, "import.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    if !admin.can(ctx, "import")? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to import content into this site.",
            None,
            500,
        );
    }
    for hook in [
        "import_filters",
        "wp_admin_notice",
        "wp_admin_notice_args",
        "wp_admin_notice_markup",
    ] {
        require_unhooked(ctx, hook)?;
    }
    admin.title = "Import".into();
    admin.screen.help_tabs.push(("overview".into(), "Overview".into(), "<p>This screen lists links to plugins to import data from blogging/content management platforms. Choose the platform you want to import from, and click Install Now when you are prompted in the popup window. If your platform is not listed, click the link to search the plugin directory for other importer plugins to see if there is one for your platform.</p><p>In previous versions of WordPress, all importers were built-in. They have been turned into plugins since most people only use them once or infrequently.</p>".into()));
    admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/tools-import-screen/\">Documentation on Import</a></p><p><a href=\"https://wordpress.org/support/forums/\">Support forums</a></p>".into();
    let can_install = admin.can(ctx, "install_plugins")?;
    if can_install {
        // A cached copy of wordpress.org's list would be used instead.
        let key = format!(
            "popular_importers_{}",
            wprs_feeds::rss2::md5_hex(b"en_US7.1.4")
        );
        if wprs_options::site_transients::get(ctx, &key)
            .map_err(|e| e.to_string())?
            .to_bool()
        {
            return unsupported("a cached wordpress.org importer list");
        }
    }
    // import.php reads $_GET['invalid'] without wp_unslash(): the slashed
    // value is compared and printed.
    let invalid = match request.get_value_slashed("invalid") {
        Some(Value::String(s)) if !s.is_empty() && s != b"0" => Some(s),
        Some(Value::String(_)) | None => None,
        Some(_) => return unsupported("array invalid arguments"),
    };
    if let Some(invalid) = &invalid
        && can_install
        && let Some(importer) = POPULAR
            .iter()
            .find(|i| i.0.as_bytes() == invalid.as_slice())
        && importer.4 != importer.0
    {
        let location =
            crate::login::admin_url(ctx, &format!("admin.php?import={}", importer.4), "admin")?;
        let headers = page::response_headers(ctx, &admin)?;
        return crate::login::redirect(ctx, headers, location, 302);
    }
    admin.enqueue_script("thickbox")?;
    admin.enqueue_style("thickbox")?;
    admin.enqueue_script("plugin-install")?;
    admin.enqueue_script("updates")?;
    super::themes::update_settings(ctx, &mut admin)?;
    admin.parent_file = "tools.php".into();
    let menu_html = super::menu::output(ctx, &mut admin)?;
    let mut body = page::header(ctx, &mut admin, &menu_html)?;
    let mut out = String::from("<div class=\"wrap\">\n<h1>Import</h1>\n");
    if let Some(invalid) = &invalid {
        let shown = esc_html(ctx, invalid)?;
        out.push_str(&format!("<div class=\"notice error\"><p><strong>Error:</strong> The <strong>{shown}</strong> importer is invalid or is not installed.</p></div>"));
    }
    out.push_str("<p>If you have posts or comments in another system, WordPress can import those into this site. To get started, choose a system to import from below:</p>\n\n");
    if !can_install {
        out.push_str("<p>No importers are available.</p>");
    } else {
        let mut importers = POPULAR.to_vec();
        // uasort( _usort_by_first_member ): strnatcasecmp of the names.
        importers.sort_by_key(|i| i.1.to_lowercase());
        out.push_str("<table class=\"widefat importers striped\">\n\n\t");
        for (_, name, description, slug, _) in importers {
            let install = crate::login::admin_url(
                ctx,
                &format!("update.php?action=install-plugin&plugin={slug}&from=import"),
                "admin",
            )?;
            let install = format!(
                "{}&_wpnonce={}",
                lossy(&install),
                nonce(ctx, &format!("install-plugin_{slug}"))?
            );
            let install = esc_url(ctx, install.as_bytes())?;
            let details = crate::login::admin_url(
                ctx,
                &format!(
                    "plugin-install.php?tab=plugin-information&plugin={slug}&from=import&TB_iframe=true&width=600&height=550"
                ),
                "admin",
            )?;
            let details = esc_url(ctx, &details)?;
            let name_attr = esc_attr(ctx, name.as_bytes())?;
            let install_label = esc_attr(ctx, format!("Install {name} now").as_bytes())?;
            let details_label = esc_attr(ctx, format!("More information about {name}").as_bytes())?;
            out.push_str(&format!("\n\t\t\t<tr class='importer-item'>\n\t\t\t\t<td class='import-system'>\n\t\t\t\t\t<span class='importer-title'>{name}</span>\n\t\t\t\t\t<span class='importer-action'><a href=\"{install}\" class=\"install-now\" data-slug=\"{slug}\" data-name=\"{name_attr}\" aria-label=\"{install_label}\">Install Now</a> | <a href=\"{details}\" class=\"thickbox open-plugin-details-modal\" aria-label=\"{details_label}\">Details</a></span>\n\t\t\t\t</td>\n\t\t\t\t<td class='desc'>\n\t\t\t\t\t<span class='importer-desc'>{description}</span>\n\t\t\t\t</td>\n\t\t\t</tr>"));
        }
        out.push_str("</table>\n\t");
        let search = crate::login::admin_url(
            ctx,
            "plugin-install.php?tab=search&type=tag&s=importer",
            "admin",
        )?;
        let search = esc_url(ctx, &search)?;
        out.push_str(&format!("<p>If the importer you need is not listed, <a href=\"{search}\">search the plugin directory</a> to see if an importer is available.</p>"));
    }
    out.push_str("\n</div>\n\n");
    let notices = super::themes::UPDATE_NOTICES;
    let end = notices
        .find("\t\t<script id=\"tmpl-item-update-row\"")
        .unwrap_or(notices.len());
    out.push_str(&super::dashboard::fill(ctx, &notices[..end])?);
    body.extend(out.into_bytes());
    body.extend(page::footer(ctx, &mut admin)?);
    let headers = page::response_headers(ctx, &admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}
