//! wp-admin/edit.php with WP_Posts_List_Table (wp-admin/includes/
//! class-wp-posts-list-table.php, class-wp-list-table.php) for posts.
use super::page::{
    Admin, esc_attr, esc_html, esc_url, lossy, nonce, option, option_bytes, user_option,
};
use super::profile::nonce_field;
use super::{Result, require_unhooked, text, unsupported};
use crate::Ctx;
use wprs_auth::cookie::AuthContext as _;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{QueryContext as _, Row};

fn field(row: &Row, name: &str) -> Vec<u8> {
    wprs_feeds::content::field(row, name)
}
fn int(bytes: &[u8]) -> i64 {
    text(bytes).to_int()
}

/// The request arguments edit.php reads (`$_GET`/`$_REQUEST`).
#[derive(Default)]
pub(crate) struct Args {
    pub get: PhpArray,
}

impl Args {
    pub(crate) fn parse(query: &str) -> Result<Self> {
        let get =
            wprs_php::functions::parse_str(query.as_bytes()).ok_or("unparseable query string")?;
        for (key, value) in get.iter() {
            let name = match key {
                Key::String(s) => lossy(s),
                Key::Int(n) => n.to_string(),
            };
            if !matches!(name.as_str(), "post_type") {
                return unsupported(&format!("edit.php with the {name} argument"));
            }
            if !matches!(value, Value::String(_)) {
                return unsupported("array edit.php arguments");
            }
        }
        Ok(Self { get })
    }
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        match self.get.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

/// admin.php's `$typenow` for edit.php.
pub(crate) fn typenow(args: &Args) -> Result<String> {
    match args.get("post_type").as_deref() {
        None | Some(b"post") => Ok("post".into()),
        Some(b"page") => Ok("page".into()),
        Some(_) => unsupported("edit.php for other post types"),
    }
}

/// The capabilities of the post and page post type objects.
struct TypeCaps {
    edit_posts: &'static str,
    edit_others_posts: &'static str,
    delete_posts: &'static str,
    create_posts: &'static str,
    publish_posts: &'static str,
}

fn type_caps(post_type: &str) -> TypeCaps {
    if post_type == "page" {
        TypeCaps {
            edit_posts: "edit_pages",
            edit_others_posts: "edit_others_pages",
            delete_posts: "delete_pages",
            create_posts: "edit_pages",
            publish_posts: "publish_pages",
        }
    } else {
        TypeCaps {
            edit_posts: "edit_posts",
            edit_others_posts: "edit_others_posts",
            delete_posts: "delete_posts",
            create_posts: "edit_posts",
            publish_posts: "publish_posts",
        }
    }
}

pub(crate) struct ListTable {
    post_type: String,
    hierarchical: bool,
    posts: Vec<Row>,
    first_post: Option<Row>,
    found_posts: i64,
    per_page: i64,
    user_posts_count: i64,
    sticky_posts_count: i64,
    get_author: Option<u64>,
    sticky: Vec<i64>,
}

const POST_HELP: [(&str, &str, &str); 4] = [
    (
        "overview",
        "Overview",
        "<p>This screen provides access to all of your posts. You can customize the display of this screen to suit your workflow.</p>",
    ),
    (
        "screen-content",
        "Screen Content",
        "<p>You can customize the display of this screen&#8217;s contents in a number of ways:</p><ul><li>You can hide/display columns based on your needs and decide how many posts to list per screen using the Screen Options tab.</li><li>You can filter the list of posts by post status using the text links above the posts list to only show posts with that status. The default view is to show all posts.</li><li>You can view posts in a simple title list or with an excerpt using the Screen Options tab.</li><li>You can refine the list to show only posts in a specific category or from a specific month by using the dropdown menus above the posts list. Click the Filter button after making your selection. You also can refine the list by clicking on the post author, category or tag in the posts list.</li></ul>",
    ),
    (
        "action-links",
        "Available Actions",
        "<p>Hovering over a row in the posts list will display action links that allow you to manage your post. You can perform the following actions:</p><ul><li><strong>Edit</strong> takes you to the editing screen for that post. You can also reach that screen by clicking on the post title.</li><li><strong>Quick Edit</strong> provides inline access to the metadata of your post, allowing you to update post details without leaving this screen.</li><li><strong>Trash</strong> removes your post from this list and places it in the Trash, from which you can permanently delete it.</li><li><strong>Preview</strong> will show you what your draft post will look like if you publish it. View will take you to your live site to view the post. Which link is available depends on your post&#8217;s status.</li></ul>",
    ),
    (
        "bulk-actions",
        "Bulk actions",
        "<p>You can also edit or move multiple posts to the Trash at once. Select the posts you want to act on using the checkboxes, then select the action you want to take from the Bulk actions menu and click Apply.</p><p>When using Bulk Edit, you can change the metadata (categories, author, etc.) for all selected posts at once. To remove a post from the grouping, just click the <span class=\"dashicons dashicons-dismiss\" aria-hidden=\"true\" style=\"font-size: 16px; width: 16px; vertical-align: middle;\"></span><span class=\"screen-reader-text\">remove</span> button next to its name in the Bulk Edit area that appears.</p>",
    ),
];

const PAGE_HELP: [(&str, &str, &str); 2] = [
    (
        "overview",
        "Overview",
        "<p>Pages are similar to posts in that they have a title, body text, and associated metadata, but they are different in that they are not part of the chronological blog stream, kind of like permanent posts. Pages are not categorized or tagged, but can have a hierarchy. You can nest pages under other pages by making one the &#8220;Parent&#8221; of the other, creating a group of pages.</p>",
    ),
    (
        "managing-pages",
        "Managing Pages",
        "<p>Managing pages is very similar to managing posts, and the screens can be customized in the same way.</p><p>You can also perform the same types of actions, including narrowing the list by using the filters, acting on a page using the action links that appear when you hover over a row, or using the Bulk actions menu to edit the metadata for multiple pages at once.</p>",
    ),
];

fn can(ctx: &mut Ctx, cap: &str, args: &[Value]) -> Result<bool> {
    wprs_auth::capabilities::current_user_can(ctx, cap.as_bytes(), args).map_err(|e| e.to_string())
}

fn sticky_posts(ctx: &mut Ctx) -> Result<Vec<i64>> {
    Ok(match option(ctx, "sticky_posts")? {
        Value::Array(ids) => ids.iter().map(|(_, v)| v.to_int()).collect(),
        _ => Vec::new(),
    })
}

/// edit.php up to admin-header.php. Err(message) dies with a 403.
pub(crate) fn prepare(
    ctx: &mut Ctx,
    admin: &mut Admin,
    _args: &Args,
) -> Result<std::result::Result<ListTable, String>> {
    for hook in [
        "disable_months_dropdown",
        "pre_months_dropdown_query",
        "months_dropdown_results",
        "disable_categories_dropdown",
        "disable_formats_dropdown",
        "restrict_manage_posts",
        "manage_posts_extra_tablenav",
        "manage_posts_columns",
        "manage_pages_columns",
        "manage_post_posts_columns",
        "manage_page_posts_columns",
        "manage_taxonomies_for_post_columns",
        "manage_taxonomies_for_page_columns",
        "manage_edit-post_columns",
        "manage_edit-page_columns",
        "manage_edit-post_sortable_columns",
        "manage_edit-page_sortable_columns",
        "default_hidden_columns",
        "hidden_columns",
        "list_table_primary_column",
        "post_row_actions",
        "page_row_actions",
        "quick_edit_enabled_for_post_type",
        "wp_list_table_show_post_checkbox",
        "display_post_states",
        "post_states_html",
        "post_date_column_status",
        "post_date_column_time",
        "post_column_taxonomy_links",
        "add_inline_data",
        "bulk_post_updated_messages",
        "views_edit-post",
        "views_edit-page",
        "bulk_actions-edit-post",
        "bulk_actions-edit-page",
        "edit_posts_per_page",
        "edit_post_per_page",
        "edit_page_per_page",
        "request",
        "editable_slug",
        "quick_edit_custom_box",
        "bulk_edit_custom_box",
        "quick_edit_show_taxonomy",
        "wp_dropdown_cats",
        "list_cats",
        "wp_dropdown_users_args",
        "wp_dropdown_users",
        "post_class",
        "post_class_taxonomies",
        "screen_settings",
        "screen_options_show_screen",
        "screen_options_show_submit",
        "view_mode_post_types",
        "manage_posts_custom_column",
        "manage_pages_custom_column",
        "manage_post_posts_custom_column",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let post_type = admin.typenow.clone();
    let caps = type_caps(&post_type);
    if !can(ctx, caps.edit_posts, &[])? {
        return Ok(Err("<h1>You need a higher level of permission.</h1><p>Sorry, you are not allowed to edit posts in this post type.</p>".into()));
    }
    let hierarchical = post_type == "page";
    let uid = admin.user_id;
    let p = ctx.table_prefix();
    // WP_Posts_List_Table::__construct.
    let user_posts_count = ctx
        .query_column(&format!("SELECT COUNT( 1 )\n\t\t\t\tFROM {p}posts\n\t\t\t\tWHERE post_type = '{post_type}'\n\t\t\t\tAND post_status NOT IN ( 'trash','auto-draft','inherit','request-pending','request-confirmed','request-failed','request-completed' )\n\t\t\t\tAND post_author = {uid}"))
        .map_err(|e| e.to_string())?
        .first()
        .map_or(0, |n| int(n));
    let mut get_author = None;
    if user_posts_count != 0 && !can(ctx, caps.edit_others_posts, &[])? {
        get_author = Some(uid);
    }
    let sticky = sticky_posts(ctx)?;
    let mut sticky_posts_count = 0;
    if !sticky.is_empty() {
        let ids: Vec<String> = sticky.iter().map(|id| id.abs().to_string()).collect();
        sticky_posts_count = ctx
            .query_column(&format!("SELECT COUNT( 1 )\n\t\t\t\t\tFROM {p}posts\n\t\t\t\t\tWHERE post_type = '{post_type}'\n\t\t\t\t\tAND post_status NOT IN ('trash', 'auto-draft')\n\t\t\t\t\tAND ID IN ({})", ids.join(", ")))
            .map_err(|e| e.to_string())?
            .first()
            .map_or(0, |n| int(n));
    }
    // prepare_items(): the list mode user setting.
    let settings = match user_option(ctx, uid, "user-settings")? {
        Value::String(s) => lossy(&s),
        _ => String::new(),
    };
    if settings
        .split('&')
        .any(|pair| pair.starts_with("posts_list_mode="))
    {
        return unsupported("the posts list mode user setting");
    }
    // wp_edit_posts_query().
    let per_page = match user_option(ctx, uid, &format!("edit_{post_type}_per_page"))? {
        Value::Bool(false) => 20,
        v => {
            let n = v.to_int();
            if n < 1 { 20 } else { n }
        }
    };
    let mut vars = PhpArray::new();
    let set = |vars: &mut PhpArray, k: &str, v: Value| {
        vars.insert(Key::from_bytes(k.as_bytes().to_vec()), v)
    };
    // WP::parse_request(): public query variables from the request.
    if let Some(author) = get_author {
        set(
            &mut vars,
            "author",
            Value::String(author.to_string().into_bytes()),
        );
    }
    set(&mut vars, "post_type", text(post_type.as_bytes()));
    set(&mut vars, "post_status", text(b""));
    set(&mut vars, "perm", text(b""));
    set(&mut vars, "order", text(b""));
    set(&mut vars, "orderby", text(b""));
    set(&mut vars, "posts_per_page", Value::Int(per_page));
    if hierarchical {
        set(&mut vars, "orderby", text(b"menu_order title"));
        set(&mut vars, "order", text(b"asc"));
        set(&mut vars, "posts_per_page", Value::Int(-1));
        set(&mut vars, "posts_per_archive_page", Value::Int(-1));
        set(&mut vars, "fields", text(b"id=>parent"));
    }
    let mut query = wprs_query::wp_query::WpQuery::new_main(false);
    query.admin = true;
    query.query(ctx, vars).map_err(|e| e.to_string())?;
    let (posts, found_posts) = if hierarchical {
        // _display_rows_hierarchical(): top-level pages in query order.
        let mut rows = Vec::new();
        for page in &query.posts {
            if int(&field(page, "post_parent")) != 0 {
                return unsupported("child pages in the list table");
            }
            let id = int(&field(page, "ID"));
            let full = wprs_theme::comments::get_post(ctx, id)
                .map_err(|e| e.to_string())?
                .ok_or("listed page vanished")?;
            rows.push(full);
        }
        if rows.len() > usize::try_from(per_page).unwrap_or(0) {
            return unsupported("paginated hierarchical lists");
        }
        let count = query.post_count;
        (rows, count)
    } else {
        (query.posts, query.found_posts)
    };
    let first_post = posts.first().cloned();
    // Title, help tabs, screen reader content and the per_page option.
    if hierarchical {
        admin.title = "Pages".into();
        admin.parent_file = "edit.php?post_type=page".into();
        admin.submenu_file = Some("edit.php?post_type=page".into());
        for (id, title, content) in PAGE_HELP {
            admin
                .screen
                .help_tabs
                .push((id.into(), title.into(), content.into()));
        }
        admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/pages-screen/\">Documentation on Managing Pages</a></p><p><a href=\"https://wordpress.org/support/forums/\">Support forums</a></p>".into();
    } else {
        admin.title = "Posts".into();
        admin.parent_file = "edit.php".into();
        admin.submenu_file = Some("edit.php".into());
        for (id, title, content) in POST_HELP {
            admin
                .screen
                .help_tabs
                .push((id.into(), title.into(), content.into()));
        }
        admin.screen.help_sidebar = "<p><strong>For more information:</strong></p><p><a href=\"https://wordpress.org/documentation/article/posts-screen/\">Documentation on Managing Posts</a></p><p><a href=\"https://wordpress.org/support/forums/\">Support forums</a></p>".into();
    }
    admin.enqueue_script("inline-edit-post")?;
    admin.enqueue_script("heartbeat")?;
    Ok(Ok(ListTable {
        post_type,
        hierarchical,
        posts,
        first_post,
        found_posts,
        per_page,
        user_posts_count,
        sticky_posts_count,
        get_author,
        sticky,
    }))
}

/// The Columns, Pagination and View mode screen options.
pub(crate) fn screen_options(_ctx: &mut Ctx, table: &ListTable) -> Result<String> {
    let mut out =
        String::from("\t\t<fieldset class=\"metabox-prefs\">\n\t\t<legend>Columns</legend>\n\t\t");
    let columns: &[(&str, &str)] = if table.hierarchical {
        &[
            ("author", "Author"),
            ("comments", "Comments"),
            ("date", "Date"),
        ]
    } else {
        &[
            ("author", "Author"),
            ("categories", "Categories"),
            ("tags", "Tags"),
            ("comments", "Comments"),
            ("date", "Date"),
        ]
    };
    let labels: Vec<String> = columns
        .iter()
        .map(|(id, label)| format!("<label><input class=\"hide-column-tog\" name=\"{id}-hide\" type=\"checkbox\" id=\"{id}-hide\" value=\"{id}\" checked='checked' />{label}</label>"))
        .collect();
    out.push_str(&labels.join("\n"));
    let option = format!("edit_{}_per_page", table.post_type);
    out.push_str(&format!("\n\t\t</fieldset>\n\t\t\t\t<fieldset class=\"screen-options\">\n\t\t<legend>Pagination</legend>\n\t\t\t\t\t\t\t<label for=\"{option}\">Number of items per page:</label>\n\t\t\t\t<input type=\"number\" step=\"1\" min=\"1\" max=\"999\" class=\"screen-per-page small-text\" name=\"wp_screen_options[value]\"\n\t\t\t\t\tid=\"{option}\"\n\t\t\t\t\tvalue=\"{}\" />\n\t\t\t\t\t\t\t<input type=\"hidden\" name=\"wp_screen_options[option]\" value=\"{option}\" />\n\t\t</fieldset>\n\t\t\t\t<fieldset class=\"metabox-prefs view-mode\">\n\t\t\t<legend>View mode</legend>\n\t\t\t<label for=\"list-view-mode\">\n\t\t\t\t<input id=\"list-view-mode\" type=\"radio\" name=\"mode\" value=\"list\"  checked='checked' />\n\t\t\t\tCompact view\t\t\t</label>\n\t\t\t<label for=\"excerpt-view-mode\">\n\t\t\t\t<input id=\"excerpt-view-mode\" type=\"radio\" name=\"mode\" value=\"excerpt\"  />\n\t\t\t\tExtended view\t\t\t</label>\n\t\t</fieldset>\n\t\t<p class=\"submit\"><input type=\"submit\" name=\"screen-options-apply\" id=\"screen-options-apply\" class=\"button button-primary\" value=\"Apply\"  /></p>", table.per_page));
    Ok(out)
}

/// number_format_i18n() for the default locale.
fn number(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// wp_count_posts( $type, 'readable' ) as status => count.
fn count_posts(ctx: &mut Ctx, post_type: &str, uid: u64) -> Result<Vec<(String, i64)>> {
    require_unhooked(ctx, "wp_count_posts")?;
    let p = ctx.table_prefix();
    let mut sql = format!(
        "SELECT post_status, COUNT( * ) AS num_posts FROM {p}posts WHERE post_type = '{post_type}'"
    );
    let read_private = if post_type == "page" {
        "read_private_pages"
    } else {
        "read_private_posts"
    };
    if !can(ctx, read_private, &[])? {
        sql.push_str(&format!(
            " AND (post_status != 'private' OR ( post_author = {uid} AND post_status = 'private' ))"
        ));
    }
    sql.push_str(" GROUP BY post_status");
    let rows = ctx.query_rows(&sql).map_err(|e| e.to_string())?;
    let mut counts: Vec<(String, i64)> = wprs_model::registry::POST_STATUSES
        .iter()
        .map(|s| (s.name.to_string(), 0))
        .collect();
    for row in rows {
        let status = lossy(&field(&row, "post_status"));
        let n = int(&field(&row, "num_posts"));
        match counts.iter_mut().find(|(s, _)| *s == status) {
            Some(entry) => entry.1 = n,
            None => counts.push((status, n)),
        }
    }
    Ok(counts)
}

/// WP_Posts_List_Table::views().
fn views(ctx: &mut Ctx, admin: &Admin, table: &ListTable) -> Result<String> {
    let post_type = &table.post_type;
    let counts = count_posts(ctx, post_type, admin.user_id)?;
    let count = |name: &str| {
        counts
            .iter()
            .find(|(s, _)| s == name)
            .map_or(0, |(_, n)| *n)
    };
    let mut total: i64 = counts.iter().map(|(_, n)| n).sum();
    for st in wprs_model::registry::POST_STATUSES
        .iter()
        .filter(|s| !s.show_in_admin_all_list)
    {
        total -= count(st.name);
    }
    let uid = admin.user_id;
    let mut links: Vec<(String, String, String, bool)> = Vec::new();
    let mut all_url = format!("edit.php?post_type={post_type}");
    let mut mine = None;
    if table.user_posts_count != 0 && table.user_posts_count != total {
        let current = table.get_author == Some(uid);
        mine = Some((
            format!("edit.php?post_type={post_type}&#038;author={uid}"),
            format!(
                "Mine <span class=\"count\">({})</span>",
                number(table.user_posts_count)
            ),
            current,
        ));
        all_url.push_str("&#038;all_posts=1");
    }
    // is_base_request(): only post_type (and an empty all_posts) in $_GET.
    let base = table.get_author.is_none();
    links.push((
        "all".into(),
        all_url,
        format!("All <span class=\"count\">({})</span>", number(total)),
        base,
    ));
    if let Some((url, label, current)) = mine {
        links.push(("mine".into(), url, label, current));
    }
    // get_available_post_statuses(): statuses with at least one post of the type.
    let avail: Vec<String> = counts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(s, _)| s.clone())
        .collect();
    let labels = [
        ("publish", "Published"),
        ("future", "Scheduled"),
        ("draft", "Drafts"),
        ("pending", "Pending"),
        ("private", "Private"),
        ("trash", "Trash"),
    ];
    for (status, label) in labels {
        let n = count(status);
        if !avail.iter().any(|s| s == status) || n == 0 {
            continue;
        }
        let label = match (status, n) {
            ("draft", 1) => "Draft",
            _ => label,
        };
        links.push((
            status.into(),
            format!("edit.php?post_status={status}&#038;post_type={post_type}"),
            format!("{label} <span class=\"count\">({})</span>", number(n)),
            false,
        ));
    }
    if table.sticky_posts_count != 0 {
        let at = links
            .iter()
            .position(|l| l.0 == "publish")
            .or_else(|| links.iter().position(|l| l.0 == "all"))
            .unwrap_or(0)
            + 1;
        links.insert(
            at,
            (
                "sticky".into(),
                format!("edit.php?post_type={post_type}&#038;show_sticky=1"),
                format!(
                    "Sticky <span class=\"count\">({})</span>",
                    number(table.sticky_posts_count)
                ),
                false,
            ),
        );
    }
    let noun = if table.hierarchical { "pages" } else { "posts" };
    let mut out =
        format!("<h2 class='screen-reader-text'>Filter {noun} list</h2><ul class='subsubsub'>\n");
    let items: Vec<String> = links
        .into_iter()
        .map(|(class, url, label, current)| {
            let current = if current {
                " class=\"current\" aria-current=\"page\""
            } else {
                ""
            };
            format!("\t<li class='{class}'><a href=\"{url}\"{current}>{label}</a>")
        })
        .collect();
    out.push_str(&items.join(" |</li>\n"));
    out.push_str("</li>\n</ul>");
    Ok(out)
}

/// The month and category filters of extra_tablenav( 'top' ).
fn filters(ctx: &mut Ctx, table: &ListTable) -> Result<String> {
    let p = ctx.table_prefix();
    let post_type = &table.post_type;
    let rows = ctx
        .query_rows(&format!("SELECT DISTINCT YEAR( post_date ) AS year, MONTH( post_date ) AS month\n\t\t\t\t\tFROM {p}posts\n\t\t\t\t\tWHERE post_type = '{post_type}'\n\t\t\t\t\tAND post_status != 'auto-draft' AND post_status != 'trash'\n\t\t\t\t\tORDER BY post_date DESC"))
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    let months: Vec<(i64, i64)> = rows
        .iter()
        .map(|r| (int(&field(r, "year")), int(&field(r, "month"))))
        .collect();
    if !(months.is_empty() || (months.len() == 1 && months[0].1 == 0)) {
        out.push_str("\t\t<label for=\"filter-by-date\" class=\"screen-reader-text\">Filter by date</label>\n\t\t<select name=\"m\" id=\"filter-by-date\">\n\t\t\t<option selected='selected' value=\"0\">All dates</option>\n\t\t");
        const NAMES: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        for (year, month) in months {
            if year == 0 {
                continue;
            }
            let name = NAMES
                .get(usize::try_from(month - 1).unwrap_or(99))
                .ok_or("month out of range")?;
            out.push_str(&format!(
                "<option  value='{year}{month:02}'>{name} {year}</option>\n"
            ));
        }
        out.push_str("\t\t</select>\n\t\t");
    }
    if table.hierarchical {
        out.push_str("<input type=\"submit\" name=\"filter_action\" id=\"post-query-submit\" class=\"button button-compact\" value=\"Filter\"  />");
        return Ok(out);
    }
    // categories_dropdown(): wp_dropdown_categories( hide_empty 0, hierarchical, orderby name ).
    out.push_str("<label class=\"screen-reader-text\" for=\"cat\">Filter by category</label>");
    let cats = ctx
        .query_rows(&format!("SELECT t.term_id, t.name, tt.parent FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE tt.taxonomy IN ('category') ORDER BY t.name ASC"))
        .map_err(|e| e.to_string())?;
    if cats.iter().any(|c| int(&field(c, "parent")) != 0) {
        return unsupported("nested category filters");
    }
    out.push_str("<select  name='cat' id='cat' class='postform'>\n\t<option value='0'>All Categories</option>\n");
    for cat in &cats {
        let name = esc_html(ctx, &field(cat, "name"))?;
        out.push_str(&format!(
            "\t<option class=\"level-0\" value=\"{}\">{name}</option>\n",
            int(&field(cat, "term_id"))
        ));
    }
    out.push_str("</select>\n");
    // formats_dropdown(): only with used post formats.
    let formats = ctx
        .query_column(&format!(
            "SELECT COUNT(*) FROM {p}term_taxonomy WHERE taxonomy = 'post_format' AND count > 0"
        ))
        .map_err(|e| e.to_string())?;
    if formats.first().is_some_and(|n| n != b"0") {
        return unsupported("the post format filter");
    }
    out.push_str("<input type=\"submit\" name=\"filter_action\" id=\"post-query-submit\" class=\"button button-compact\" value=\"Filter\"  />");
    Ok(out)
}

/// display_tablenav( $which ).
fn tablenav(ctx: &mut Ctx, table: &ListTable, which: &str, total: i64) -> Result<String> {
    let caps = type_caps(&table.post_type);
    let mut out = String::new();
    if which == "top" {
        out.push_str(&nonce_field(ctx, "bulk-posts", "_wpnonce")?);
    }
    out.push_str(&format!("\t<div class=\"tablenav {which}\">\n\n"));
    if !table.posts.is_empty() {
        let mut actions = Vec::new();
        if can(ctx, caps.edit_posts, &[])? {
            actions.push(("edit", "Bulk edit"));
        }
        if can(ctx, caps.delete_posts, &[])? {
            actions.push(("trash", "Move to Trash"));
        }
        let (suffix, name, id) = if which == "top" {
            ("top", "action", "doaction")
        } else {
            ("bottom", "action2", "doaction2")
        };
        out.push_str(&format!("\t\t\t\t<div class=\"alignleft actions bulkactions\">\n\t\t\t<label for=\"bulk-action-selector-{suffix}\" class=\"screen-reader-text\">Select bulk action</label><select name=\"{name}\" id=\"bulk-action-selector-{suffix}\">\n<option value=\"-1\">Bulk actions</option>\n"));
        for (value, label) in actions {
            let class = if value == "edit" {
                " class=\"hide-if-no-js\""
            } else {
                ""
            };
            out.push_str(&format!(
                "\t<option value=\"{value}\"{class}>{label}</option>\n"
            ));
        }
        out.push_str(&format!("</select>\n<input type=\"submit\" name=\"bulk_action\" id=\"{id}\" class=\"button action button-compact\" value=\"Apply\"  />\n\t\t</div>\n\t\t\t"));
    }
    out.push_str("\t<div class=\"alignleft actions\">\n\t\t");
    if which == "top" {
        out.push_str(&filters(ctx, table)?);
    }
    out.push_str("\t\t</div>\n\t\t");
    out.push_str(&pagination(table, which, total));
    out.push_str("\n\t\t<br class=\"clear\" />\n\t</div>\n\t\t");
    Ok(out)
}

/// WP_List_Table::pagination() for a single page.
fn pagination(table: &ListTable, which: &str, total: i64) -> String {
    let pages = if table.per_page > 0 {
        (total + table.per_page - 1) / table.per_page
    } else {
        1
    };
    let items = if total == 1 {
        "1 item".to_string()
    } else {
        format!("{} items", number(total))
    };
    let class = if pages <= 1 { " one-page" } else { "" };
    let current = if which == "bottom" {
        format!(
            "<span class=\"screen-reader-text\">Current Page</span><span id=\"table-paging\" class=\"paging-input\"><span class=\"tablenav-paging-text\">1 of <span class='total-pages'>{}</span></span></span>",
            number(pages.max(1))
        )
    } else {
        format!(
            "<span class=\"paging-input\"><label for=\"current-page-selector\" class=\"screen-reader-text\">Current Page</label><input class='current-page' id='current-page-selector' type='text'\n\t\t\t\t\tname='paged' value='1' size='1' aria-describedby='table-paging' /><span class='tablenav-paging-text'> of <span class='total-pages'>{}</span></span></span>",
            number(pages.max(1))
        )
    };
    format!(
        "<div class='tablenav-pages{class}'><span class=\"displaying-num\">{items}</span>\n<span class='pagination-links'><span class=\"tablenav-pages-navspan button disabled\" aria-hidden=\"true\">&laquo;</span>\n<span class=\"tablenav-pages-navspan button disabled\" aria-hidden=\"true\">&lsaquo;</span>\n{current}\n<span class=\"tablenav-pages-navspan button disabled\" aria-hidden=\"true\">&rsaquo;</span>\n<span class=\"tablenav-pages-navspan button disabled\" aria-hidden=\"true\">&raquo;</span></span></div>"
    )
}

/// A list table column: key, label, sortable (orderby, desc_first, abbr,
/// orderby text, initial order).
type Column = (
    &'static str,
    &'static str,
    Option<(&'static str, bool, &'static str, &'static str, &'static str)>,
);

fn columns(hierarchical: bool) -> Vec<Column> {
    let comments = "<span class=\"vers comment-grey-bubble\" title=\"Comments\" aria-hidden=\"true\"></span><span class=\"screen-reader-text\">Comments</span>";
    let comments_sort = Some((
        "comment_count",
        false,
        "Comments",
        "Table ordered by Comments.",
        "",
    ));
    if hierarchical {
        vec![
            ("cb", "", None),
            (
                "title",
                "Title",
                Some((
                    "title",
                    false,
                    "Title",
                    "Table ordered by Hierarchical Menu Order and Title.",
                    "asc",
                )),
            ),
            ("author", "Author", None),
            ("comments", comments, comments_sort),
            (
                "date",
                "Date",
                Some(("date", true, "Date", "Table ordered by Date.", "")),
            ),
        ]
    } else {
        vec![
            ("cb", "", None),
            (
                "title",
                "Title",
                Some(("title", false, "Title", "Table ordered by Title.", "")),
            ),
            ("author", "Author", None),
            ("categories", "Categories", None),
            ("tags", "Tags", None),
            ("comments", comments, comments_sort),
            (
                "date",
                "Date",
                Some(("date", true, "Date", "Table ordered by Date.", "desc")),
            ),
        ]
    }
}

/// print_table_description().
fn table_description(table: &ListTable) -> String {
    let (mut current_orderby, mut current_order) = (String::new(), "asc".to_string());
    for (_, _, sort) in columns(table.hierarchical) {
        let Some((orderby, _, _, text, initial)) = sort else {
            continue;
        };
        if current_orderby.is_empty() && !initial.is_empty() {
            current_orderby = orderby.into();
            current_order = initial.into();
        }
        if current_orderby == orderby {
            let order = if current_order == "asc" {
                "Ascending."
            } else {
                "Descending."
            };
            return format!("<caption class=\"screen-reader-text\">{text} {order}</caption>");
        }
    }
    String::new()
}

/// print_column_headers( $with_id ).
fn column_headers(ctx: &mut Ctx, table: &ListTable, cb_id: u32) -> Result<String> {
    let with_id = cb_id == 1;
    let host = lossy(&ctx.request_host.clone());
    let uri = lossy(&ctx.request_uri.clone());
    let current_url = format!("http://{host}{uri}");
    let current_url = wprs_formatting::query_arg::add_query_arg(
        ctx,
        &[(b"paged".to_vec(), Value::Bool(false))],
        current_url.as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    let (mut current_orderby, mut current_order) = (String::new(), "asc".to_string());
    let mut out = String::new();
    for (key, label, sort) in columns(table.hierarchical) {
        let mut class = vec!["manage-column".to_string(), format!("column-{key}")];
        let (mut aria, mut abbr_attr, mut order_text) =
            (String::new(), String::new(), String::new());
        let mut display = label.to_string();
        if key == "cb" {
            class.push("check-column".into());
            display = format!(
                "<input id=\"cb-select-all-{cb_id}\" type=\"checkbox\" />\n\t\t\t<label for=\"cb-select-all-{cb_id}\"><span class=\"screen-reader-text\">Select All</span></label>"
            );
        } else if key == "comments" {
            class.push("num".into());
        }
        if key == "title" {
            class.push("column-primary".into());
        }
        if let Some((orderby, desc_first, abbr, _, initial)) = sort {
            if current_orderby.is_empty() && !initial.is_empty() {
                current_orderby = orderby.into();
                current_order = initial.into();
            }
            let order;
            if current_orderby == orderby {
                if current_order == "asc" {
                    order = "desc";
                    aria = " aria-sort=\"ascending\"".into();
                } else {
                    order = "asc";
                    aria = " aria-sort=\"descending\"".into();
                }
                class.push("sorted".into());
                class.push(current_order.clone());
            } else {
                order = if desc_first { "desc" } else { "asc" };
                class.push("sortable".into());
                class.push(if order == "desc" { "asc" } else { "desc" }.into());
                order_text = format!(
                    " <span class=\"screen-reader-text\">{}</span>",
                    if order == "asc" {
                        "Sort ascending."
                    } else {
                        "Sort descending."
                    }
                );
            }
            abbr_attr = format!(" abbr=\"{abbr}\"");
            let url = wprs_formatting::query_arg::add_query_arg(
                ctx,
                &[
                    (b"orderby".to_vec(), text(orderby.as_bytes())),
                    (b"order".to_vec(), text(order.as_bytes())),
                ],
                &current_url,
            )
            .map_err(|e| e.to_string())?;
            let url = esc_url(ctx, &url)?;
            display = format!(
                "<a href=\"{url}\"><span>{display}</span><span class=\"sorting-indicators\"><span class=\"sorting-indicator asc\" aria-hidden=\"true\"></span><span class=\"sorting-indicator desc\" aria-hidden=\"true\"></span></span>{order_text}</a>"
            );
        }
        let tag = if key == "cb" { "td" } else { "th" };
        let scope = if tag == "th" { "scope=\"col\"" } else { "" };
        let id = if with_id {
            format!("id='{key}'")
        } else {
            String::new()
        };
        out.push_str(&format!(
            "<{tag} {scope} {id} class='{}' {aria} {abbr_attr}>{display}</{tag}>",
            class.join(" ")
        ));
    }
    Ok(out)
}

/// get_the_title() in wp-admin (no Protected:/Private: prefixes), then the
/// esc_html the list table adds to `the_title`.
fn admin_title(ctx: &mut Ctx, post: &Row) -> Result<String> {
    let title = field(post, "post_title");
    let id = wprs_query::wp_query::post_id(post);
    let filtered =
        wprs_hooks::apply_filters(ctx, "the_title", Value::String(title), &[Value::Int(id)]);
    let filtered = match filtered {
        Value::String(s) => s,
        _ => return unsupported("non-string the_title results"),
    };
    esc_html(ctx, &filtered)
}

/// _draft_or_post_title().
fn draft_or_post_title(ctx: &mut Ctx, post: &Row) -> Result<String> {
    let title = admin_title(ctx, post)?;
    let title = if title.is_empty() {
        "(no title)".to_string()
    } else {
        title
    };
    esc_html(ctx, title.as_bytes())
}

fn terms(ctx: &mut Ctx, id: i64, taxonomy: &str) -> Result<Vec<Row>> {
    wprs_feeds::terms::get_the_terms(ctx, id, taxonomy).map_err(|e| e.to_string())
}

/// esc_textarea(): htmlspecialchars( ENT_QUOTES ) for UTF-8 text.
fn esc_textarea(value: &[u8]) -> Result<Vec<u8>> {
    let Ok(value) = std::str::from_utf8(value) else {
        return unsupported("esc_textarea for invalid UTF-8");
    };
    Ok(value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
        .into_bytes())
}

/// mysql2date( $format, post_date ) for the fixed formats used here.
fn date_parts(post: &Row) -> Result<chrono::NaiveDateTime> {
    let date = lossy(&field(post, "post_date"));
    chrono::NaiveDateTime::parse_from_str(&date, "%Y-%m-%d %H:%M:%S")
        .map_err(|_| format!("unparseable post date {date}"))
}

/// One WP_Posts_List_Table::single_row().
fn row(
    ctx: &mut Ctx,
    admin: &Admin,
    table: &ListTable,
    post: &Row,
    pending: i64,
    now: chrono::NaiveDateTime,
) -> Result<String> {
    let id = wprs_query::wp_query::post_id(post);
    let uid = admin.user_id;
    let site = lossy(&option_bytes(ctx, "siteurl")?);
    let status = lossy(&field(post, "post_status"));
    let author = int(&field(post, "post_author"));
    if int(&field(post, "post_parent")) != 0 {
        return unsupported("posts with a parent in the list table");
    }
    let post_type = lossy(&field(post, "post_type"));
    if post_type != table.post_type {
        return unsupported("other post types in the posts list");
    }
    let lock = wprs_query::QueryContext::query_column(ctx, &format!("SELECT meta_value FROM {}postmeta WHERE post_id = {id} AND meta_key = '_edit_lock' LIMIT 1", ctx.table_prefix()))
        .map_err(|e| e.to_string())?;
    if !lock.is_empty() {
        return unsupported("post edit locks");
    }
    // get_post_class( 'iedit author-… level-0', $post_id ) in wp-admin.
    let mut classes = vec![
        "iedit".to_string(),
        format!(
            "author-{}",
            if u64::try_from(author).ok() == Some(uid) {
                "self"
            } else {
                "other"
            }
        ),
        "level-0".into(),
        format!("post-{id}"),
        format!("type-{post_type}"),
        format!("status-{status}"),
    ];
    if !table.hierarchical {
        let formats = terms(ctx, id, "post_format")?;
        if !formats.is_empty() {
            return unsupported("post formats in the list table");
        }
        classes.push("format-standard".into());
    }
    let password = field(post, "post_password");
    let password_required = wprs_feeds::content::post_password_required(ctx, post);
    if password_required {
        classes.push("post-password-required".into());
    } else if !password.is_empty() {
        classes.push("post-password-protected".into());
    }
    let thumb = wprs_query::QueryContext::query_column(ctx, &format!("SELECT meta_value FROM {}postmeta WHERE post_id = {id} AND meta_key = '_thumbnail_id' LIMIT 1", ctx.table_prefix()))
        .map_err(|e| e.to_string())?;
    if !thumb.is_empty() {
        return unsupported("featured images in the list table");
    }
    let is_sticky = table.sticky.contains(&id);
    if is_sticky {
        classes.push("status-sticky".into());
    }
    classes.push("hentry".into());
    let (categories, tags) = if table.hierarchical {
        (Vec::new(), Vec::new())
    } else {
        (terms(ctx, id, "category")?, terms(ctx, id, "post_tag")?)
    };
    for (prefix, list) in [("category", &categories), ("tag", &tags)] {
        for term in list.iter() {
            let slug = field(term, "slug");
            let class = super::page::sanitize_html_class(
                ctx,
                &slug,
                &int(&field(term, "term_id")).to_string(),
            )?;
            classes.push(format!("{prefix}-{class}"));
        }
    }
    let can_edit = can(ctx, "edit_post", &[Value::Int(id)])?;
    let title = draft_or_post_title(ctx, post)?;
    let mut out = format!(
        "\t\t\t\t<tr id=\"post-{id}\" class=\"{}\">\n\t\t\t",
        classes.join(" ")
    );
    // column_cb.
    out.push_str("<td class=\"check-column\">");
    if can_edit {
        out.push_str(&format!("\t\t\t<input id=\"cb-select-{id}\" type=\"checkbox\" name=\"post[]\" value=\"{id}\" />\n\t\t\t<label for=\"cb-select-{id}\">\n\t\t\t\t<span class=\"screen-reader-text\">\n\t\t\t\tSelect {title}\t\t\t\t</span>\n\t\t\t</label>\n\t\t\t<div class=\"locked-indicator\">\n\t\t\t\t<span class=\"locked-indicator-icon\" aria-hidden=\"true\"></span>\n\t\t\t\t<span class=\"screen-reader-text\">\n\t\t\t\t&#8220;{title}&#8221; is locked\t\t\t\t</span>\n\t\t\t</div>\n\t\t\t"));
    }
    out.push_str("</td>");
    // Title column.
    let raw_title = field(post, "post_title");
    let aria = if raw_title.is_empty() || raw_title == b"0" {
        b"no title".to_vec()
    } else {
        raw_title.clone()
    };
    let aria = esc_attr(ctx, &aria)?;
    out.push_str(&format!("<th scope=\"row\" class=\"title column-title has-row-actions column-primary page-title\" data-colname=\"Title\" aria-label=\"{aria}\">"));
    let edit_link = format!("{site}/wp-admin/post.php?post={id}&amp;action=edit");
    if can_edit && status != "trash" {
        out.push_str("<div class=\"locked-info\"><span class=\"locked-avatar\"></span> <span class=\"locked-text\"></span></div>\n");
    }
    out.push_str("<strong>");
    if can_edit && status != "trash" {
        out.push_str(&format!(
            "<a class=\"row-title\" href=\"{edit_link}\">{title}</a>"
        ));
    } else {
        out.push_str(&format!("<span>{title}</span>"));
    }
    // _post_states().
    let mut states = Vec::new();
    if !password.is_empty() {
        states.push("Password protected");
    }
    if status == "private" {
        states.push("Private");
    }
    if status == "draft" {
        if wprs_query::QueryContext::query_column(ctx, &format!("SELECT meta_value FROM {}postmeta WHERE post_id = {id} AND meta_key = '_customize_changeset_uuid' LIMIT 1", ctx.table_prefix())).map_err(|e| e.to_string())?.first().is_some_and(|v| !v.is_empty()) {
            return unsupported("customization drafts");
        }
        states.push("Draft");
    }
    if status == "pending" {
        states.push("Pending");
    }
    if is_sticky {
        states.push("Sticky");
    }
    if status == "future" {
        states.push("Scheduled");
    }
    if option_bytes(ctx, "show_on_front")? == b"page" {
        if int(&option_bytes(ctx, "page_on_front")?) == id {
            states.push("Front Page");
        }
        if int(&option_bytes(ctx, "page_for_posts")?) == id {
            states.push("Posts Page");
        }
    }
    if int(&option_bytes(ctx, "wp_page_for_privacy_policy")?) == id {
        states.push("Privacy Policy Page");
    }
    if !states.is_empty() {
        out.push_str(" &mdash; ");
        let n = states.len();
        for (i, state) in states.iter().enumerate() {
            let suffix = if i + 1 < n { ", " } else { "" };
            out.push_str(&format!("<span class='post-state'>{state}{suffix}</span>"));
        }
    }
    out.push_str("</strong>\n");
    // get_inline_data().
    if can_edit {
        let date = date_parts(post)?;
        let inline_title = esc_textarea(wprs_formatting::protocols::trim(&raw_title))?;
        let esc = |ctx: &mut Ctx, name: &str| esc_html(ctx, &field(post, name));
        let comment_status = esc(ctx, "comment_status")?;
        let ping_status = esc(ctx, "ping_status")?;
        let status_html = esc(ctx, "post_status")?;
        let password_html = esc_html(ctx, &password)?;
        let cat_ids: Vec<String> = categories
            .iter()
            .map(|t| int(&field(t, "term_id")).to_string())
            .collect();
        let tag_names: Vec<Vec<u8>> = tags.iter().map(|t| field(t, "name")).collect();
        let tag_list = esc_html(ctx, &tag_names.join(b", ".as_slice()))?;
        let template = wprs_query::QueryContext::query_column(ctx, &format!("SELECT meta_value FROM {}postmeta WHERE post_id = {id} AND meta_key = '_wp_page_template' LIMIT 1", ctx.table_prefix())).map_err(|e| e.to_string())?;
        // `$post->page_template ? esc_html( $post->page_template ) : 'default'`.
        let page_template = match template.first() {
            Some(t) if !t.is_empty() && t != b"0" => esc_html(ctx, t)?,
            _ => "default".to_string(),
        };
        out.push_str(&format!(
            "\n<div class=\"hidden\" id=\"inline_{id}\">\n\t<div class=\"post_title\">{}</div>\n\t<div class=\"post_name\">{}</div>\n\t<div class=\"post_author\">{author}</div>\n\t<div class=\"comment_status\">{comment_status}</div>\n\t<div class=\"ping_status\">{ping_status}</div>\n\t<div class=\"_status\">{status_html}</div>\n\t<div class=\"jj\">{}</div>\n\t<div class=\"mm\">{}</div>\n\t<div class=\"aa\">{}</div>\n\t<div class=\"hh\">{}</div>\n\t<div class=\"mn\">{}</div>\n\t<div class=\"ss\">{}</div>\n\t<div class=\"post_password\">{password_html}</div>{}</div>",
            lossy(&inline_title),
            lossy(&field(post, "post_name")),
            date.format("%d"),
            date.format("%m"),
            date.format("%Y"),
            date.format("%H"),
            date.format("%M"),
            date.format("%S"),
            if table.hierarchical {
                format!("<div class=\"post_parent\">{}</div><div class=\"page_template\">{page_template}</div><div class=\"menu_order\">{}</div>", int(&field(post, "post_parent")), int(&field(post, "menu_order")))
            } else {
                format!("<div class=\"page_template\">{page_template}</div><div class=\"post_category\" id=\"category_{id}\">{}</div><div class=\"tags_input\" id=\"post_tag_{id}\">{tag_list}</div><div class=\"sticky\">{}</div><div class=\"post_format\"></div>", cat_ids.join(","), if is_sticky { "sticky" } else { "" })
            },
        ));
    }
    // handle_row_actions().
    let mut actions: Vec<(String, String)> = Vec::new();
    if can_edit && status != "trash" {
        actions.push((
            "edit".into(),
            format!(
                "<a href=\"{edit_link}\" aria-label=\"{}\">Edit</a>",
                esc_attr(ctx, format!("Edit &#8220;{title}&#8221;").as_bytes())?
            ),
        ));
        actions.push(("inline hide-if-no-js".into(), format!("<button type=\"button\" class=\"button-link editinline\" aria-label=\"{}\" aria-expanded=\"false\">Quick&nbsp;Edit</button>", esc_attr(ctx, format!("Quick edit &#8220;{title}&#8221; inline").as_bytes())?)));
    }
    if can(ctx, "delete_post", &[Value::Int(id)])? {
        if status == "trash" {
            return unsupported("trashed posts in the list table");
        }
        let n = nonce(ctx, &format!("trash-post_{id}"))?;
        actions.push(("trash".into(), format!("<a href=\"{site}/wp-admin/post.php?post={id}&amp;action=trash&amp;_wpnonce={n}\" class=\"submitdelete\" aria-label=\"{}\">Trash</a>", esc_attr(ctx, format!("Move &#8220;{title}&#8221; to the Trash").as_bytes())?)));
    }
    let permalink =
        lossy(&wprs_feeds::content::get_permalink(ctx, post).map_err(|e| e.to_string())?);
    if matches!(status.as_str(), "pending" | "draft" | "future") {
        if can_edit {
            let preview = esc_url(ctx, format!("{permalink}&preview=true").as_bytes())?;
            if !permalink.contains('?') {
                return unsupported("preview links with pretty permalinks");
            }
            actions.push((
                "view".into(),
                format!(
                    "<a href=\"{preview}\" rel=\"bookmark\" aria-label=\"{}\">Preview</a>",
                    esc_attr(ctx, format!("Preview &#8220;{title}&#8221;").as_bytes())?
                ),
            ));
        }
    } else if status != "trash" {
        actions.push((
            "view".into(),
            format!(
                "<a href=\"{permalink}\" rel=\"bookmark\" aria-label=\"{}\">View</a>",
                esc_attr(ctx, format!("View &#8220;{title}&#8221;").as_bytes())?
            ),
        ));
    }
    // row_actions().
    if !actions.is_empty() {
        out.push_str("<div class=\"row-actions\">");
        let n = actions.len();
        for (i, (class, link)) in actions.iter().enumerate() {
            let sep = if i + 1 == n { "" } else { " | " };
            out.push_str(&format!("<span class='{class}'>{link}{sep}</span>"));
        }
        out.push_str("</div><button type=\"button\" class=\"toggle-row\"><span class=\"screen-reader-text\">Show more details</span></button>");
    }
    out.push_str("</th>");
    // Author.
    let author_name = wprs_query::QueryContext::query_column(
        ctx,
        &format!(
            "SELECT display_name FROM {}users WHERE ID = {author} LIMIT 1",
            ctx.table_prefix()
        ),
    )
    .map_err(|e| e.to_string())?
    .into_iter()
    .next()
    .unwrap_or_default();
    out.push_str("<td class='author column-author' data-colname=\"Author\">");
    if author_name.is_empty() {
        out.push_str("<span aria-hidden=\"true\">&#8212;</span><span class=\"screen-reader-text\">(no author)</span>");
    } else {
        out.push_str(&format!(
            "<a href=\"edit.php?post_type={post_type}&#038;author={author}\">{}</a>",
            esc_html(ctx, &author_name)?
        ));
    }
    out.push_str("</td>");
    // Taxonomy columns.
    let taxonomy_columns = if table.hierarchical {
        Vec::new()
    } else {
        vec![
            (
                "categories",
                "Categories",
                &categories,
                "category_name",
                "Uncategorized",
            ),
            ("tags", "Tags", &tags, "tag", "No tags"),
        ]
    };
    for (class, label, list, var, none) in taxonomy_columns {
        out.push_str(&format!(
            "<td class='{class} column-{class}' data-colname=\"{label}\">"
        ));
        if list.is_empty() {
            out.push_str(&format!("<span aria-hidden=\"true\">&#8212;</span><span class=\"screen-reader-text\">{none}</span>"));
        } else {
            let mut links = Vec::new();
            for term in list.iter() {
                let slug = lossy(&field(term, "slug"));
                let name = esc_html(ctx, &field(term, "name"))?;
                links.push(format!("<a href=\"edit.php?{var}={slug}\">{name}</a>"));
            }
            out.push_str(&links.join(", "));
        }
        out.push_str("</td>");
    }
    // Comments.
    out.push_str("<td class='comments column-comments' data-colname=\"Comments\">\t\t<div class=\"post-com-count-wrapper\">\n\t\t");
    let approved = int(&field(post, "comment_count"));
    let read_ok = can_edit || (!password_required && can(ctx, "read_post", &[Value::Int(id)])?);
    if read_ok {
        let plural = |n: i64, one: &str, many: &str| {
            if n == 1 {
                format!("{} {one}", number(n))
            } else {
                format!("{} {many}", number(n))
            }
        };
        let approved_only = plural(approved, "comment", "comments");
        let approved_phrase = plural(approved, "approved comment", "approved comments");
        let pending_phrase = plural(pending, "pending comment", "pending comments");
        if approved == 0 && pending == 0 {
            out.push_str("<span aria-hidden=\"true\">&#8212;</span><span class=\"screen-reader-text\">No comments</span>");
        } else if approved != 0 {
            let phrase = if pending != 0 {
                &approved_phrase
            } else {
                &approved_only
            };
            out.push_str(&format!("<a href=\"{site}/wp-admin/edit-comments.php?p={id}&#038;comment_status=approved\" class=\"post-com-count post-com-count-approved\"><span class=\"comment-count-approved\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text\">{phrase}</span></a>", number(approved)));
        } else {
            let phrase = if pending != 0 {
                "No approved comments"
            } else {
                "No comments"
            };
            out.push_str(&format!("<span class=\"post-com-count post-com-count-no-comments\"><span class=\"comment-count comment-count-no-comments\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text\">{phrase}</span></span>", number(approved)));
        }
        if pending != 0 {
            out.push_str(&format!("<a href=\"{site}/wp-admin/edit-comments.php?p={id}&#038;comment_status=moderated\" class=\"post-com-count post-com-count-pending\"><span class=\"comment-count-pending\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text\">{pending_phrase}</span></a>", number(pending)));
        } else {
            let phrase = if approved != 0 {
                "No pending comments"
            } else {
                "No comments"
            };
            out.push_str(&format!("<span class=\"post-com-count post-com-count-pending post-com-count-no-pending\"><span class=\"comment-count comment-count-no-pending\" aria-hidden=\"true\">{}</span><span class=\"screen-reader-text\">{phrase}</span></span>", number(pending)));
        }
    }
    out.push_str("\t\t</div>\n\t\t</td>");
    // Date.
    let date_text = field(post, "post_date");
    let (t_time, diff_positive) = if date_text == b"0000-00-00 00:00:00" {
        ("Unpublished".to_string(), false)
    } else {
        let date = date_parts(post)?;
        let time = date.format("%-I:%M %P").to_string();
        (format!("{} at {time}", date.format("%Y/%m/%d")), now > date)
    };
    let status_label = match status.as_str() {
        "publish" => "Published".to_string(),
        "future" if diff_positive => {
            "<strong class=\"error-message\">Missed schedule</strong>".into()
        }
        "future" => "Scheduled".into(),
        _ => "Last Modified".into(),
    };
    out.push_str(&format!("<td class='date column-date' data-colname=\"Date\">{status_label}<br />{t_time}</td>\t\t</tr>\n\t\t"));
    Ok(out)
}

/// edit.php between admin-header.php and admin-footer.php.
pub(crate) fn render(ctx: &mut Ctx, admin: &mut Admin, table: &ListTable) -> Result<String> {
    let site = lossy(&option_bytes(ctx, "siteurl")?);
    let caps = type_caps(&table.post_type);
    let (name, singular, new_file) = if table.hierarchical {
        ("Pages", "Page", "post-new.php?post_type=page")
    } else {
        ("Posts", "Post", "post-new.php")
    };
    let mut out =
        format!("<div class=\"wrap\">\n<h1 class=\"wp-heading-inline\">\n{name}</h1>\n\n");
    if can(ctx, caps.create_posts, &[])? {
        out.push_str(&format!(
            " <a href=\"{site}/wp-admin/{new_file}\" class=\"page-title-action\">Add {singular}</a>"
        ));
    }
    out.push_str("\n<hr class=\"wp-header-end\">\n\n\n");
    out.push_str(&views(ctx, admin, table)?);
    out.push_str("\n<form id=\"posts-filter\" method=\"get\">\n\n");
    // search_box(): shown with items or a search.
    if !table.posts.is_empty() {
        out.push_str(&("<p class=\"search-box\">\n\t<label class=\"screen-reader-text\" for=\"post-search-input\">Search {name}:</label>\n\t<input type=\"search\" id=\"post-search-input\" name=\"s\" value=\"\" />\n\t\t<input type=\"submit\" id=\"search-submit\" class=\"button button-compact\" value=\"Search {name}\"  /></p>\n\t\t".replace("{name}", name)));
    }
    out.push_str(&format!("\n<input type=\"hidden\" name=\"post_status\" class=\"post_status_page\" value=\"all\" />\n<input type=\"hidden\" name=\"post_type\" class=\"post_type_page\" value=\"{}\" />\n\n\n\n", table.post_type));
    // prepare_items(): found_posts on the first page.
    let total = table.found_posts;
    out.push_str(&tablenav(ctx, table, "top", total)?);
    let noun = if table.hierarchical { "pages" } else { "posts" };
    out.push_str(&format!("<h2 class='screen-reader-text'>{name} list</h2><table class=\"wp-list-table widefat fixed striped table-view-list {noun}\">\n\t\t{}\t<thead>\n\t<tr>\n\t\t", table_description(table)));
    out.push_str(&column_headers(ctx, table, 1)?);
    out.push_str("\t</tr>\n\t</thead>\n\n\t<tbody id=\"the-list\"\n\t\t\t\t>\n\t\t");
    if table.posts.is_empty() {
        return unsupported("an empty posts list");
    }
    // get_pending_comments_num().
    let ids: Vec<String> = table
        .posts
        .iter()
        .map(|p| wprs_query::wp_query::post_id(p).to_string())
        .collect();
    let p = ctx.table_prefix();
    let pending_rows = ctx
        .query_rows(&format!("SELECT comment_post_ID, COUNT(comment_ID) as num_comments FROM {p}comments WHERE comment_post_ID IN ( '{}' ) AND comment_approved = '0' GROUP BY comment_post_ID", ids.join("','")))
        .map_err(|e| e.to_string())?;
    let local = chrono::DateTime::from_timestamp(ctx.now(), 0).ok_or("timestamp out of range")?;
    let now = wprs_theme::date::site_datetime(ctx, &local.to_rfc3339())
        .map_err(|e| e.to_string())?
        .naive_local();
    for post in table.posts.clone() {
        let id = wprs_query::wp_query::post_id(&post);
        let pending = pending_rows
            .iter()
            .find(|r| int(&field(r, "comment_post_ID")) == id)
            .map_or(0, |r| int(&field(r, "num_comments")));
        out.push_str(&row(ctx, admin, table, &post, pending, now)?);
    }
    out.push_str("\t\t\t</tbody>\n\n\t<tfoot>\n\t<tr>\n\t\t");
    out.push_str(&column_headers(ctx, table, 2)?);
    out.push_str("\t</tr>\n\t</tfoot>\n\n</table>\n\t\t\t");
    out.push_str(&tablenav(ctx, table, "bottom", total)?);
    out.push_str("\n</form>\n\n");
    out.push_str(&inline_edit(ctx, admin, table)?);
    out.push_str("\n<div id=\"ajax-response\"></div>\n<div class=\"clear\"></div>\n</div>\n\n");
    Ok(out)
}

/// wp_dropdown_users() for the inline edit author select: users with
/// edit_posts (capability__in) ordered by display name.
fn authors_dropdown(ctx: &mut Ctx, bulk: bool, cap: &str) -> Result<String> {
    let p = ctx.table_prefix();
    let users = ctx
        .query_rows(&format!(
            "SELECT ID, user_login, display_name FROM {p}users ORDER BY display_name ASC"
        ))
        .map_err(|e| e.to_string())?;
    let mut out = String::from(
        "<label class=\"inline-edit-author\"><span class=\"title\">Author</span><select name='post_author' class='authors'>\n",
    );
    if bulk {
        out.push_str("\t<option value='-1'>&mdash; No Change &mdash;</option>\n");
    }
    for user in users {
        let id = int(&field(&user, "ID"));
        if !wprs_auth::capabilities::user_can(ctx, id, cap.as_bytes(), &[])
            .map_err(|e| e.to_string())?
        {
            continue;
        }
        let name = esc_html(ctx, &field(&user, "display_name"))?;
        let login = esc_html(ctx, &field(&user, "user_login"))?;
        out.push_str(&format!(
            "\t<option value='{id}'>{name} ({login})</option>\n"
        ));
    }
    out.push_str("</select></label>");
    Ok(out)
}

/// wp_dropdown_pages() for the quick and bulk edit parent selects:
/// published pages by menu order and title.
fn parent_dropdown(ctx: &mut Ctx, id: &str, bulk: bool) -> Result<String> {
    require_unhooked(ctx, "quick_edit_dropdown_pages_args")?;
    require_unhooked(ctx, "wp_dropdown_pages")?;
    require_unhooked(ctx, "get_pages")?;
    let p = ctx.table_prefix();
    let pages = ctx
        .query_rows(&format!("SELECT ID, post_title, post_parent FROM {p}posts WHERE (post_type = 'page' AND post_status = 'publish') ORDER BY menu_order,post_title ASC"))
        .map_err(|e| e.to_string())?;
    if pages.iter().any(|p| int(&field(p, "post_parent")) != 0) {
        return unsupported("nested pages in the parent dropdown");
    }
    let mut out = format!("<select name='post_parent' id='{id}'>\n");
    if bulk {
        out.push_str("\t<option value=\"-1\">&mdash; No Change &mdash;</option>\n");
    }
    out.push_str("\t<option value=\"0\">Main Page (no parent)</option>\n");
    for page in &pages {
        let title = field(page, "post_title");
        let title = if title.is_empty() {
            format!("#{} (no title)", int(&field(page, "ID"))).into_bytes()
        } else {
            title
        };
        let title = esc_html(ctx, &title)?;
        out.push_str(&format!(
            "\t<option class=\"level-0\" value=\"{}\">{title}</option>\n",
            int(&field(page, "ID"))
        ));
    }
    out.push_str("</select>\n");
    Ok(out)
}

/// page_template_dropdown(): the active block theme's page custom templates
/// from theme.json, sorted by name.
fn page_templates(ctx: &mut Ctx) -> Result<String> {
    require_unhooked(ctx, "theme_page_templates")?;
    require_unhooked(ctx, "theme_templates")?;
    let p = ctx.table_prefix();
    let stylesheet = lossy(&option_bytes(ctx, "stylesheet")?);
    // get_block_templates() reads stored templates of the active theme only
    // (the wp_theme term); those are not ported here.
    let theme = esc_sql_name(&stylesheet)?;
    let stored = ctx
        .query_column(&format!("SELECT COUNT(*) FROM {p}posts AS p INNER JOIN {p}term_relationships AS tr ON tr.object_id = p.ID INNER JOIN {p}term_taxonomy AS tt ON tt.term_taxonomy_id = tr.term_taxonomy_id INNER JOIN {p}terms AS t ON t.term_id = tt.term_id WHERE p.post_type = 'wp_template' AND tt.taxonomy = 'wp_theme' AND t.name = '{theme}'"))
        .map_err(|e| e.to_string())?;
    if stored.first().is_some_and(|n| n != b"0") {
        return unsupported("stored block templates in the page template dropdown");
    }
    let template = lossy(&option_bytes(ctx, "template")?);
    if stylesheet != template || stylesheet.contains(['/', '.', '\\']) {
        return unsupported("child themes in the page template dropdown");
    }
    let root = crate::login::INSTALL_ROOT.get().ok_or("no install root")?;
    let json = std::fs::read(
        root.join("wp-content/themes")
            .join(&stylesheet)
            .join("theme.json"),
    )
    .map_err(|_| "unreadable theme.json")?;
    let json: serde_json::Value =
        serde_json::from_slice(&json).map_err(|_| "invalid theme.json")?;
    let mut templates: Vec<(String, String)> = Vec::new();
    for item in json["customTemplates"].as_array().into_iter().flatten() {
        let types = item["postTypes"].as_array();
        let for_page = types.is_none_or(|t| t.iter().any(|v| v == "page"));
        if !for_page {
            continue;
        }
        let name = item["name"]
            .as_str()
            .ok_or("custom template without a name")?;
        let title = item["title"].as_str().unwrap_or(name);
        templates.push((title.to_string(), name.to_string()));
    }
    templates.sort();
    let mut out = String::new();
    for (title, name) in templates {
        let name = esc_attr(ctx, name.as_bytes())?;
        let title = esc_html(ctx, title.as_bytes())?;
        out.push_str(&format!("\n\t<option value='{name}' >{title}</option>"));
    }
    Ok(out)
}

/// A theme directory name usable inside a quoted SQL literal.
fn esc_sql_name(name: &str) -> Result<String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return unsupported("theme names outside the safe subset");
    }
    Ok(name.to_string())
}

/// WP_Posts_List_Table::inline_edit() for posts.
fn inline_edit(ctx: &mut Ctx, admin: &mut Admin, table: &ListTable) -> Result<String> {
    let caps = type_caps(&table.post_type);
    let can_publish = can(ctx, caps.publish_posts, &[])?;
    let edit_others = can(ctx, caps.edit_others_posts, &[])?;
    let first = table
        .first_post
        .as_ref()
        .ok_or("inline edit without posts")?;
    let date = date_parts(first)?;
    let month: u32 = date.format("%m").to_string().parse().unwrap_or(1);
    let mut months = String::new();
    for (i, name) in [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .enumerate()
    {
        let n = i + 1;
        let sel = if u32::try_from(n).ok() == Some(month) {
            " selected='selected'"
        } else {
            ""
        };
        months.push_str(&format!(
            "\t\t\t<option value=\"{n:02}\" data-text=\"{name}\" {sel}>{n:02}-{name}</option>\n"
        ));
    }
    let touch = format!(
        "<div class=\"timestamp-wrap\"><label><span class=\"screen-reader-text\">Month</span><select class=\"form-required\" name=\"mm\">\n{months}</select></label> <label><span class=\"screen-reader-text\">Day</span><input type=\"text\" name=\"jj\" value=\"{}\" size=\"2\" maxlength=\"2\" autocomplete=\"off\" class=\"form-required\" inputmode=\"numeric\" /></label>, <label><span class=\"screen-reader-text\">Year</span><input type=\"text\" name=\"aa\" value=\"{}\" size=\"4\" maxlength=\"4\" autocomplete=\"off\" class=\"form-required\" inputmode=\"numeric\" /></label> at <label><span class=\"screen-reader-text\">Hour</span><input type=\"text\" name=\"hh\" value=\"{}\" size=\"2\" maxlength=\"2\" autocomplete=\"off\" class=\"form-required\" inputmode=\"numeric\" /></label>:<label><span class=\"screen-reader-text\">Minute</span><input type=\"text\" name=\"mn\" value=\"{}\" size=\"2\" maxlength=\"2\" autocomplete=\"off\" class=\"form-required\" inputmode=\"numeric\" /></label></div><input type=\"hidden\" id=\"ss\" name=\"ss\" value=\"{}\" />",
        date.format("%d"),
        date.format("%Y"),
        date.format("%H"),
        date.format("%M"),
        date.format("%S")
    );
    // The category checklist with popular categories marked.
    let p = ctx.table_prefix();
    let cats = ctx
        .query_rows(&format!("SELECT t.term_id, t.name, tt.parent, tt.count FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE tt.taxonomy IN ('category') ORDER BY t.name ASC"))
        .map_err(|e| e.to_string())?;
    let mut popular: Vec<(i64, i64)> = cats
        .iter()
        .filter(|c| int(&field(c, "count")) > 0)
        .map(|c| (int(&field(c, "count")), int(&field(c, "term_id"))))
        .collect();
    if popular.len() > 10 {
        return unsupported("more than ten popular categories");
    }
    popular.sort_by_key(|p| std::cmp::Reverse(p.0));
    let mut checklist = String::new();
    for cat in &cats {
        let id = int(&field(cat, "term_id"));
        let class = if popular.iter().any(|(_, p)| *p == id) {
            " class=\"popular-category\""
        } else {
            ""
        };
        let name = esc_html(ctx, &field(cat, "name"))?;
        checklist.push_str(&format!("\n<li id='in-category-{id}-1'{class}><label class=\"selectit\"><input value=\"{id}\" type=\"checkbox\" name=\"post_category[]\" id=\"in-category-{id}-2\" /> {name}</label></li>\n"));
    }
    let can_assign = can(ctx, "assign_categories", &[])?;
    if !can_assign {
        return unsupported("category checklists without assign_categories");
    }
    let quick_author = if edit_others {
        authors_dropdown(ctx, false, caps.edit_posts)?
    } else {
        String::new()
    };
    let bulk_author = if edit_others {
        authors_dropdown(ctx, true, caps.edit_posts)?
    } else {
        String::new()
    };
    if table.hierarchical {
        if !can_publish {
            return unsupported("page quick edit without publish_pages");
        }
        let inline_nonce = nonce(ctx, "inlineeditnonce")?;
        let mut out = include_str!("templates/inline_edit_page.html")
            .replace("{touch_time}", &touch)
            .replace("{quick_author}", &quick_author)
            .replace("{bulk_author}", &bulk_author)
            .replace("{templates}", &page_templates(ctx)?)
            .replace("{nonce}", &inline_nonce);
        for (id, bulk) in [("post_parent", false), ("bulk_edit_post_parent", true)] {
            let dropdown = parent_dropdown(ctx, id, bulk)?;
            out = out.replace(&format!("{{parent:{id}}}"), &dropdown);
        }
        return Ok(out);
    }
    let inline_nonce = nonce(ctx, "inlineeditnonce")?;
    let template = include_str!("templates/inline_edit_post.html");
    let mut out = template
        .replace("{touch_time}", &touch)
        .replace("{quick_author}", &quick_author)
        .replace("{bulk_author}", &bulk_author)
        .replace("{category_checklist}", &checklist)
        .replace("{nonce}", &inline_nonce);
    // Sections that depend on the publish capability.
    for (marker, keep) in [
        ("PUBLISH", can_publish),
        ("STICKY", can_publish && edit_others),
    ] {
        let open = format!("{{if {marker}}}");
        let close = format!("{{/if {marker}}}");
        while let Some(start) = out.find(&open) {
            let end = out[start..]
                .find(&close)
                .ok_or("unterminated template condition")?
                + start;
            if keep {
                out.replace_range(end..end + close.len(), "");
                out.replace_range(start..start + open.len(), "");
            } else {
                out.replace_range(start..end + close.len(), "");
            }
        }
    }
    let _ = admin;
    Ok(out)
}
