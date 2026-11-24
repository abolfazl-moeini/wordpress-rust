//! comment-template.php for classic templates: comments_template(),
//! have_comments(), get_comments_number(), wp_list_comments() with
//! Walker_Comment's html5 markup, and comment_form( $args ).
use super::{echo, take_hook_error};
use crate::comments::{self as c, Thread};
use crate::{ThemeContext, ThemeError};
use wprs_feeds::content;
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// `$wp_query->comments` as comments_template() set it.
#[derive(Default)]
pub struct CommentsState {
    pub(crate) threads: Option<Vec<Thread>>,
    pub(crate) max_pages: i64,
}

impl std::fmt::Debug for CommentsState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommentsState")
            .field("loaded", &self.threads.is_some())
            .field("max_pages", &self.max_pages)
            .finish()
    }
}

fn count(threads: &[Thread]) -> usize {
    threads.iter().map(|t| 1 + count(&t.children)).sum()
}

/// comments_template( '/comments.php' ): queries the post's comments and
/// includes the theme's comments.php.
pub fn comments_template<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(());
    };
    if !(main.flags.is_single || main.flags.is_page) {
        return Ok(());
    }
    c::require_unhooked(
        ctx,
        &[
            "comments_template_top_level_query_args",
            "comments_template_query_args",
            "comments_array",
            "comments_template",
        ],
    )?;
    let vars = c::build_query_vars(ctx, Some(&post))?;
    let threads = c::query_comments(ctx, &vars)?;
    let max_pages = if vars.number != 0 {
        c::max_num_pages(ctx, &vars)?
    } else {
        0
    };
    // set_query_var( 'cpage', ... ) when the request has no comment page and
    // the comments span several pages.
    let cpage = main
        .vars
        .get(&Key::from_bytes(b"cpage".to_vec()))
        .cloned()
        .unwrap_or(Value::String(Vec::new()));
    if cpage == Value::String(Vec::new()) && max_pages > 1 {
        // set_query_var( 'cpage', ... ); get_comment_pages_count() returns
        // max_num_comment_pages for the loaded comments.
        let newest = c::option(ctx, "default_comments_page")? == Value::String(b"newest".to_vec());
        let page = if newest { max_pages } else { 1 };
        if let Some(main) = ctx.theme_state().main.as_mut() {
            main.vars
                .insert(Key::from_bytes(b"cpage".to_vec()), Value::Int(page));
        }
    }
    ctx.theme_state().classic.comments = CommentsState {
        threads: Some(threads),
        max_pages,
    };
    let Some(active) = super::active(ctx)? else {
        return unsupported("comments_template() without a classic theme");
    };
    // The stylesheet's comments.php, then the template's.
    let name = b"comments.php".to_vec();
    let mut located = None;
    for theme in [active.stylesheet, active.template] {
        let candidate = super::Located::Theme {
            theme: theme.stylesheet(),
            name: name.clone(),
        };
        let path = candidate.path(ctx);
        if super::resolve_path(ctx, active, &path)?.is_some() {
            located = Some(candidate);
            break;
        }
    }
    let Some(located) = located else {
        return unsupported("theme-compat/comments.php");
    };
    super::include(ctx, active, &located, false, &PhpArray::new())
}

/// have_comments().
pub fn have_comments<C: ThemeContext>(ctx: &mut C) -> bool {
    ctx.theme_state()
        .classic
        .comments
        .threads
        .as_ref()
        .is_some_and(|t| !t.is_empty())
}

/// get_comments_number() for the global post, as PHP returns it (a numeric
/// string unless a filter changed its type).
pub fn get_comments_number<C: ThemeContext>(ctx: &mut C) -> Result<Value, ThemeError> {
    let post = ctx.feed_state().post.clone();
    let number = c::get_comments_number(ctx, post.as_ref())?;
    take_hook_error(ctx)?;
    Ok(number)
}

/// comments_open() for the global post.
pub fn comments_open<C: ThemeContext>(ctx: &mut C) -> Result<bool, ThemeError> {
    super::conditional::comments_open(ctx)
}

