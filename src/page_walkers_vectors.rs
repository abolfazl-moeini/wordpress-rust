//! Development-only JSON transport for the Walker, Walker_Page, Walker_PageDropdown, emoji and
//! link-template helpers in `page_walkers.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::page_walkers::{
    BaseWalker, EmojiScriptAction, WalkerPage, WalkerPageDropdown, edit_bookmark_link,
    get_parent_theme_file_path, get_the_comments_navigation, get_the_comments_pagination,
    get_theme_file_path, print_emoji_detection_script, the_comments_navigation,
    the_comments_pagination, wp_enqueue_emoji_styles,
};
use serde_json::Value as Json;
use std::sync::Arc;
use wprs_formatting::time::{SiteZone, mysql2date};
use wprs_hooks::{Callback, HookContext, do_action};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn bytes(v: &Json) -> Vec<u8> {
    bo_in(v).to_string_bytes()
}

fn callback(
    accepted_args: i64,
    f: impl Fn(&[Value]) -> Value + Send + Sync + 'static,
) -> Callback<CommentVecCtx> {
    Callback {
        function: Arc::new(move |_, args| f(args)),
        accepted_args,
    }
}

fn append(array: &mut PhpArray, value: Value) {
    let next = array
        .iter()
        .filter_map(|(k, _)| match k {
            Key::Int(i) => Some(*i + 1),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .max(0);
    array.insert(Key::Int(next), value);
}

fn prop(v: &Value, name: &str) -> Value {
    match v {
        Value::Array(a) => a.get(&key(name)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn pages_by_id(input: &Json) -> Vec<(i64, Value)> {
    input["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .map(|p| {
                    let page = bo_in(p);
                    (prop(&page, "ID").to_int(), page)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn find_page(pages: &[(i64, Value)], id: i64) -> Option<&Value> {
    pages.iter().find(|(i, _)| *i == id).map(|(_, p)| p)
}

/// `get_post_ancestors()` over the seeded pages.
fn ancestors_and_parent(pages: &[(i64, Value)], id: i64) -> Option<(Vec<i64>, i64)> {
    let post = find_page(pages, id)?;
    let parent = prop(post, "post_parent").to_int();
    if parent == 0 || parent == id {
        return Some((Vec::new(), parent));
    }
    let mut ancestors = vec![parent];
    let mut current = parent;
    while let Some(ancestor) = find_page(pages, current) {
        let next = prop(ancestor, "post_parent").to_int();
        if next == 0 || next == id || ancestors.contains(&next) {
            break;
        }
        current = next;
        ancestors.push(current);
    }
    Some((ancestors, parent))
}

fn walker_page(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    for hook in input["hooks"].as_array().cloned().unwrap_or_default() {
        match hook.as_str().unwrap_or_default() {
            "css" => {
                ctx.hooks().add(
                    "page_css_class",
                    "css",
                    10,
                    callback(5, |args| {
                        let Some(Value::Array(mut classes)) = args.first().cloned() else {
                            return Value::Null;
                        };
                        let depth = args.get(2).map_or(0, Value::to_int);
                        append(
                            &mut classes,
                            Value::String(format!("d{depth}").into_bytes()),
                        );
                        let page_id = args.get(1).map_or(0, |p| prop(p, "ID").to_int());
                        let extra: &[u8] = if page_id == 1 { b"" } else { b"x y" };
                        append(&mut classes, Value::String(extra.to_vec()));
                        Value::Array(classes)
                    }),
                );
            }
            "css_strip" => {
                ctx.hooks().add(
                    "page_css_class",
                    "css_strip",
                    10,
                    callback(1, |_| Value::Array(PhpArray::new())),
                );
            }
            "atts" => {
                ctx.hooks().add(
                    "page_menu_link_attributes",
                    "atts",
                    10,
                    callback(2, |args| {
                        let Some(Value::Array(mut atts)) = args.first().cloned() else {
                            return Value::Null;
                        };
                        let id = args.get(1).map_or(0, |p| prop(p, "ID").to_int());
                        atts.insert(
                            key("title"),
                            Value::String(format!("T \"{id}\" & <b>").into_bytes()),
                        );
                        atts.insert(key("rel"), Value::Int(0));
                        atts.insert(key("data-n"), Value::Null);
                        atts.insert(key("data-f"), Value::Bool(false));
                        atts.insert(key("data-t"), Value::Bool(true));
                        let mut nested = PhpArray::new();
                        nested.insert(Key::Int(0), Value::String(b"x".to_vec()));
                        atts.insert(key("data-arr"), Value::Array(nested));
                        atts.remove(&key("aria-current"));
                        Value::Array(atts)
                    }),
                );
            }
            "title" => {
                ctx.hooks().add(
                    "the_title",
                    "title",
                    10,
                    callback(2, |args| {
                        let mut out = b"[".to_vec();
                        out.extend(args.first().map_or_else(Vec::new, Value::to_string_bytes));
                        out.push(b'#');
                        out.extend(args.get(1).map_or_else(Vec::new, Value::to_string_bytes));
                        out.push(b']');
                        Value::String(out)
                    }),
                );
            }
            _ => {}
        }
    }
    let pages = pages_by_id(input);
    let args = bo_in(&input["args"]);
    let depth = input["depth"].as_i64().unwrap_or(0);
    let walker = WalkerPage::new(input["page_for_posts"].as_i64().unwrap_or(0));
    let mut out = Vec::new();
    if input["mode"].as_str() == Some("lvl") {
        walker.start_lvl(&mut out, depth, &args);
        walker.end_lvl(&mut out, depth, &args);
    } else {
        let page = find_page(&pages, input["page"].as_i64().unwrap_or(0))
            .cloned()
            .unwrap_or(Value::Null);
        let zone = SiteZone::from_wp_options("UTC", 0.0).expect("UTC zone");
        let permalinks: Vec<(i64, Vec<u8>)> = pages
            .iter()
            .map(|(id, p)| {
                let link = match prop(p, "permalink") {
                    Value::Null => format!("https://example.test/?page_id={id}").into_bytes(),
                    other => other.to_string_bytes(),
                };
                (*id, link)
            })
            .collect();
        let mut date_ctx = CommentVecCtx::default();
        walker.start_el(
            &mut ctx,
            &mut out,
            &page,
            depth,
            &args,
            input["current"].as_i64().unwrap_or(0),
            |id| ancestors_and_parent(&pages, id),
            |id| {
                permalinks
                    .iter()
                    .find(|(i, _)| *i == id)
                    .map(|(_, l)| l.clone())
                    .unwrap_or_default()
            },
            |format, time| mysql2date(&mut date_ctx, format, time, true, zone).to_string_bytes(),
        );
        walker.end_el(&mut out, &args);
    }
    bo_out(&Value::String(out))
}

fn dropdown(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "list_pages",
            "list_pages",
            10,
            callback(2, |args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.push(b'<');
                out.extend(
                    args.get(1)
                        .map_or_else(Vec::new, |p| prop(p, "ID").to_string_bytes()),
                );
                out.extend_from_slice(b">&");
                Value::String(out)
            }),
        );
    }
    let pages = pages_by_id(input);
    let page = find_page(&pages, input["page"].as_i64().unwrap_or(0))
        .cloned()
        .unwrap_or(Value::Null);
    let mut out = Vec::new();
    WalkerPageDropdown::start_el(
        &mut ctx,
        &mut out,
        &page,
        input["depth"].as_i64().unwrap_or(0),
        &bo_in(&input["args"]),
    );
    bo_out(&Value::String(out))
}

fn walker_base(input: &Json) -> Json {
    let mut out = bytes(&input["out"]);
    let depth = input["depth"].as_i64().unwrap_or(0);
    let args = bo_in(&input["args"]);
    let mut obj = PhpArray::new();
    obj.insert(key("ID"), Value::Int(5));
    let obj = Value::Array(obj);
    BaseWalker::start_lvl(&mut out, depth, &args);
    BaseWalker::end_lvl(&mut out, depth, &args);
    BaseWalker::start_el(&mut out, &obj, depth, &args, 3);
    BaseWalker::end_el(&mut out, &obj, depth, &args);
    bo_out(&Value::String(out))
}

fn emoji_styles(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    for hooked in input["hooked"].as_array().cloned().unwrap_or_default() {
        let action = hooked[0].as_str().unwrap_or_default().to_string();
        let priority = hooked[1].as_i64().unwrap_or(10);
        ctx.hooks().add_action(
            &action,
            "print_emoji_styles",
            priority,
            callback(0, |_| Value::Null),
        );
    }
    let css = wp_enqueue_emoji_styles(&mut ctx, input["admin"].as_bool().unwrap_or(false));
    let mut still = |action: &str| {
        ctx.hooks()
            .has_action(action, Some("print_emoji_styles"), None)
            != Value::Bool(false)
    };
    let wp = still("wp_print_styles");
    let admin = still("admin_print_styles");
    let mut result = PhpArray::new();
    result.insert(
        key("css"),
        css.as_ref()
            .map_or(Value::Null, |c| Value::String(c.clone())),
    );
    result.insert(key("queued"), Value::Bool(css.is_some()));
    result.insert(key("wp"), Value::Bool(wp));
    result.insert(key("admin"), Value::Bool(admin));
    bo_out(&Value::Array(result))
}

fn emoji_script(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let admin = input["admin"].as_bool().unwrap_or(false);
    let footer = if admin {
        "admin_print_footer_scripts"
    } else {
        "wp_print_footer_scripts"
    };
    for _ in 0..input["did_footer"].as_i64().unwrap_or(0) {
        do_action(&mut ctx, footer, &[]);
    }
    let mut printed = false;
    let action = print_emoji_detection_script(&mut ctx, &mut printed, admin);
    let mut result = PhpArray::new();
    result.insert(
        key("printed"),
        Value::Bool(action == EmojiScriptAction::PrintedNow),
    );
    result.insert(
        key("hooked_wp"),
        Value::Bool(action == EmojiScriptAction::Hooked("wp_print_footer_scripts")),
    );
    result.insert(
        key("hooked_admin"),
        Value::Bool(action == EmojiScriptAction::Hooked("admin_print_footer_scripts")),
    );
    bo_out(&Value::Array(result))
}

fn theme_path(input: &Json, parent: bool) -> Json {
    let tmp = std::env::temp_dir().join(format!("wprs-page-walkers-rust-{}", std::process::id()));
    let tmp_str = tmp.to_string_lossy().into_owned();
    let existing: Vec<String> = input["existing"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    for rel in &existing {
        let abs = tmp.join(rel);
        if let Some(dir) = abs.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&abs, b"x");
    }
    let expand = |v: &Json| {
        String::from_utf8_lossy(&bytes(v))
            .replace("__TMP__", &tmp_str)
            .into_bytes()
    };
    let sheet = expand(&input["stylesheet_dir"]);
    let template = expand(&input["template_dir"]);
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        let tag = if parent {
            "parent_theme_file_path"
        } else {
            "theme_file_path"
        };
        ctx.hooks().add(
            tag,
            "hook",
            10,
            callback(2, |args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.push(b'|');
                out.extend(args.get(1).map_or_else(Vec::new, Value::to_string_bytes));
                Value::String(out)
            }),
        );
    }
    let file = bytes(&input["file"]);
    let path = if parent {
        get_parent_theme_file_path(&mut ctx, &file, &template)
    } else {
        get_theme_file_path(&mut ctx, &file, &sheet, &template)
    };
    let _ = std::fs::remove_dir_all(&tmp);
    let scrubbed = String::from_utf8_lossy(&path).replace(&tmp_str, "__TMP__");
    bo_out(&Value::String(scrubbed.into_bytes()))
}

fn bookmark(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    if input["hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "edit_bookmark_link",
            "hook",
            10,
            callback(2, |args| {
                let mut out = args.first().map_or_else(Vec::new, Value::to_string_bytes);
                out.extend_from_slice(b"<!--");
                out.extend(args.get(1).map_or_else(Vec::new, Value::to_string_bytes));
                out.extend_from_slice(b"-->");
                Value::String(out)
            }),
        );
    }
    let id = input["id"].as_i64().unwrap_or(0);
    let url = format!("https://example.test/wp-admin/link.php?action=edit&amp;link_id={id}");
    let out = edit_bookmark_link(
        &mut ctx,
        &bytes(&input["link"]),
        &bytes(&input["before"]),
        &bytes(&input["after"]),
        input["can"].as_bool().unwrap_or(false),
        id,
        url.as_bytes(),
    );
    bo_out(&Value::String(out))
}

fn install_template_hook(ctx: &mut CommentVecCtx, input: &Json) {
    if input["template_hook"].as_bool().unwrap_or(false) {
        ctx.hooks().add(
            "navigation_markup_template",
            "template",
            10,
            callback(2, |_| {
                Value::String(b"<nav data-c=\"%1$s\" aria=\"%4$s\"><i>%2$s</i>%3$s</nav>".to_vec())
            }),
        );
    }
}

fn comments_navigation(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    install_template_hook(&mut ctx, input);
    let singular = input["singular"].as_bool().unwrap_or(false);
    let cpage = input["cpage"].as_i64().unwrap_or(0);
    let max_page = input["pages"].as_i64().unwrap_or(0);
    let with_attr = input["prev_attr"].as_bool().unwrap_or(false);
    let label_or = |label: &[u8], default: &str| {
        if label.is_empty() || label == b"0" {
            default.as_bytes().to_vec()
        } else {
            label.to_vec()
        }
    };
    let anchor = |url: String, attr: &str, label: Vec<u8>| {
        let mut out = format!("<a href=\"{url}\" {attr}>").into_bytes();
        out.extend(label);
        out.extend_from_slice(b"</a>");
        out
    };
    let prev_link = |label: &[u8]| {
        if !singular || cpage <= 1 {
            return Vec::new();
        }
        let previous = cpage - 1;
        anchor(
            format!("https://example.test/p/?cpage={previous}#comments"),
            if with_attr { "class=\"p\"" } else { "" },
            label_or(label, "&laquo; Older Comments"),
        )
    };
    let next_link = |label: &[u8]| {
        if !singular {
            return Vec::new();
        }
        let next = if cpage == 0 { 1 } else { cpage } + 1;
        if max_page == 0 || next > max_page {
            return Vec::new();
        }
        let url = if next == max_page {
            "https://example.test/p/#comments".to_string()
        } else {
            format!("https://example.test/p/?cpage={next}#comments")
        };
        anchor(
            url,
            if with_attr { "class=\"n\"" } else { "" },
            label_or(label, "Newer Comments &raquo;"),
        )
    };
    let args = bo_in(&input["args"]);
    let out = if input["echo"].as_bool().unwrap_or(false) {
        the_comments_navigation(&mut ctx, &args, max_page, prev_link, next_link)
    } else {
        get_the_comments_navigation(&mut ctx, &args, max_page, prev_link, next_link)
    };
    bo_out(&Value::String(out))
}

fn comments_pagination(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    install_template_hook(&mut ctx, input);
    let mode = input["empty_links"].as_str().map(str::to_string);
    let paginate = |merged: &PhpArray| {
        match mode.as_deref() {
            Some("zero") => return b"0".to_vec(),
            Some(_) => return Vec::new(),
            None => {}
        }
        let field = |name: &str, default: &[u8]| {
            merged
                .get(&key(name))
                .map_or_else(|| default.to_vec(), Value::to_string_bytes)
        };
        let mut out = b"<links type=".to_vec();
        out.extend(field("type", b"plain"));
        out.extend_from_slice(b" class=");
        out.extend(field("class", b"?"));
        out.extend_from_slice(b" srt=");
        out.extend(field("screen_reader_text", b"?"));
        out.extend_from_slice(b" echo=false>");
        out
    };
    let args = bo_in(&input["args"]);
    let out = if input["echo"].as_bool().unwrap_or(false) {
        the_comments_pagination(&mut ctx, &args, paginate)
    } else {
        get_the_comments_pagination(&mut ctx, &args, paginate)
    };
    bo_out(&Value::String(out))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    Ok(match function {
        "Walker::start_el" => walker_base(input),
        "Walker_Page::start_el" => walker_page(input),
        "Walker_PageDropdown::start_el" => dropdown(input),
        "wp_enqueue_emoji_styles" => emoji_styles(input),
        "print_emoji_detection_script" => emoji_script(input),
        "get_theme_file_path" => theme_path(input, false),
        "get_parent_theme_file_path" => theme_path(input, true),
        "edit_bookmark_link" => bookmark(input),
        "get_the_comments_navigation" => comments_navigation(input),
        "get_the_comments_pagination" => comments_pagination(input),
        other => return Err(format!("unknown page walkers vector {other}").into()),
    })
}
