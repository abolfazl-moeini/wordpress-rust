//! wp-admin/site-editor.php: the Site Editor screen (Appearance > Editor),
//! from its capability check and legacy-URL redirects through the editor
//! settings, REST preload data and enqueues to the page markup.
use super::block_editor_settings::{EditorContext, get_block_editor_settings};
use super::edit_form_blocks::{
    add_query_arg, block_categories, block_editor_rest_api_preload, enqueue_block_editor_assets,
    json, template_part_areas, user_global_styles_post_id,
};
use super::page::{self, Admin, lossy, option};
use super::{Result, menu, require_unhooked, text, unsupported};
use crate::{Ctx, login};
use wprs_feeds::Response;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{QueryContext as _, Row};

fn assoc(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    Value::Array(array)
}

fn list(items: Vec<Value>) -> Value {
    let mut array = PhpArray::new();
    for (i, item) in items.into_iter().enumerate() {
        array.insert(Key::Int(i as i64), item);
    }
    Value::Array(array)
}

/// The `$_GET` arguments the screen reads.
struct Request {
    get: PhpArray,
}

impl Request {
    fn string(&self, name: &str) -> Option<&[u8]> {
        match self.get.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(s)) => Some(s),
            _ => None,
        }
    }
    fn isset(&self, name: &str) -> bool {
        self.get
            .get(&Key::from_bytes(name.as_bytes().to_vec()))
            .is_some()
    }
    /// PHP empty() of the argument.
    fn empty(&self, name: &str) -> bool {
        self.string(name).is_none_or(|s| s.is_empty() || s == b"0")
    }
}

/// _wp_get_site_editor_redirection_url(): the new location, or None.
fn redirection(ctx: &mut Ctx, request: &Request, query: &str) -> Result<Option<Vec<u8>>> {
    if request.isset("p") || query.is_empty() {
        return Ok(None);
    }
    let uri = ctx.request_uri.clone();
    let post_type = request.string("postType");
    let path = request.string("path");
    let is = |value: Option<&[u8]>, expected: &str| value == Some(expected.as_bytes());
    let post_id = request
        .string("postId")
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    let new_p = |prefix: &str| {
        let mut p = prefix.as_bytes().to_vec();
        p.extend_from_slice(&post_id);
        Value::String(p)
    };
    let f = Value::Bool(false);
    // ( $add, $remove ) pairs per rule, in the pinned order.
    let (add, remove): (Vec<(&str, Value)>, Vec<&str>) = if is(post_type, "wp_navigation")
        && !request.empty("postId")
    {
        (
            vec![("p", new_p("/wp_navigation/"))],
            vec!["postType", "postId"],
        )
    } else if is(post_type, "wp_navigation") {
        (vec![("p", text(b"/navigation"))], vec!["postType"])
    } else if is(path, "/wp_global_styles") {
        (vec![("p", text(b"/styles"))], vec!["path"])
    } else if is(post_type, "page") && (request.empty("canvas") || request.empty("postId")) {
        (vec![("p", text(b"/page"))], vec!["postType"])
    } else if is(post_type, "page") && !request.empty("postId") {
        (vec![("p", new_p("/page/"))], vec!["postType", "postId"])
    } else if is(post_type, "wp_template") && (request.empty("canvas") || request.empty("postId")) {
        (vec![("p", text(b"/template"))], vec!["postType"])
    } else if is(post_type, "wp_template") && !request.empty("postId") {
        (
            vec![("p", new_p("/wp_template/"))],
            vec!["postType", "postId"],
        )
    } else if is(post_type, "wp_block") && (request.empty("canvas") || request.empty("postId")) {
        (vec![("p", text(b"/pattern"))], vec!["postType"])
    } else if is(post_type, "wp_block") && !request.empty("postId") {
        (vec![("p", new_p("/wp_block/"))], vec!["postType", "postId"])
    } else if is(post_type, "wp_template_part")
        && (request.empty("canvas") || request.empty("postId"))
    {
        (vec![("p", text(b"/pattern"))], vec![])
    } else if is(post_type, "wp_template_part") && !request.empty("postId") {
        (
            vec![("p", new_p("/wp_template_part/"))],
            vec!["postType", "postId"],
        )
    } else if is(path, "/wp_template_part/all") {
        (
            vec![
                ("p", text(b"/pattern")),
                ("postType", text(b"wp_template_part")),
            ],
            vec!["path"],
        )
    } else if is(path, "/page") {
        (vec![("p", text(b"/page"))], vec!["path"])
    } else if is(path, "/wp_template") {
        (vec![("p", text(b"/template"))], vec!["path"])
    } else if is(path, "/patterns") {
        (vec![("p", text(b"/pattern"))], vec!["path"])
    } else if is(path, "/navigation") {
        (vec![("p", text(b"/navigation"))], vec!["path"])
    } else {
        (vec![("p", text(b"/"))], vec![])
    };
    // remove_query_arg( $keys ) on the request URI, then add_query_arg().
    let removals: Vec<(&str, Value)> = remove.iter().map(|k| (*k, f.clone())).collect();
    let base = if removals.is_empty() {
        uri
    } else {
        login::add_query_arg(ctx, &removals, &uri)?
    };
    Ok(Some(login::add_query_arg(ctx, &add, &base)?))
}