/// get_comment_author_link( $comment ).
pub(crate) fn comment_author_link<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
) -> Result<Vec<u8>, ThemeError> {
    let url = c::comment_author_url(ctx, comment)?;
    let author = c::comment_author(ctx, comment)?;
    let link = if url.is_empty() || url == b"0" || url == b"http://" {
        author.clone()
    } else {
        c::require_unhooked(ctx, &["comment_author_link_rel", "wp_internal_hosts"])?;
        let home = content::home_url(ctx, b"")?;
        let host = |u: &[u8]| -> Vec<u8> {
            let rest = u
                .strip_prefix(b"https://")
                .or_else(|| u.strip_prefix(b"http://"))
                .unwrap_or(u);
            rest.iter()
                .take_while(|b| !matches!(b, b'/' | b'?' | b'#' | b':'))
                .map(u8::to_ascii_lowercase)
                .collect()
        };
        let internal = host(&url) == host(&home);
        let rel: &[u8] = if internal {
            b"ugc"
        } else {
            b"ugc external nofollow"
        };
        [
            b"<a href=\"".as_slice(),
            &url,
            b"\" class=\"url\" rel=\"",
            rel,
            b"\">",
            &author,
            b"</a>",
        ]
        .concat()
    };
    let id = c::field(comment, "comment_ID");
    c::filter_string(
        ctx,
        "get_comment_author_link",
        &link,
        &[c::text(&author), c::text(&id)],
    )
}

/// get_comment_time( $format ) for a comment (local time).
fn comment_time<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    format: &str,
) -> Result<Vec<u8>, ThemeError> {
    let pattern = if format.is_empty() {
        match wprs_options::get(ctx, "time_format", None)? {
            Value::String(s) => String::from_utf8_lossy(&s).into_owned(),
            _ => return unsupported("non-string time_format"),
        }
    } else {
        format.to_owned()
    };
    let date = crate::date::post_datetime(ctx, &c::field(comment, "comment_date"))?;
    let formatted = crate::date::format(ctx, &date, &pattern)?;
    let filtered = c::filter(
        ctx,
        "get_comment_time",
        Value::String(formatted.into_bytes()),
        &[
            c::text(format.as_bytes()),
            Value::Bool(false),
            Value::Bool(true),
            c::comment_value(comment),
        ],
    )?;
    c::string(filtered, "get_comment_time")
}

struct ListArgs {
    avatar_size: i64,
    short_ping: bool,
    max_depth: i64,
}

