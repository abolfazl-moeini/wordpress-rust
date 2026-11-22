//! WP_Widget::form() of the core widget classes whose forms are plain
//! fields: search, meta, calendar, archives, categories, recent-posts,
//! recent-comments, pages and custom_html. Other classes refuse.
use crate::{ThemeContext, ThemeError};
use wprs_php::{Key, PhpArray, Value};

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// `(string) $value` for the scalar values a widget instance holds.
fn string_of(value: Option<&Value>) -> Result<Vec<u8>, ThemeError> {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => Ok(Vec::new()),
        Some(Value::Bool(true)) => Ok(b"1".to_vec()),
        Some(Value::Int(n)) => Ok(n.to_string().into_bytes()),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => unsupported("a non-scalar widget instance value in a widget form"),
    }
}

/// The ids and names `WP_Widget::get_field_id()` and `get_field_name()` give.
struct Fields<'a> {
    base: &'a str,
    number: i64,
}

impl Fields<'_> {
    fn id(&self, field: &str) -> String {
        format!("widget-{}-{}-{field}", self.base, self.number)
    }

    fn name(&self, field: &str) -> String {
        format!("widget-{}[{}][{field}]", self.base, self.number)
    }
}

/// `checked( $value )`: the string comparison with `true`.
fn checked(value: &[u8]) -> &'static str {
    if value == b"1" {
        " checked='checked'"
    } else {
        ""
    }
}

/// `selected( $value, $option )`.
fn selected(value: &[u8], option: &str) -> &'static str {
    if value == option.as_bytes() {
        " selected='selected'"
    } else {
        ""
    }
}

fn attr<C: ThemeContext>(ctx: &mut C, value: &[u8]) -> Result<String, ThemeError> {
    Ok(String::from_utf8_lossy(&super::general::esc_attr(ctx, value)?).into_owned())
}

/// `esc_textarea()`: `htmlspecialchars( ENT_QUOTES )`.
fn esc_textarea(value: &[u8]) -> String {
    let mut out = String::new();
    for c in String::from_utf8_lossy(value).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// The `Title:` paragraph every plain form starts with.
fn title_field<C: ThemeContext>(
    ctx: &mut C,
    fields: &Fields,
    title: &[u8],
) -> Result<String, ThemeError> {
    let id = fields.id("title");
    let name = fields.name("title");
    let value = attr(ctx, title)?;
    Ok(format!(
        "\t\t<p>\n\t\t\t<label for=\"{id}\">Title:</label>\n\t\t\t<input class=\"widefat\" id=\"{id}\" name=\"{name}\" type=\"text\" value=\"{value}\" />\n\t\t</p>\n"
    ))
}

/// `isset( $instance[ $name ] ) ? (bool) $instance[ $name ] : false`.
fn flag(instance: &PhpArray, name: &str) -> &'static [u8] {
    match instance.get(&key(name)) {
        Some(value) if value.to_bool() => b"1",
        _ => b"",
    }
}

/// `isset( $instance['number'] ) ? absint( $instance['number'] ) : 5`.
fn number_of(instance: &PhpArray) -> Result<String, ThemeError> {
    match instance.get(&key("number")) {
        None | Some(Value::Null) => Ok("5".into()),
        Some(value @ (Value::Int(_) | Value::String(_) | Value::Bool(_))) => {
            match wprs_php::functions::absint(value) {
                Value::Int(n) => Ok(n.to_string()),
                _ => unsupported("an out of range widget number"),
            }
        }
        Some(_) => unsupported("a non-scalar widget number"),
    }
}