fn load_post(ctx: &mut Ctx, id: i64) -> Result<Option<Row>> {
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

pub(crate) fn serve(ctx: &mut Ctx, query: &str) -> Result<Response> {
    let get = wprs_php::functions::parse_str(query.as_bytes())
        .ok_or("site-editor.php with array arguments")?;
    if get.iter().any(|(_, v)| !matches!(v, Value::String(_))) {
        return unsupported("site-editor.php with array arguments");
    }
    let request = Request { get };
    let mut admin = match super::screens::bootstrap(ctx, "site-editor.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    if !admin.can(ctx, "edit_theme_options")? {
        return super::screens::die(
            ctx,
            &admin,
            "<h1>You need a higher level of permission.</h1><p>Sorry, you are not allowed to edit theme options on this site.</p>",
            None,
            403,
        );
    }
    if let Some(location) = redirection(ctx, &request, query)? {
        // wp_safe_redirect(): the location is a path on this site.
        require_unhooked(ctx, "wp_safe_redirect_fallback")?;
        let headers = page::response_headers(ctx, &admin)?;
        return login::redirect(ctx, headers, location, 302);
    }
    admin.title = "Editor".into();
    admin.parent_file = "themes.php".into();
    admin.block_editor = true;
    admin.admin_body_class.push_str(" is-fullscreen-mode");
    let content = prepare(ctx, &mut admin, &request)?;
    let content = match content {
        Ok(content) => content,
        Err(message) => return super::screens::die(ctx, &admin, &message, None, 500),
    };
    let menu_html = menu::output(ctx, &mut admin)?;
    let mut body = page::header(ctx, &mut admin, &menu_html)?;
    body.extend(content.into_bytes());
    body.extend(page::footer(ctx, &mut admin)?);
    let headers = page::response_headers(ctx, &admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}

/// site-editor.php between the redirect and admin-header.php; Err for the
/// wp_die() of an invalid post type.
fn prepare(
    ctx: &mut Ctx,
    admin: &mut Admin,
    request: &Request,
) -> Result<std::result::Result<String, String>> {
    for hook in ["default_template_types", "default_wp_template_part_areas"] {
        require_unhooked(ctx, hook)?;
    }
    let template_types = list(
        wprs_theme::block_templates::default_template_types()
            .into_iter()
            .map(|(slug, title, description)| {
                assoc(vec![
                    ("title", text(title.as_bytes())),
                    ("description", text(description.as_bytes())),
                    ("slug", text(slug.as_bytes())),
                ])
            })
            .collect(),
    );
    // The context's post: a numeric postId, or p=/page/<id>.
    let mut post = None;
    if !request.empty("postId")
        && let Some(id) = request.string("postId")
    {
        let id = lossy(id);
        if !id.bytes().all(|b| b.is_ascii_digit()) {
            return unsupported("non-integer numeric postId arguments");
        }
        post = load_post(ctx, id.parse().unwrap_or(0))?;
    } else if let Some(p) = request.string("p")
        && let Some(id) = p.strip_prefix(b"/page/")
        && !id.is_empty()
        && id.iter().all(u8::is_ascii_digit)
    {
        post = load_post(ctx, lossy(id).parse().unwrap_or(0))?;
    }
    let site_url = login::site_url(ctx, "", None)?;
    let posts_per_page = option(ctx, "posts_per_page")?;
    let styles = super::block_editor_settings::theme_styles(ctx)?;
    let custom = vec![
        ("siteUrl".to_string(), Value::String(site_url)),
        ("postsPerPage".to_string(), posts_per_page),
        ("styles".to_string(), list(styles)),
        ("defaultTemplateTypes".to_string(), template_types),
        (
            "defaultTemplatePartAreas".to_string(),
            template_part_areas(),
        ),
        ("supportsLayout".to_string(), Value::Bool(true)),
        ("supportsTemplatePartsMode".to_string(), Value::Bool(false)),
        (
            "__experimentalAdditionalBlockPatterns".to_string(),
            Value::Array(PhpArray::new()),
        ),
        (
            "__experimentalAdditionalBlockPatternCategories".to_string(),
            Value::Array(PhpArray::new()),
        ),
    ];
    let context = EditorContext {
        name: "core/edit-site",
        post: post.as_ref(),
        post_id: None,
    };
    let settings = get_block_editor_settings(ctx, admin, &context, custom)?;
    if request.isset("postType") && !request.isset("postId") {
        let name = request.string("postType").unwrap_or_default();
        if wprs_model::registry::post_type(name).is_none() {
            return Ok(Err("Invalid post type.".into()));
        }
    }
    let theme = wprs_theme::bundled::active(ctx).map_err(|e| e.to_string())?;
    let styles_id = user_global_styles_post_id(ctx, theme)?;
    let stylesheet = theme.stylesheet;
    let mut paths: Vec<(String, &str)> = vec![
        ("/wp/v2/media".into(), "OPTIONS"),
        ("/wp/v2/pages".into(), "OPTIONS"),
        ("/wp/v2/types?context=view".into(), "GET"),
        ("/wp/v2/types/wp_template?context=edit".into(), "GET"),
        ("/wp/v2/types/wp_template_part?context=edit".into(), "GET"),
        ("/wp/v2/templates?context=edit&per_page=-1".into(), "GET"),
        ("/wp/v2/template-parts?context=edit&per_page=-1".into(), "GET"),
        ("/wp/v2/themes?context=edit&status=active".into(), "GET"),
        (format!("/wp/v2/global-styles/{styles_id}?context=edit"), "GET"),
        (format!("/wp/v2/global-styles/{styles_id}"), "OPTIONS"),
        (format!("/wp/v2/global-styles/themes/{stylesheet}?context=view"), "GET"),
        (
            format!("/wp/v2/global-styles/themes/{stylesheet}/variations?context=view"),
            "GET",
        ),
        ("/wp/v2/navigation".into(), "OPTIONS"),
        (
            "/wp/v2/navigation?context=edit&per_page=100&order=desc&orderby=date&status[0]=publish&status[1]=draft".into(),
            "GET",
        ),
        ("/wp/v2/settings".into(), "GET"),
        ("/wp/v2/settings".into(), "OPTIONS"),
        ("/wp/v2/block-patterns/categories".into(), "GET"),
        ("/?_fields=description,gmt_offset,home,image_max_bit_depth,image_sizes,image_size_threshold,image_strip_meta,name,site_icon,site_icon_url,site_logo,timezone_string,url,page_for_posts,page_on_front,show_on_front".into(), "GET"),
    ];
    match &post {
        Some(post) => {
            let id = wprs_query::wp_query::post_id(post);
            let post_type = lossy(&wprs_feeds::content::field(post, "post_type"));
            let base = match post_type.as_str() {
                "post" => "posts",
                "page" => "pages",
                _ => return unsupported("site editor contexts of other post types"),
            };
            paths.push((format!("/wp/v2/{base}/{id}?context=edit"), "GET"));
            if post_type == "page" {
                let name = lossy(&wprs_feeds::content::field(post, "post_name"));
                let slug = if name.is_empty() || name == "0" {
                    "page".to_string()
                } else {
                    format!("page-{name}")
                };
                paths.push((
                    add_query_arg(ctx, "slug", &slug, "/wp/v2/templates/lookup")?,
                    "GET",
                ));
            }
        }
        None => {
            paths.push(("/wp/v2/templates/lookup?slug=front-page".into(), "GET"));
            paths.push(("/wp/v2/templates/lookup?slug=home".into(), "GET"));
        }
    }
    block_editor_rest_api_preload(ctx, admin, &paths)?;
    admin.scripts.add_inline_script(
        "wp-edit-site",
        &format!(
            "wp.domReady( function() {{\n\t\t\twp.editSite.initializeEditor( \"site-editor\", {} );\n\t\t}} );",
            json(&settings)?
        ),
        true,
    );
    // Preload server-registered block schemas.
    let data = wprs_blocks::editor_data::get();
    if data["stylesheet"].as_str() != Some(stylesheet) {
        return unsupported("block editor definitions for another theme");
    }
    for hook in [
        "block_categories_all",
        "register_block_type_args",
        "block_type_metadata",
        "block_type_metadata_settings",
        "get_block_type_variations",
        "block_bindings_supported_attributes",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let mut definitions = data["definitions"].clone();
    definitions["core/template-part"]["variations"] =
        wprs_theme::block_templates::build_template_part_block_variations(ctx)
            .map_err(|e| e.to_string())?;
    let definitions = Value::from_json(definitions);
    admin.scripts.add_inline_script(
        "wp-blocks",
        &format!(
            "wp.blocks.unstable__bootstrapServerSideBlockDefinitions({});",
            json(&definitions)?
        ),
        true,
    );
    let sources = Value::from_json(data["bindings_sources"].clone());
    if !matches!(&sources, Value::Array(a) if a.is_empty()) {
        admin.scripts.add_inline_script(
            "wp-blocks",
            &format!(
                "for ( const source of {} ) {{ wp.blocks.registerBlockBindingsSource( source ); }}",
                json(&sources)?
            ),
            true,
        );
    }
    let categories = match &settings {
        Value::Array(s) => s
            .get(&Key::from_bytes(b"blockCategories".to_vec()))
            .cloned()
            .unwrap_or_else(block_categories),
        _ => block_categories(),
    };
    admin.scripts.add_inline_script(
        "wp-blocks",
        &format!("wp.blocks.setCategories( {} );", json(&categories)?),
        true,
    );
    admin.enqueue_script("wp-edit-site")?;
    admin.enqueue_script("wp-format-library")?;
    admin.enqueue_style("wp-edit-site")?;
    admin.enqueue_style("wp-format-library")?;
    super::media_enqueue::wp_enqueue_media(ctx, admin, None)?;
    // current_theme_supports( 'wp-block-styles' ) is false for the bundled
    // block themes.
    enqueue_block_editor_assets(ctx, admin)?;
    require_unhooked(ctx, "site_editor_no_javascript_message")?;
    Ok(Ok("\n<div class=\"edit-site\" id=\"site-editor\">\n\t\t<div class=\"wrap hide-if-js site-editor-no-js\">\n\t\t<h1 class=\"wp-heading-inline\">Edit Site</h1>\n\t\t<div class=\"notice notice-error hide-if-js\"><p>The site editor requires JavaScript. Please enable JavaScript in your browser settings.</p></div>\t</div>\n</div>\n\n".into()))
}