/// Walker_Comment::html5_comment().
fn html5_comment<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    depth: i64,
    has_children: bool,
    args: &ListArgs,
) -> Result<(), ThemeError> {
    let commenter = c::current_commenter(ctx)?;
    let show_pending_links = !commenter.author.is_empty() && commenter.author != b"0";
    let moderation_note: &[u8] = if commenter.email.is_empty() || commenter.email == b"0" {
        b"Your comment is awaiting moderation. This is a preview; your comment will be visible after it has been approved."
    } else {
        b"Your comment is awaiting moderation."
    };
    let id = c::field(comment, "comment_ID");
    let classes = c::comment_classes(
        ctx,
        comment,
        if has_children {
            Some(b"parent".as_slice())
        } else {
            None
        },
    )?;
    echo(
        ctx,
        [
            b"\t\t<li id=\"comment-".as_slice(),
            &id,
            b"\" class=\"",
            &classes.join(&b' '),
            b"\">\n\t\t\t<article id=\"div-comment-",
            &id,
            b"\" class=\"comment-body\">\n\t\t\t\t<footer class=\"comment-meta\">\n\t\t\t\t\t<div class=\"comment-author vcard\">\n\t\t\t\t\t\t",
        ]
        .concat(),
    );
    if args.avatar_size != 0 {
        let avatar = c::get_avatar(ctx, comment, args.avatar_size, b"", b"")?;
        echo(ctx, avatar);
    }
    let pending = c::field(comment, "comment_approved") == b"0";
    let author = if pending && !show_pending_links {
        c::comment_author(ctx, comment)?
    } else {
        comment_author_link(ctx, comment)?
    };
    echo(
        ctx,
        [
            b"\t\t\t\t\t\t<b class=\"fn\">".as_slice(),
            &author,
            b"</b> <span class=\"says\">says:</span>\t\t\t\t\t</div><!-- .comment-author -->\n\n\t\t\t\t\t<div class=\"comment-metadata\">\n\t\t\t\t\t\t",
        ]
        .concat(),
    );
    let link = c::comment_link(ctx, comment)?;
    let link = content::esc_url(ctx, &link)?;
    let datetime = comment_time(ctx, comment, "c")?;
    let date = c::comment_date(ctx, "", comment)?;
    let time = comment_time(ctx, comment, "")?;
    echo(
        ctx,
        [
            b"<a href=\"".as_slice(),
            &link,
            b"\"><time datetime=\"",
            &datetime,
            b"\">",
            &date,
            b" at ",
            &time,
            b"</time></a>",
        ]
        .concat(),
    );
    edit_comment_link(
        ctx,
        comment,
        b"Edit",
        b" <span class=\"edit-link\">",
        b"</span>",
    )?;
    echo(
        ctx,
        "\t\t\t\t\t</div><!-- .comment-metadata -->\n\n\t\t\t\t\t",
    );
    if pending {
        echo(
            ctx,
            [
                b"<em class=\"comment-awaiting-moderation\">".as_slice(),
                moderation_note,
                b"</em>\n\t\t\t\t\t",
            ]
            .concat(),
        );
    }
    echo(
        ctx,
        "</footer><!-- .comment-meta -->\n\n\t\t\t\t<div class=\"comment-content\">\n\t\t\t\t\t",
    );
    // comment_text(): get_comment_text, then the comment_text filters.
    let value = c::comment_value(comment);
    let raw = c::filter(
        ctx,
        "get_comment_text",
        c::text(&c::field(comment, "comment_content")),
        &[value.clone(), Value::Array(PhpArray::new())],
    )?;
    let raw = c::string(raw, "get_comment_text")?;
    let mut rendered = content::comment_text(ctx, &raw, value)?;
    if pending && !show_pending_links {
        rendered = c::kses_strip(ctx, &rendered)?;
    }
    echo(ctx, rendered);
    echo(ctx, "\t\t\t\t</div><!-- .comment-content -->\n\n\t\t\t\t");
    if (c::field(comment, "comment_approved") == b"1" || show_pending_links)
        && let Some(reply) = c::reply_link_with(
            ctx,
            comment,
            depth,
            args.max_depth,
            b"div-comment",
            b"<div class=\"reply\">",
            b"</div>",
        )?
    {
        echo(ctx, reply);
    }
    echo(ctx, "\t\t\t</article><!-- .comment-body -->\n\t\t");
    Ok(())
}

/// edit_comment_link( $text, $before, $after ) for a comment.
pub fn edit_comment_link<C: ThemeContext>(
    ctx: &mut C,
    comment: &Row,
    text: &[u8],
    before: &[u8],
    after: &[u8],
) -> Result<(), ThemeError> {
    let id = c::int(&c::field(comment, "comment_ID"));
    if !ctx.theme_can("edit_comment", &[Value::Int(id)])? {
        return Ok(());
    }
    // get_edit_comment_link( $comment ) in the display context.
    let mut location = super::post::admin_url(ctx, "comment.php?action=editcomment&amp;c=")?;
    location.extend(id.to_string().as_bytes());
    let location = apply_filters(
        ctx,
        "get_edit_comment_link",
        Value::String(location),
        &[Value::Int(id), Value::String(b"display".to_vec())],
    );
    take_hook_error(ctx)?;
    let Value::String(location) = location else {
        return unsupported("non-string get_edit_comment_link results");
    };
    let href = content::esc_url(ctx, &location)?;
    let link = [
        b"<a class=\"comment-edit-link\" href=\"".as_slice(),
        &href,
        b"\">",
        text,
        b"</a>",
    ]
    .concat();
    let link = apply_filters(
        ctx,
        "edit_comment_link",
        Value::String(link),
        &[Value::Int(id), Value::String(text.to_vec())],
    );
    take_hook_error(ctx)?;
    let Value::String(link) = link else {
        return unsupported("non-string edit_comment_link results");
    };
    echo(ctx, [before, link.as_slice(), after].concat());
    Ok(())
}