/// The form of a ported core widget instance for `widget-<id_base>-<number>`.
pub(crate) fn form<C: ThemeContext>(
    ctx: &mut C,
    id_base: &str,
    number: i64,
    instance: &PhpArray,
) -> Result<Vec<u8>, ThemeError> {
    let fields = Fields {
        base: id_base,
        number,
    };
    let title = string_of(instance.get(&key("title")))?;
    let mut out = String::new();
    match id_base {
        "search" | "meta" | "calendar" => out.push_str(&title_field(ctx, &fields, &title)?),
        "archives" => {
            out.push_str(&title_field(ctx, &fields, &title)?);
            let dropdown = string_of(instance.get(&key("dropdown")))?;
            let count = string_of(instance.get(&key("count")))?;
            let (id_dd, name_dd) = (fields.id("dropdown"), fields.name("dropdown"));
            let (id_c, name_c) = (fields.id("count"), fields.name("count"));
            let (check_dd, check_c) = (checked(&dropdown), checked(&count));
            out.push_str(&format!(
                "\t\t<p>\n\t\t\t<input class=\"checkbox\" type=\"checkbox\"{check_dd} id=\"{id_dd}\" name=\"{name_dd}\" />\n\t\t\t<label for=\"{id_dd}\">Display as dropdown</label>\n\t\t\t<br />\n\t\t\t<input class=\"checkbox\" type=\"checkbox\"{check_c} id=\"{id_c}\" name=\"{name_c}\" />\n\t\t\t<label for=\"{id_c}\">Show post counts</label>\n\t\t</p>\n"
            ));
        }
        "categories" => {
            out.push_str(&title_field(ctx, &fields, &title)?);
            out.push('\n');
            let mut boxes = Vec::new();
            for (field, label) in [
                ("dropdown", "Display as dropdown"),
                ("count", "Show post counts"),
                ("hierarchical", "Show hierarchy"),
            ] {
                let id = fields.id(field);
                let name = fields.name(field);
                let check = checked(flag(instance, field));
                boxes.push(format!(
                    "\t\t\t<input type=\"checkbox\" class=\"checkbox\" id=\"{id}\" name=\"{name}\"{check} />\n\t\t\t<label for=\"{id}\">{label}</label>\n"
                ));
            }
            out.push_str(&format!(
                "\t\t<p>\n{}\t\t</p>\n",
                boxes.join("\t\t\t<br />\n\n")
            ));
        }
        "recent-posts" | "recent-comments" => {
            out.push_str(&title_field(ctx, &fields, &title)?);
            out.push('\n');
            let id = fields.id("number");
            let name = fields.name("number");
            let number = number_of(instance)?;
            let label = if id_base == "recent-posts" {
                "Number of posts to show:"
            } else {
                "Number of comments to show:"
            };
            out.push_str(&format!(
                "\t\t<p>\n\t\t\t<label for=\"{id}\">{label}</label>\n\t\t\t<input class=\"tiny-text\" id=\"{id}\" name=\"{name}\" type=\"number\" step=\"1\" min=\"1\" value=\"{number}\" size=\"3\" />\n\t\t</p>\n"
            ));
            if id_base == "recent-posts" {
                out.push('\n');
                let id = fields.id("show_date");
                let name = fields.name("show_date");
                let check = checked(flag(instance, "show_date"));
                out.push_str(&format!(
                    "\t\t<p>\n\t\t\t<input class=\"checkbox\" type=\"checkbox\"{check} id=\"{id}\" name=\"{name}\" />\n\t\t\t<label for=\"{id}\">Display post date?</label>\n\t\t</p>\n"
                ));
            }
        }
        "pages" => {
            // wp_parse_args( $instance, array( 'sortby' => 'post_title', ... ) ).
            let sortby = match instance.get(&key("sortby")) {
                None => b"post_title".to_vec(),
                value => string_of(value)?,
            };
            let exclude = attr(ctx, &string_of(instance.get(&key("exclude")))?)?;
            let title_id = fields.id("title");
            let title_name = fields.name("title");
            let title_value = attr(ctx, &title)?;
            let (sort_id, sort_name) = (fields.id("sortby"), fields.name("sortby"));
            let (ex_id, ex_name) = (fields.id("exclude"), fields.name("exclude"));
            let (s_title, s_order, s_id) = (
                selected(&sortby, "post_title"),
                selected(&sortby, "menu_order"),
                selected(&sortby, "ID"),
            );
            out.push_str(&format!(
                "\t\t<p>\n\t\t\t<label for=\"{title_id}\">Title:</label>\n\t\t\t<input class=\"widefat\" id=\"{title_id}\" name=\"{title_name}\" type=\"text\" value=\"{title_value}\" />\n\t\t</p>\n\n\t\t<p>\n\t\t\t<label for=\"{sort_id}\">Sort by:</label>\n\t\t\t<select name=\"{sort_name}\" id=\"{sort_id}\" class=\"widefat\">\n\t\t\t\t<option value=\"post_title\"{s_title}>Page title</option>\n\t\t\t\t<option value=\"menu_order\"{s_order}>Page order</option>\n\t\t\t\t<option value=\"ID\"{s_id}>Page ID</option>\n\t\t\t</select>\n\t\t</p>\n\n\t\t<p>\n\t\t\t<label for=\"{ex_id}\">Exclude:</label>\n\t\t\t<input type=\"text\" value=\"{exclude}\" name=\"{ex_name}\" id=\"{ex_id}\" class=\"widefat\" />\n\t\t\t<br />\n\t\t\t<small>Page IDs, separated by commas.</small>\n\t\t</p>\n"
            ));
        }
        "custom_html" => {
            // wp_parse_args( (array) $instance, $this->default_instance ).
            let content = string_of(instance.get(&key("content")))?;
            let (id_t, name_t) = (fields.id("title"), fields.name("title"));
            let (id_c, name_c) = (fields.id("content"), fields.name("content"));
            let title = attr(ctx, &title)?;
            let content = esc_textarea(&content);
            out.push_str(&format!(
                "\t\t<input id=\"{id_t}\" name=\"{name_t}\" class=\"title sync-input\" type=\"hidden\" value=\"{title}\" />\n\t\t<textarea id=\"{id_c}\" name=\"{name_c}\" class=\"content sync-input\" hidden>{content}</textarea>\n\t\t"
            ));
        }
        "tag_cloud" => {
            let title_id = fields.id("title");
            let title_name = fields.name("title");
            let title_value = attr(ctx, &title)?;
            let count = flag(instance, "count");
            // get_taxonomies( show_tagcloud ): the core taxonomies whose
            // show_ui is true (category, post_tag, link_category), then
            // _get_current_taxonomy().
            let current = match instance.get(&key("taxonomy")) {
                Some(Value::String(t))
                    if !t.is_empty() && wprs_model::registry::taxonomy(t).is_some() =>
                {
                    t.clone()
                }
                Some(Value::String(_)) | None | Some(Value::Null) => b"post_tag".to_vec(),
                Some(_) => return unsupported("a non-string tag cloud taxonomy"),
            };
            let tax_id = fields.id("taxonomy");
            let tax_name = fields.name("taxonomy");
            let mut options = String::new();
            for (taxonomy, label) in [
                ("category", "Categories"),
                ("post_tag", "Tags"),
                ("link_category", "Link Categories"),
            ] {
                let sel = selected(&current, taxonomy);
                options.push_str(&format!(
                    "\t\t\t\t\t\t<option value=\"{taxonomy}\" {sel}>\n\t\t\t\t\t\t\t{label}\t\t\t\t\t\t</option>\n\t\t\t\t\t"
                ));
            }
            let count_id = fields.id("count");
            let count_name = fields.name("count");
            let check = checked(count);
            out.push_str(&format!(
                "\t\t<p>\n\t\t\t<label for=\"{title_id}\">Title:</label>\n\t\t\t<input type=\"text\" class=\"widefat\" id=\"{title_id}\" name=\"{title_name}\" value=\"{title_value}\" />\n\t\t</p>\n\t\t\t\t\t\t<p>\n\t\t\t\t\t<label for=\"{tax_id}\">Taxonomy:</label>\n\t\t\t\t\t<select class=\"widefat\" id=\"{tax_id}\" name=\"{tax_name}\">\n\t\t\t\t\t{options}\t\t\t\t\t</select>\n\t\t\t\t</p>\n\t\t\t\t\t\t\t<p>\n\t\t\t\t<input type=\"checkbox\" class=\"checkbox\" id=\"{count_id}\" name=\"{count_name}\" {check} />\n\t\t\t\t<label for=\"{count_id}\">Show tag counts</label>\n\t\t\t</p>\n\t\t\t"
            ));
        }
        "nav_menu" => {
            let menus = super::nav_menu::wp_get_nav_menus(ctx)?;
            let hidden = " style=\"display:none\" ";
            let (empty_style, not_empty_style) = if menus.is_empty() {
                (hidden, "")
            } else {
                ("", hidden)
            };
            let nav_menu = string_of(instance.get(&key("nav_menu")))?;
            let url = super::post::admin_url(ctx, "nav-menus.php")?;
            let url = attr(ctx, &url)?;
            let title_id = fields.id("title");
            let title_name = fields.name("title");
            let title_value = attr(ctx, &title)?;
            let menu_id = fields.id("nav_menu");
            let menu_name = fields.name("nav_menu");
            let mut options = String::new();
            for (term_id, name) in &menus {
                let name =
                    String::from_utf8_lossy(&crate::comments::esc_html(ctx, name)?).into_owned();
                let sel = selected(&nav_menu, &term_id.to_string());
                options.push_str(&format!(
                    "\t\t\t\t\t\t<option value=\"{term_id}\" {sel}>\n\t\t\t\t\t\t\t{name}\t\t\t\t\t\t</option>\n\t\t\t\t\t"
                ));
            }
            out.push_str(&format!(
                "\t\t<p class=\"nav-menu-widget-no-menus-message\" {not_empty_style}>\n\t\t\tNo menus have been created yet. <a href=\"{url}\">Create some</a>.\t\t</p>\n\t\t<div class=\"nav-menu-widget-form-controls\" {empty_style}>\n\t\t\t<p>\n\t\t\t\t<label for=\"{title_id}\">Title:</label>\n\t\t\t\t<input type=\"text\" class=\"widefat\" id=\"{title_id}\" name=\"{title_name}\" value=\"{title_value}\" />\n\t\t\t</p>\n\t\t\t<p>\n\t\t\t\t<label for=\"{menu_id}\">Select Menu:</label>\n\t\t\t\t<select id=\"{menu_id}\" name=\"{menu_name}\">\n\t\t\t\t\t<option value=\"0\">&mdash; Select &mdash;</option>\n\t\t\t\t\t{options}\t\t\t\t</select>\n\t\t\t</p>\n\t\t\t\t\t</div>\n\t\t"
            ));
        }
        _ => return unsupported(format!("the {id_base} widget form")),
    }
    Ok(out.into_bytes())
}
