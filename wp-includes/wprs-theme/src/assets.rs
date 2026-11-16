//! Core block front-end stylesheets (wp-includes/blocks/*/style.min.css),
//! shipped unchanged and embedded for wp_maybe_inline_styles.

/// (block directory name, style.min.css contents)
pub const BLOCK_STYLES: &[(&str, &str)] = &[
    (
        "accordion-heading",
        include_str!("../../blocks/accordion-heading/style.min.css"),
    ),
    (
        "accordion-item",
        include_str!("../../blocks/accordion-item/style.min.css"),
    ),
    (
        "accordion-panel",
        include_str!("../../blocks/accordion-panel/style.min.css"),
    ),
    (
        "accordion",
        include_str!("../../blocks/accordion/style.min.css"),
    ),
    (
        "archives",
        include_str!("../../blocks/archives/style.min.css"),
    ),
    ("audio", include_str!("../../blocks/audio/style.min.css")),
    ("avatar", include_str!("../../blocks/avatar/style.min.css")),
    (
        "breadcrumbs",
        include_str!("../../blocks/breadcrumbs/style.min.css"),
    ),
    ("button", include_str!("../../blocks/button/style.min.css")),
    (
        "buttons",
        include_str!("../../blocks/buttons/style.min.css"),
    ),
    (
        "calendar",
        include_str!("../../blocks/calendar/style.min.css"),
    ),
    (
        "categories",
        include_str!("../../blocks/categories/style.min.css"),
    ),
    ("code", include_str!("../../blocks/code/style.min.css")),
    (
        "columns",
        include_str!("../../blocks/columns/style.min.css"),
    ),
    (
        "comment-author-name",
        include_str!("../../blocks/comment-author-name/style.min.css"),
    ),
    (
        "comment-content",
        include_str!("../../blocks/comment-content/style.min.css"),
    ),
    (
        "comment-date",
        include_str!("../../blocks/comment-date/style.min.css"),
    ),
    (
        "comment-edit-link",
        include_str!("../../blocks/comment-edit-link/style.min.css"),
    ),
    (
        "comment-reply-link",
        include_str!("../../blocks/comment-reply-link/style.min.css"),
    ),
    (
        "comment-template",
        include_str!("../../blocks/comment-template/style.min.css"),
    ),
    (
        "comments-pagination",
        include_str!("../../blocks/comments-pagination/style.min.css"),
    ),
    (
        "comments",
        include_str!("../../blocks/comments/style.min.css"),
    ),
    ("cover", include_str!("../../blocks/cover/style.min.css")),
    (
        "details",
        include_str!("../../blocks/details/style.min.css"),
    ),
    ("embed", include_str!("../../blocks/embed/style.min.css")),
    ("file", include_str!("../../blocks/file/style.min.css")),
    (
        "footnotes",
        include_str!("../../blocks/footnotes/style.min.css"),
    ),
    (
        "gallery",
        include_str!("../../blocks/gallery/style.min.css"),
    ),
    ("group", include_str!("../../blocks/group/style.min.css")),
    (
        "heading",
        include_str!("../../blocks/heading/style.min.css"),
    ),
    ("icon", include_str!("../../blocks/icon/style.min.css")),
    ("image", include_str!("../../blocks/image/style.min.css")),
    (
        "latest-comments",
        include_str!("../../blocks/latest-comments/style.min.css"),
    ),
    (
        "latest-posts",
        include_str!("../../blocks/latest-posts/style.min.css"),
    ),
    ("list", include_str!("../../blocks/list/style.min.css")),
    (
        "loginout",
        include_str!("../../blocks/loginout/style.min.css"),
    ),
    ("math", include_str!("../../blocks/math/style.min.css")),
    (
        "media-text",
        include_str!("../../blocks/media-text/style.min.css"),
    ),
    (
        "navigation-link",
        include_str!("../../blocks/navigation-link/style.min.css"),
    ),
    (
        "navigation-overlay-close",
        include_str!("../../blocks/navigation-overlay-close/style.min.css"),
    ),
    (
        "navigation",
        include_str!("../../blocks/navigation/style.min.css"),
    ),
    (
        "page-list",
        include_str!("../../blocks/page-list/style.min.css"),
    ),
    (
        "paragraph",
        include_str!("../../blocks/paragraph/style.min.css"),
    ),
    (
        "playlist-track",
        include_str!("../../blocks/playlist-track/style.min.css"),
    ),
    (
        "playlist",
        include_str!("../../blocks/playlist/style.min.css"),
    ),
    (
        "post-author-biography",
        include_str!("../../blocks/post-author-biography/style.min.css"),
    ),
    (
        "post-author-name",
        include_str!("../../blocks/post-author-name/style.min.css"),
    ),
    (
        "post-author",
        include_str!("../../blocks/post-author/style.min.css"),
    ),
    (
        "post-comments-count",
        include_str!("../../blocks/post-comments-count/style.min.css"),
    ),
    (
        "post-comments-form",
        include_str!("../../blocks/post-comments-form/style.min.css"),
    ),
    (
        "post-comments-link",
        include_str!("../../blocks/post-comments-link/style.min.css"),
    ),
    (
        "post-content",
        include_str!("../../blocks/post-content/style.min.css"),
    ),
    (
        "post-date",
        include_str!("../../blocks/post-date/style.min.css"),
    ),
    (
        "post-excerpt",
        include_str!("../../blocks/post-excerpt/style.min.css"),
    ),
    (
        "post-featured-image",
        include_str!("../../blocks/post-featured-image/style.min.css"),
    ),
    (
        "post-navigation-link",
        include_str!("../../blocks/post-navigation-link/style.min.css"),
    ),
    (
        "post-template",
        include_str!("../../blocks/post-template/style.min.css"),
    ),
    (
        "post-terms",
        include_str!("../../blocks/post-terms/style.min.css"),
    ),
    (
        "post-time-to-read",
        include_str!("../../blocks/post-time-to-read/style.min.css"),
    ),
    (
        "post-title",
        include_str!("../../blocks/post-title/style.min.css"),
    ),
    (
        "preformatted",
        include_str!("../../blocks/preformatted/style.min.css"),
    ),
    (
        "pullquote",
        include_str!("../../blocks/pullquote/style.min.css"),
    ),
    (
        "query-pagination",
        include_str!("../../blocks/query-pagination/style.min.css"),
    ),
    (
        "query-title",
        include_str!("../../blocks/query-title/style.min.css"),
    ),
    (
        "query-total",
        include_str!("../../blocks/query-total/style.min.css"),
    ),
    ("quote", include_str!("../../blocks/quote/style.min.css")),
    (
        "read-more",
        include_str!("../../blocks/read-more/style.min.css"),
    ),
    ("rss", include_str!("../../blocks/rss/style.min.css")),
    ("search", include_str!("../../blocks/search/style.min.css")),
    (
        "separator",
        include_str!("../../blocks/separator/style.min.css"),
    ),
    (
        "site-logo",
        include_str!("../../blocks/site-logo/style.min.css"),
    ),
    (
        "site-tagline",
        include_str!("../../blocks/site-tagline/style.min.css"),
    ),
    (
        "site-title",
        include_str!("../../blocks/site-title/style.min.css"),
    ),
    (
        "social-links",
        include_str!("../../blocks/social-links/style.min.css"),
    ),
    ("spacer", include_str!("../../blocks/spacer/style.min.css")),
    (
        "tab-list",
        include_str!("../../blocks/tab-list/style.min.css"),
    ),
    (
        "tab-panel",
        include_str!("../../blocks/tab-panel/style.min.css"),
    ),
    ("table", include_str!("../../blocks/table/style.min.css")),
    ("tabs", include_str!("../../blocks/tabs/style.min.css")),
    (
        "tag-cloud",
        include_str!("../../blocks/tag-cloud/style.min.css"),
    ),
    (
        "term-count",
        include_str!("../../blocks/term-count/style.min.css"),
    ),
    (
        "term-description",
        include_str!("../../blocks/term-description/style.min.css"),
    ),
    (
        "term-name",
        include_str!("../../blocks/term-name/style.min.css"),
    ),
    (
        "term-template",
        include_str!("../../blocks/term-template/style.min.css"),
    ),
    (
        "text-columns",
        include_str!("../../blocks/text-columns/style.min.css"),
    ),
    ("verse", include_str!("../../blocks/verse/style.min.css")),
    ("video", include_str!("../../blocks/video/style.min.css")),
];

/// wp-includes/css/dist/block-library/common.min.css (wp-block-library).
pub const BLOCK_LIBRARY_COMMON: &str = include_str!("../../css/dist/block-library/common.min.css");
/// wp-includes/css/wp-block-template-skip-link.min.css.
pub const SKIP_LINK: &str = include_str!("../../css/wp-block-template-skip-link.min.css");
/// wp-includes/js/wp-emoji-loader.min.js.
pub const EMOJI_LOADER: &str = include_str!("../../js/wp-emoji-loader.min.js");
/// The bundled theme's style.min.css.
pub const THEME_STYLE: &str =
    include_str!("../../../wp-content/themes/twentytwentyfive/style.min.css");