/// Walker_Comment::ping().
fn ping<C: ThemeContext>(ctx: &mut C, comment: &Row) -> Result<(), ThemeError> {
    let id = c::field(comment, "comment_ID");
    let classes = c::comment_classes(ctx, comment, None)?;
    let author = comment_author_link(ctx, comment)?;
    echo(
        ctx,
        [
            b"\t\t<li id=\"comment-".as_slice(),
            &id,
            b"\" class=\"",
            &classes.join(&b' '),
            b"\">\n\t\t\t<div class=\"comment-body\">\n\t\t\t\tPingback: ",
            &author,
            b" ",
        ]
        .concat(),
    );
    edit_comment_link(
        ctx,
        comment,
        b"Edit",
        b"<span class=\"edit-link\">",
        b"</span>",
    )?;
    echo(ctx, "\t\t\t</div>\n\t\t");
    Ok(())
}

/// Walker::display_element() / Walker_Comment::display_element() for one
/// comment and its children.
fn display<C: ThemeContext>(
    ctx: &mut C,
    thread: &Thread,
    depth: i64,
    args: &ListArgs,
) -> Result<(), ThemeError> {
    let has_children = !thread.children.is_empty();
    // start_el(): $GLOBALS['comment_depth'] = $depth + 1.
    ctx.theme_state().comments.depth = depth + 1;
    let kind = c::field(&thread.comment, "comment_type");
    if matches!(kind.as_slice(), b"pingback" | b"trackback") && args.short_ping {
        ping(ctx, &thread.comment)?;
    } else {
        html5_comment(ctx, &thread.comment, depth + 1, has_children, args)?;
    }
    if has_children && (args.max_depth == 0 || args.max_depth > depth + 1) {
        // start_lvl(): $GLOBALS['comment_depth'] = $depth + 1.
        ctx.theme_state().comments.depth = depth + 1;
        echo(ctx, "<ol class=\"children\">\n");
        for child in &thread.children {
            display(ctx, child, depth + 1, args)?;
        }
        // end_lvl(): $GLOBALS['comment_depth'] = $depth + 1.
        ctx.theme_state().comments.depth = depth + 1;
        echo(ctx, "</ol><!-- .children -->\n");
    }
    // end_el().
    echo(ctx, "</li><!-- #comment-## -->\n");
    // At the maximum depth the children are displayed at this level.
    if has_children && args.max_depth != 0 && args.max_depth <= depth + 1 {
        for child in &thread.children {
            display(ctx, child, depth, args)?;
        }
    }
    Ok(())
}

