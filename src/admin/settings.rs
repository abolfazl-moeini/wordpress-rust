//! wp-admin/options-reading.php (Settings > Reading).
use super::page::{Admin, esc_attr, option, option_bytes};
use super::profile::nonce_field;
use super::{Result, require_unhooked, unsupported};
use crate::Ctx;
use wprs_php::Value;
use wprs_query::QueryContext as _;

/// options-reading.php up to admin-header.php. Err(message) is the
/// manage_options wp_die().
pub(crate) fn reading_prepare(
    ctx: &mut Ctx,
    admin: &mut Admin,
) -> Result<std::result::Result<(), String>> {
    if !admin.can(ctx, "manage_options")? {
        return Ok(Err(
            "Sorry, you are not allowed to manage options for this site.".into(),
        ));
    }
    require_unhooked(ctx, "blog_privacy_selector")?;
    admin.title = "Reading Settings".into();
    admin.parent_file = "options-general.php".into();
    // options_reading_add_js() on admin_head.
    admin.admin_head.push_str("<script>\n\tjQuery( function($) {\n\t\tvar section = $('#front-static-pages'),\n\t\t\tstaticPage = section.find('input:radio[value=\"page\"]'),\n\t\t\tselects = section.find('select'),\n\t\t\tcheck_disabled = function(){\n\t\t\t\tselects.prop( 'disabled', ! staticPage.prop('checked') );\n\t\t\t};\n\t\tcheck_disabled();\n\t\tsection.find( 'input:radio' ).on( 'change', check_disabled );\n\t} );\n</script>\n\t");
    admin.screen.help_tabs.push((
        "overview".into(),
        "Overview".into(),
        "<p>This screen contains the settings that affect the display of your content.</p><p>You can choose what&#8217;s displayed on the homepage of your site. It can be posts in reverse chronological order (classic blog), or a fixed/static page. To set a static homepage, you first need to create two <a href=\"post-new.php?post_type=page\">Pages</a>. One will become the homepage, and the other will be where your posts are displayed.</p><p>You can also control the display of your content in RSS feeds, including the maximum number of posts to display and whether to show full text or an excerpt. <a href=\"https://developer.wordpress.org/advanced-administration/wordpress/feeds/\">Learn more about feeds</a>.</p><p>You must click the Save Changes button at the bottom of the screen for new settings to take effect.</p>".into(),
    ));
    admin.screen.help_tabs.push((
        "site-visibility".into(),
        "Search engine visibility".into(),
        "<p>You can choose whether or not your site will be crawled by robots, ping services, and spiders. If you want those services to ignore your site, click the checkbox next to &#8220;Discourage search engines from indexing this site&#8221; and click the Save Changes button at the bottom of the screen.</p><p>Note that even when set to discourage search engines, your site is still visible on the web and not all search engines adhere to this directive.</p><p>When this setting is in effect, a reminder is shown in the At a Glance box of the Dashboard that says, &#8220;Search engines discouraged&#8221;, to remind you that you have directed search engines to not crawl your site.</p>".into(),
    ));
    admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/settings-reading-screen/\">Documentation on Reading Settings</a></p><p><a href=\"https://wordpress.org/support/forums/\">Support forums</a></p>".into();
    Ok(Ok(()))
}

/// checked( $helper, $current ): string comparison of both values.
fn checked(helper: &str, current: &Value) -> &'static str {
    let current = match current {
        Value::String(s) => s.clone(),
        Value::Int(n) => n.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    };
    if helper.as_bytes() == current.as_slice() {
        " checked='checked'"
    } else {
        ""
    }
}

/// settings_fields( $option_group ).
pub(crate) fn settings_fields(ctx: &mut Ctx, group: &str) -> Result<String> {
    Ok(format!(
        "<input type='hidden' name='option_page' value='{}' /><input type=\"hidden\" name=\"action\" value=\"update\" />{}",
        esc_attr(ctx, group.as_bytes())?,
        nonce_field(ctx, &format!("{group}-options"), "_wpnonce")?
    ))
}

/// do_settings_fields()/do_settings_sections() with no registered sections
/// or fields print nothing.
fn require_no_settings_sections(ctx: &mut Ctx) -> Result<()> {
    // add_settings_section()/add_settings_field() are only reachable from
    // admin_init and screen hooks, which are refused while hooked.
    require_unhooked(ctx, "admin_init")
}

