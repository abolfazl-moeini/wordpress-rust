//! wp-links-opml.php: the OPML document of link categories and their
//! bookmarks. Ported for a site with no non-empty link category (the
//! Links Manager has been hidden since 3.5): get_categories() with
//! hide_empty then returns nothing whatever `link_cat` asks for, so the
//! body is empty. Sites with links refuse.
use crate::Ctx;
use wprs_feeds::Response;
use wprs_hooks::HookContext;
use wprs_php::Value;
use wprs_query::QueryContext;

type Result<T> = std::result::Result<T, String>;

pub(crate) fn serve(ctx: &mut Ctx) -> Result<Option<Response>> {
    for hook in [
        "opml_head",
        "get_terms_args",
        "get_terms",
        "list_terms_exclusions",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return Err(format!("wp-links-opml.php with {hook} callbacks"));
        }
    }
    let prefix = ctx.table_prefix();
    let linked = ctx
        .query_column(&format!(
            "SELECT COUNT(*) FROM {prefix}term_taxonomy WHERE taxonomy = 'link_category' AND count > 0"
        ))
        .map_err(|e| e.to_string())?;
    if linked
        .first()
        .is_some_and(|n| Value::String(n.clone()).to_int() > 0)
    {
        return Err("wp-links-opml.php with non-empty link categories".into());
    }
    let charset = match wprs_options::get(ctx, "blog_charset", None) {
        Ok(Value::String(s)) => s,
        Ok(_) => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    // get_bloginfo( 'name', 'display' ), then esc_attr.
    let name = match wprs_options::get(ctx, "blogname", None) {
        Ok(Value::String(s)) => s,
        Ok(_) => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    let name = crate::login::filter(ctx, "bloginfo", &name, &[Value::String(b"name".to_vec())])?;
    let name = wprs_feeds::content::esc_attr(ctx, &name).map_err(|e| e.to_string())?;
    // do_action( 'opml_head' ): the core the_generator( 'comment' ).
    let generator =
        wprs_feeds::rss2::the_generator_of(ctx, "comment").map_err(|e| e.to_string())?;
    let now = {
        use wprs_options::transients::TransientContext;
        ctx.unix_time().map_err(|e| e.to_string())?
    };
    let date = chrono::DateTime::from_timestamp(now, 0)
        .ok_or("an unrepresentable request time")?
        .format("%a, %d %b %Y %H:%M:%S")
        .to_string();
    let mut body = Vec::new();
    body.extend_from_slice(
        b"<?xml version=\"1.0\"?>\n<opml version=\"1.0\">\n\t<head>\n\t\t<title>\n\t\tLinks for ",
    );
    body.extend_from_slice(&name);
    body.extend_from_slice(b"\t\t</title>\n\t\t<dateCreated>");
    body.extend_from_slice(date.as_bytes());
    body.extend_from_slice(b" GMT</dateCreated>\n\t\t");
    body.extend_from_slice(&generator);
    body.extend_from_slice(b"\t</head>\n\t<body>\n</body>\n</opml>\n");
    let mut content_type = b"text/xml; charset=".to_vec();
    content_type.extend_from_slice(&charset);
    Ok(Some(Response {
        status: 200,
        headers: vec![(
            "Content-Type".into(),
            String::from_utf8(content_type).map_err(|_| "a non-UTF-8 blog_charset")?,
        )],
        body,
    }))
}