/// wp_list_comments( array( 'avatar_size' => ..., 'style' => 'ol',
/// 'short_ping' => ... ) ) over the comments comments_template() loaded.
pub fn wp_list_comments<C: ThemeContext>(
    ctx: &mut C,
    avatar_size: i64,
    short_ping: bool,
) -> Result<(), ThemeError> {
    c::require_unhooked(ctx, &["wp_list_comments_args"])?;
    let Some(threads) = ctx.theme_state().classic.comments.threads.take() else {
        return Ok(());
    };
    let result = (|| {
        if threads.is_empty() {
            return Ok(());
        }
        let threaded = c::option(ctx, "thread_comments")?.to_bool();
        let max_depth = if threaded {
            c::option(ctx, "thread_comments_depth")?.to_int()
        } else {
            -1
        };
        // With max_num_comment_pages set, comments_template() loaded one
        // page and the walk covers it whole (page and per_page 0). Without
        // it, a paged walk over a single page shows every comment.
        if c::option(ctx, "page_comments")?.to_bool()
            && ctx.theme_state().classic.comments.max_pages == 0
        {
            let per_page = c::option(ctx, "comments_per_page")?.to_int();
            let roots = if max_depth == -1 {
                count(&threads)
            } else {
                threads.len()
            };
            if per_page > 0 && roots as i64 > per_page {
                return unsupported("paged comment walks over several pages");
            }
        }
        let args = ListArgs {
            avatar_size,
            short_ping,
            max_depth,
        };
        // Walker::walk(): a flat walk (max_depth -1) lists every comment at
        // the top level.
        ctx.theme_state().comments = Default::default();
        ctx.theme_state().comments.in_loop = true;
        if max_depth == -1 {
            fn flatten<'a>(threads: &'a [Thread], out: &mut Vec<&'a Thread>) {
                for t in threads {
                    out.push(t);
                    flatten(&t.children, out);
                }
            }
            let mut flat = Vec::new();
            flatten(&threads, &mut flat);
            for thread in flat {
                let single = Thread {
                    comment: thread.comment.clone(),
                    children: Vec::new(),
                };
                display(ctx, &single, 0, &args)?;
            }
        } else {
            for thread in &threads {
                display(ctx, thread, 0, &args)?;
            }
        }
        Ok(())
    })();
    ctx.theme_state().comments.in_loop = false;
    ctx.theme_state().classic.comments.threads = Some(threads);
    result
}

/// the_comments_pagination( $args ) with `mid_size`, `prev_text`,
/// `next_text` and `before_page_number`.
pub fn the_comments_pagination<C: ThemeContext>(
    ctx: &mut C,
    mid_size: i64,
    prev_text: &[u8],
    next_text: &[u8],
    before_page_number: &[u8],
) -> Result<(), ThemeError> {
    let main = super::conditional::main_query(ctx)?;
    if !main.flags.is_singular {
        return Ok(());
    }
    c::require_unhooked(ctx, &["navigation_markup_template"])?;
    let page = main
        .vars
        .get(&Key::from_bytes(b"cpage".to_vec()))
        .map_or(0, Value::to_int);
    let page = if page == 0 { 1 } else { page };
    let max_page = ctx.theme_state().classic.comments.max_pages;
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(());
    };
    let base = c::comments_pagination_base(ctx, &post)?;
    let links = crate::query_loop::paginate_links(
        ctx,
        &base,
        b"",
        max_page,
        page,
        Some(mid_size),
        Vec::new(),
        &crate::query_loop::Paginate {
            prev_next: Some((prev_text, next_text)),
            before_page_number,
            after_page_number: b"",
            add_fragment: b"#comments",
        },
    )?;
    let Some(links) = links.filter(|l| !l.is_empty()) else {
        return Ok(());
    };
    echo(
        ctx,
        [
            b"\n\t<nav class=\"navigation comments-pagination\" aria-label=\"Comments pagination\">\n\t\t<h2 class=\"screen-reader-text\">Comments pagination</h2>\n\t\t<div class=\"nav-links\">".as_slice(),
            &links,
            b"</div>\n\t</nav>",
        ]
        .concat(),
    );
    Ok(())
}

/// comment_form( $args ) for the global post.
pub fn comment_form<C: ThemeContext>(ctx: &mut C, args: PhpArray) -> Result<(), ThemeError> {
    let Some(post) = ctx.feed_state().post.clone() else {
        return Ok(());
    };
    let html = c::comment_form_with(ctx, &post, args, false)?;
    echo(ctx, html);
    Ok(())
}

/// The comment count `count()` of the loaded comments.
pub fn loaded_comment_count<C: ThemeContext>(ctx: &mut C) -> usize {
    ctx.theme_state()
        .classic
        .comments
        .threads
        .as_ref()
        .map_or(0, |t| count(t))
}