/// options-reading.php after admin-header.php.
pub(crate) fn reading_render(ctx: &mut Ctx) -> Result<String> {
    require_no_settings_sections(ctx)?;
    let charset = option_bytes(ctx, "blog_charset")?;
    if !(charset.eq_ignore_ascii_case(b"utf-8") || charset.eq_ignore_ascii_case(b"utf8")) {
        return unsupported("the blog_charset reading field");
    }
    let mut out = String::from(
        "<div class=\"wrap\">\n<h1>Reading Settings</h1>\n\n<form method=\"post\" action=\"options.php\">\n",
    );
    out.push_str(&settings_fields(ctx, "reading")?);
    out.push('\n');
    let p = ctx.table_prefix();
    let pages = wprs_query::QueryContext::query_column(
        ctx,
        &format!(
            "SELECT COUNT(*) FROM {p}posts WHERE (post_type = 'page' AND post_status = 'publish')"
        ),
    )
    .map_err(|e| e.to_string())?;
    if pages.first().is_none_or(|n| n == b"0") {
        // The hidden show_on_front field, which also resets the option.
        return unsupported("the reading settings without published pages");
    }
    let show_on_front = option(ctx, "show_on_front")?;
    let page_on_front = option(ctx, "page_on_front")?;
    let page_for_posts = option(ctx, "page_for_posts")?;
    if show_on_front == Value::String(b"page".to_vec())
        && !page_on_front.to_bool()
        && !page_for_posts.to_bool()
    {
        return unsupported("resetting show_on_front from the reading screen");
    }
    out.push_str("<table class=\"form-table\" role=\"presentation\">\n<tr>\n<th scope=\"row\">Your homepage displays</th>\n<td id=\"front-static-pages\"><fieldset>\n\t<legend class=\"screen-reader-text\"><span>Your homepage displays</span></legend>\n\t<p><label>\n\t\t<input name=\"show_on_front\" type=\"radio\" value=\"posts\" ");
    out.push_str(checked("posts", &show_on_front));
    out.push_str(" />\n\t\tYour latest posts\t</label>\n\t</p>\n\t<p><label>\n\t\t<input name=\"show_on_front\" type=\"radio\" value=\"page\" ");
    out.push_str(checked("page", &show_on_front));
    out.push_str(" />\n\t\tA <a href=\"edit.php?post_type=page\">static page</a> (select below)\t</label>\n\t</p>\n<ul>\n");
    for (name, label, selected) in [
        ("page_on_front", "Homepage", &page_on_front),
        ("page_for_posts", "Posts page", &page_for_posts),
    ] {
        out.push_str(&format!(
            "\t<li><label for=\"{name}\">\n\t{label}: <select name='{name}' id='{name}'>\n\t<option value=\"0\">&mdash; Select &mdash;</option>\n{}</select>\n</label></li>\n",
            super::edit::page_options(ctx, "post_title ASC", selected.to_int())?
        ));
    }
    out.push_str("</ul>\n\t");
    let privacy = option(ctx, "wp_page_for_privacy_policy")?;
    if (show_on_front == Value::String(b"page".to_vec()) && page_for_posts == page_on_front)
        || (privacy.to_bool() && (page_for_posts == privacy || page_on_front == privacy))
    {
        return unsupported("the reading settings page warnings");
    }
    out.push_str("</fieldset></td>\n</tr>\n");
    let value = |ctx: &mut Ctx, name: &str| -> Result<String> {
        let raw = option_bytes(ctx, name)?;
        esc_attr(ctx, &raw)
    };
    out.push_str(&format!("<tr>\n<th scope=\"row\"><label for=\"posts_per_page\">Number of recent posts shown on archive pages</label></th>\n<td>\n<input name=\"posts_per_page\" type=\"number\" step=\"1\" min=\"1\" id=\"posts_per_page\" value=\"{}\" class=\"small-text\" />\n</td>\n</tr>\n", value(ctx, "posts_per_page")?));
    out.push_str(&format!("<tr>\n<th scope=\"row\"><label for=\"posts_per_rss\">Number of recent items shown in syndication feeds</label></th>\n<td><input name=\"posts_per_rss\" type=\"number\" step=\"1\" min=\"1\" id=\"posts_per_rss\" value=\"{}\" class=\"small-text\" /></td>\n</tr>\n\n", value(ctx, "posts_per_rss")?));
    let excerpt = option(ctx, "rss_use_excerpt")?;
    out.push_str(&format!("<tr>\n<th scope=\"row\">For each post in a feed, include </th>\n<td><fieldset>\n\t<legend class=\"screen-reader-text\"><span>For each post in a feed, include</span></legend>\n\t<p>\n\t\t<label><input name=\"rss_use_excerpt\" type=\"radio\" value=\"0\" {}\t/> Full text</label><br />\n\t\t<label><input name=\"rss_use_excerpt\" type=\"radio\" value=\"1\" {} /> Excerpt</label>\n\t</p>\n\t<p class=\"description\">\n\t\tYour theme determines how content is displayed in browsers. <a href=\"https://developer.wordpress.org/advanced-administration/wordpress/feeds/\">Learn more about feeds</a>.\t</p>\n</fieldset></td>\n</tr>\n\n", checked("0", &excerpt), checked("1", &excerpt)));
    let public = option(ctx, "blog_public")?;
    out.push_str(&format!("<tr class=\"option-site-visibility\">\n<th scope=\"row\">Search engine visibility </th>\n<td><fieldset>\n\t<legend class=\"screen-reader-text\"><span>Search engine visibility</span></legend>\n\t<label for=\"blog_public\"><input name=\"blog_public\" type=\"checkbox\" id=\"blog_public\" value=\"0\" {} />\n\tDiscourage search engines from indexing this site</label>\n\t<p class=\"description\">It is up to search engines to honor this request.</p>\n</fieldset></td>\n</tr>\n\n</table>\n\n\n<p class=\"submit\"><input type=\"submit\" name=\"submit\" id=\"submit\" class=\"button button-primary\" value=\"Save Changes\"  /></p></form>\n</div>\n", checked("0", &public)));
    Ok(out)
}
