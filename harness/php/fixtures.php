<?php
// Loaded only by WP-CLI against the disposable native reference site.
// Smoke fixture: broader unit-content, scale and multisite families remain required.
// Deliberate test-only marker: both oracle and copied target receive identical
// fixture metadata. This does not create a supported PHP database migration.
update_option('wprs_db_version', '1', false);
$ensure_post = static function (string $slug, array $data): int {
    $existing_post = get_page_by_path($slug, OBJECT, $data['post_type'] ?? 'post');
    $found = $existing_post ? [$existing_post] : [];
    $data += ['post_type' => 'post', 'post_title' => 'Harness ' . $slug, 'post_content' => '<!-- wp:paragraph --><p>Reference fixture: ' . $slug . ' &amp; café.</p><!-- /wp:paragraph -->', 'post_status' => 'publish', 'post_date' => '2024-02-29 12:34:56', 'post_date_gmt' => '2024-02-29 04:34:56', 'post_author' => 1];
    $data['post_name'] = $slug;
    if ($found) {
        $changed = false;
        foreach ($data as $key => $value) { if ((string)$found[0]->$key !== (string)$value) { $changed = true; break; } }
        if (!$changed) { return $found[0]->ID; }
        $data['ID'] = $found[0]->ID;
    }
    $id = wp_insert_post($data, true);
    if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
    return $id;
};
update_option('timezone_string', 'Australia/Perth');
update_option('gmt_offset', 8);
update_option('posts_per_page', 2);
update_option('comments_per_page', 2);
update_option('page_comments', 1);
// No future transition or background cron may change the snapshot during a run.
// Nor may a cache expire: the theme's pattern-file cache is a 30-minute site
// transient that only the PHP reference reads and rewrites, so once it expired
// the next PHP write request regenerated it and the compared database states
// differed. Prime it and pin its expiry past any run.
wp_get_theme()->get_block_patterns();
foreach ($GLOBALS['wpdb']->get_col("SELECT option_name FROM {$GLOBALS['wpdb']->options} WHERE option_name LIKE '\\_site\\_transient\\_timeout\\_wp\\_theme\\_files\\_patterns-%'") as $pattern_cache_timeout) {
    update_option($pattern_cache_timeout, 2000000000);
}
$ids = [];
foreach (['published', 'second', 'third', 'private', 'draft', 'future', 'password'] as $kind) {
    $data = ['comment_status' => 'open', 'ping_status' => 'open'];
    if (in_array($kind, ['private', 'draft', 'future'], true)) { $data['post_status'] = $kind; }
    if ($kind === 'future') { $data['post_date'] = '2099-01-01 12:00:00'; $data['post_date_gmt'] = '2099-01-01 04:00:00'; }
    if ($kind === 'password') { $data['post_password'] = 'harness-password'; }
    $ids[$kind] = $ensure_post('wprs-' . $kind, $data);
}
stick_post($ids['published']);
// Feed enclosures (rss_enclosure, atom_enclosure): well formed, padded with an
// extra mime word, a one line value, and a swapped length/type pair whose
// text/html type is only allowed with unfiltered_html.
delete_post_meta($ids['second'], 'enclosure');
foreach ([
    "http://example.org/wprs/a.mp3\n12345\naudio/mpeg\n",
    "https://example.org/b.mp4\n 99 \nvideo/mp4 codecs=x\n",
    "https://example.org/one-line.ogg",
    "https://example.org/c.html?x=1&y=2\ntext/html\n77\n",
] as $enclosure) {
    add_post_meta($ids['second'], 'enclosure', $enclosure);
}
$ids['page'] = $ensure_post('wprs-page', ['post_type' => 'page']);
$category = term_exists('wprs-category', 'category');
if (!$category) { $category = wp_insert_term('Harness category', 'category', ['slug' => 'wprs-category']); }
$tag = term_exists('wprs-tag', 'post_tag');
if (!$tag) { $tag = wp_insert_term('Harness tag', 'post_tag', ['slug' => 'wprs-tag']); }
if (is_wp_error($category) || is_wp_error($tag)) { throw new RuntimeException('Fixture term creation failed'); }
wp_set_post_terms($ids['published'], [(int)$category['term_id']], 'category');
wp_set_post_terms($ids['published'], [(int)$tag['term_id']], 'post_tag');
foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
    $login = 'wprs_' . $role;
    $user = get_user_by('login', $login);
    $id = $user ? $user->ID : wp_insert_user(['user_login' => $login, 'user_pass' => wp_generate_password(32), 'user_email' => $login . '@example.test', 'role' => $role]);
    if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
    (new WP_User($id))->set_role($role);
}
$existing = get_comments(['post_id' => $ids['published'], 'meta_key' => 'wprs_fixture', 'number' => 0, 'status' => 'all']);
if (!$existing) {
    $parent = 0;
    for ($i = 0; $i < 5; $i++) {
        $id = wp_insert_comment(['comment_post_ID' => $ids['published'], 'comment_author' => 'Harness reader ' . $i, 'comment_author_email' => 'reader' . $i . '@example.test', 'comment_content' => 'Comment ' . $i, 'comment_approved' => $i === 4 ? '0' : '1', 'comment_parent' => $i === 1 ? $parent : 0, 'comment_date' => '2024-03-01 12:00:00', 'comment_date_gmt' => '2024-03-01 04:00:00']);
        add_comment_meta($id, 'wprs_fixture', '1');
        if ($i === 0) { $parent = $id; }
    }
}
update_post_meta($ids['published'], 'wprs_structured', ['ordered' => ['b' => 2, 'a' => 1], 'list' => [false, null, 'café'], 'mixed' => [3 => 'integer key', 'string' => true]]);
update_post_meta($ids['published'], 'wprs_json_string', '{"must":"remain a string"}');
update_post_meta($ids['published'], 'wprs_sql_null', null);
update_post_meta($ids['published'], 'wprs_sql_empty', '');
update_option('wprs_fixture_ids', $ids, false);
require __DIR__ . '/caps-fixtures.php';
$base = home_url();
$corpus = [];
$add = static function (string $id, string $url) use (&$corpus, $base): void {
    if (!str_starts_with($url, $base)) { throw new RuntimeException('Fixture URL is not local'); }
    $corpus[] = ['id' => 'http:' . $id, 'path' => substr($url, strlen($base)) ?: '/'];
};
$add('home', $base . '/');
foreach ($ids as $kind => $id) { $add('post-' . $kind, get_permalink($id)); }
$add('category', get_term_link((int)$category['term_id'], 'category'));
$add('tag', get_term_link((int)$tag['term_id'], 'post_tag'));
$add('author', get_author_posts_url(1));
$add('date', get_month_link(2024, 2));
$add('search', get_search_link('fixture'));
$add('feed', get_feed_link('rss2'));
$add('comments-feed', get_post_comments_feed_link($ids['published']));
foreach (['atom', 'rdf'] as $feed) { $add("feed-$feed", get_feed_link($feed)); }
$add('comments-feed-site', get_feed_link('comments_rss2'));
$add('comments-feed-rdf', get_feed_link('comments_rdf'));
$add('comments-feed-rss', get_feed_link('comments_rss'));
$add('comments-feed-category', $base . '/?cat=' . (int)$category['term_id'] . '&feed=comments-rss2');
$add('comments-feed-search', $base . '/?s=fixture&feed=comments-rss2');
$add('feed-atom-category', $base . '/?cat=' . (int)$category['term_id'] . '&feed=atom');
// PHP prints reply links unescaped in Atom comment feeds (invalid XML), so
// these cases list no replies; the unit family compares the others as text.
$add('comments-feed-atom-post', get_post_comments_feed_link($ids['second'], 'atom'));
$add('comments-feed-atom-page', get_post_comments_feed_link($ids['page'], 'atom'));
$add('feed-paged-404', $base . '/?feed=rss2&paged=9');
$add('feed-atom-paged-404', $base . '/?feed=atom&paged=9');
$add('feed-invalid-type', $base . '/?feed=wprs-nothing');
// Conditional GET (WP::send_headers): a client cache newer than the feed ends
// the request with a bodiless 304; a stale or mismatched one gets the feed.
$feed_etag = '"' . md5(mysql2date('D, d M Y H:i:s', get_lastpostmodified('GMT'), false) . ' GMT') . '"';
$add('feed-304-modified', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Sat, 15 Aug 2099 12:30:45 GMT'];
$add('feed-304-old-date', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Tue, 06 Nov 2001 08:49:37 GMT'];
$add('feed-304-etag', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-None-Match' => $feed_etag];
$add('feed-304-both', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT', 'If-None-Match' => $feed_etag];
$add('feed-304-both-etag-mismatch', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT', 'If-None-Match' => '"wprs-stale"'];
$add('feed-304-stale', get_feed_link('rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Mon, 01 Jan 2001 00:00:00 GMT', 'If-None-Match' => '"wprs-stale"'];
$add('feed-304-atom', get_feed_link('atom'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-rdf', get_feed_link('rdf'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 +0000'];
$add('feed-304-rss', $base . '/?feed=rss');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-feed-alias', $base . '/?feed=feed');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-paged-404', $base . '/?feed=rss2&paged=9');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-invalid-type', $base . '/?feed=wprs-nothing');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('comments-feed-304', get_post_comments_feed_link($ids['published']));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('comments-feed-304-site', get_feed_link('comments_rss2'));
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-post-feed', $base . '/?p=' . $ids['published'] . '&feed=rss2');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-without-comments', $base . '/?p=' . $ids['published'] . '&feed=rss2&withoutcomments=1');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-password', $base . '/?p=' . $ids['password'] . '&feed=rss2');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('feed-304-page', $base . '/?page_id=' . $ids['page'] . '&feed=rss2');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT'];
$add('home-conditional-ignored', $base . '/');
$corpus[array_key_last($corpus)]['headers'] = ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT', 'If-None-Match' => $feed_etag];
// Per-author, per-tag, search and date feeds and RSS 0.92.
$add('feed-rss092', $base . '/?feed=rss');
$add('feed-author', $base . '/?author=1&feed=rss2');
$add('feed-author-atom', $base . '/?author=1&feed=atom');
$add('feed-tag', $base . '/?tag=wprs-tag&feed=atom');
$add('feed-search', $base . '/?s=fixture&feed=rss2');
$add('feed-search-atom', $base . '/?s=fixture&feed=atom');
$add('feed-date', $base . '/?m=202402&feed=rss2');
$add('feed-rdf-author', $base . '/?author=1&feed=rdf');
$add('search-empty', $base . '/?s=');
$add('page-two', add_query_arg('paged', 2, $base . '/'));
$add('sitemap', get_sitemap_url('index'));
$add('sitemap-posts', get_sitemap_url('posts', 'post', 1));
$add('sitemap-pages', get_sitemap_url('posts', 'page', 1));
$add('sitemap-categories', get_sitemap_url('taxonomies', 'category', 1));
$add('sitemap-tags', get_sitemap_url('taxonomies', 'post_tag', 1));
$add('sitemap-users', get_sitemap_url('users', '', 1));
$add('sitemap-users-unpaged', $base . '/?sitemap=users');
$add('sitemap-posts-out-of-range', $base . '/?sitemap=posts&sitemap-subtype=post&paged=99');
$add('sitemap-unknown-subtype', $base . '/?sitemap=posts&sitemap-subtype=attachment&paged=1');
$add('sitemap-unknown-provider', $base . '/?sitemap=wprs-missing');
$add('sitemap-private', get_sitemap_url('index'));
$corpus[array_key_last($corpus)]['option_overrides'] = ['blog_public' => '0'];
$add('sitemap-stylesheet', $base . '/?sitemap-stylesheet=sitemap');
$add('sitemap-stylesheet-index', $base . '/?sitemap-stylesheet=index');
$add('sitemap-stylesheet-invalid', $base . '/?sitemap-stylesheet=wprs-missing');
// wp_robots on HTML pages: a private site (wp_robots_noindex) and comment reply
// or unapproved-comment query arguments (wp_robots_no_robots).
foreach (['home-private' => $base . '/', 'post-private-site' => get_permalink($ids['published']), 'search-private' => get_search_link('fixture')] as $case => $url) {
    $add($case, $url);
    $corpus[array_key_last($corpus)]['option_overrides'] = ['blog_public' => '0'];
}
$add('post-replytocom', $base . '/?p=' . $ids['published'] . '&replytocom=1');
$add('post-unapproved-preview', $base . '/?p=' . $ids['published'] . '&unapproved=1&moderation-hash=wprs');
$corpus[array_key_last($corpus)]['same_second'] = true;
$add('robots', $base . '/robots.txt');
// Plain permalinks do not register the robots.txt rewrite; exercise the body
// through its actual query variable as well as retaining the path/redirect case.
$add('robots-query', $base . '/?robots=1');
$add('robots-private', $base . '/?robots=1');
$corpus[array_key_last($corpus)]['option_overrides'] = ['blog_public' => '0'];
$add('404', $base . '/?p=999999999');
$add('unknown-route', $base . '/wprs-does-not-exist');
$add('canonical', $base . '/?p=' . $ids['page']);
$add('malformed', $base . '/?p=not-a-number');
$add('rest-posts', $base . '/?rest_route=/wp/v2/posts');
$add('rest-post', $base . '/?rest_route=/wp/v2/posts/' . $ids['published']);
$add('rest-users', $base . '/?rest_route=/wp/v2/users');
$add('rest-unknown', $base . '/?rest_route=/wp/v2/wprs-missing');
$add('rest-post-draft', $base . '/?rest_route=/wp/v2/posts/' . $ids['draft']);
$add('rest-post-missing', $base . '/?rest_route=/wp/v2/posts/999999999');
$add('rest-post-password', $base . '/?rest_route=/wp/v2/posts/' . $ids['password']);
$add('rest-post-trailing', $base . '/?rest_route=/wp/v2/posts/' . $ids['published'] . '/');
$add('rest-user', $base . '/?rest_route=/wp/v2/users/1');
$add('rest-user-no-posts', $base . '/?rest_route=/wp/v2/users/' . get_user_by('login', 'wprs_subscriber')->ID);
$add('rest-pages', $base . '/?rest_route=/wp/v2/pages');
$add('rest-page', $base . '/?rest_route=/wp/v2/pages/' . $ids['page']);
$add('rest-categories', $base . '/?rest_route=/wp/v2/categories');
$add('rest-category', $base . '/?rest_route=/wp/v2/categories/' . (int)$category['term_id']);
$add('rest-tags', $base . '/?rest_route=/wp/v2/tags');
$add('rest-comments', $base . '/?rest_route=/wp/v2/comments');
foreach ([
    'rest-posts-per-page' => '/wp/v2/posts&per_page=2',
    'rest-posts-page-two' => '/wp/v2/posts&per_page=2&page=2',
    'rest-posts-last-page' => '/wp/v2/posts&page=2&per_page=5',
    'rest-posts-page-past' => '/wp/v2/posts&page=99',
    'rest-posts-per-page-zero' => '/wp/v2/posts&per_page=0',
    'rest-posts-per-page-type' => '/wp/v2/posts&per_page=abc&page=0',
    'rest-posts-context-invalid' => '/wp/v2/posts&context=EDIT&per_page=0',
    'rest-posts-context-array' => '/wp/v2/posts&context%5B%5D=view',
    'rest-search-context-invalid' => '/wp/v2/search&context=edit',
    'rest-block-directory-context-array' => '/wp/v2/block-directory/search&term=wprs&context%5B%5D=view',
    'rest-posts-fields' => '/wp/v2/posts&_fields=id,title.rendered',
    'rest-post-fields-links' => '/wp/v2/posts/' . $ids['published'] . '&_fields=id,_links',
    'rest-post-context-view' => '/wp/v2/posts/' . $ids['published'] . '&context=view&unknown=1',
    'rest-users-per-page' => '/wp/v2/users&per_page=1&page=1',
    'rest-categories-page-two' => '/wp/v2/categories&per_page=1&page=2',
    'rest-categories-page-past' => '/wp/v2/categories&page=5',
    'rest-tags-page-past' => '/wp/v2/tags&page=3',
    'rest-comments-page-two' => '/wp/v2/comments&per_page=2&page=2',
    'rest-comments-page-past' => '/wp/v2/comments&page=40',
    'rest-post-embed' => '/wp/v2/posts/' . $ids['published'] . '&_embed',
    'rest-post-embed-author' => '/wp/v2/posts/' . $ids['published'] . '&_embed=author',
    'rest-posts-embed' => '/wp/v2/posts&_embed=1&per_page=3',
    'rest-page-embed' => '/wp/v2/pages/' . $ids['page'] . '&_embed',
    'rest-comment-embed' => '/wp/v2/comments/' . get_comments(['post_id' => $ids['published'], 'meta_key' => 'wprs_fixture', 'number' => 1, 'offset' => 1, 'status' => 'all', 'orderby' => 'comment_ID', 'order' => 'ASC'])[0]->comment_ID . '&_embed',
    'rest-post-context-embed' => '/wp/v2/posts/' . $ids['published'] . '&context=embed',
    'rest-user-context-embed' => '/wp/v2/users/1&context=embed',
    'rest-comments-post' => '/wp/v2/comments&post=' . $ids['published'],
    'rest-comments-post-draft' => '/wp/v2/comments&post=' . $ids['draft'],
    'rest-categories-post' => '/wp/v2/categories&post=' . $ids['published'],
    'rest-tags-post-draft' => '/wp/v2/tags&post=' . $ids['draft'],
    'rest-tags-post-missing' => '/wp/v2/tags&post=999999999',
    'rest-types' => '/wp/v2/types',
    'rest-type-post' => '/wp/v2/types/post',
    'rest-type-embed' => '/wp/v2/types/page&context=embed',
    'rest-type-hidden' => '/wp/v2/types/revision',
    'rest-type-missing' => '/wp/v2/types/wprs-missing',
    'rest-taxonomies' => '/wp/v2/taxonomies',
    'rest-taxonomy' => '/wp/v2/taxonomies/category',
    'rest-taxonomy-hidden' => '/wp/v2/taxonomies/post_format',
    'rest-taxonomy-missing' => '/wp/v2/taxonomies/wprs-missing',
    'rest-statuses' => '/wp/v2/statuses',
    'rest-status' => '/wp/v2/statuses/publish',
    'rest-status-draft' => '/wp/v2/statuses/draft',
    'rest-status-missing' => '/wp/v2/statuses/wprs-missing',
    'rest-posts-order-bad' => '/wp/v2/posts&order=up',
    'rest-posts-orderby-bad' => '/wp/v2/posts&orderby=bogus',
    'rest-posts-include-bad' => '/wp/v2/posts&include=1,x',
    'rest-posts-relevance' => '/wp/v2/posts&orderby=relevance',
    'rest-posts-orderby-include' => '/wp/v2/posts&orderby=include',
    'rest-posts-search' => '/wp/v2/posts&search=wprs',
    'rest-posts-search-relevance' => '/wp/v2/posts&search=fixture&orderby=relevance&_fields=id,title',
    'rest-posts-include' => '/wp/v2/posts&include=' . $ids['published'] . ',' . $ids['second'] . '&_fields=id',
    'rest-posts-exclude-asc' => '/wp/v2/posts&exclude=' . $ids['published'] . '&order=asc&_fields=id',
    'rest-posts-author' => '/wp/v2/posts&author=1,2&_fields=id',
    'rest-posts-title-asc' => '/wp/v2/posts&orderby=title&order=asc&_fields=id',
    'rest-posts-slug-order' => '/wp/v2/posts&orderby=slug&_fields=id,slug',
    'rest-pages-author-exclude' => '/wp/v2/pages&author_exclude=1',
    'rest-post-embed-terms' => '/wp/v2/posts/' . $ids['published'] . '&_embed=wp:term,author',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// A fixed, far-future administrator session shared by both databases. The
// cookie value is derived from the local salts and stays in the ignored corpus.
$session_token = 'wprs-harness-session-token-0000000000000000';
update_user_meta(1, 'session_tokens', [hash('sha256', $session_token) => ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000]]);
$logged_in_cookie = LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie(1, 2000000000, 'logged_in', $session_token));
// Feeds requested by a logged-in viewer: WP::send_headers adds the nocache
// headers, and the conditional GET still answers 304 when the cache is fresh.
foreach ([
    'feed-logged-in' => [get_feed_link('rss2'), []],
    'feed-logged-in-atom' => [get_feed_link('atom'), []],
    'comments-feed-logged-in' => [get_post_comments_feed_link($ids['published']), []],
    'comments-feed-logged-in-site' => [get_feed_link('comments_rss2'), []],
    'comments-feed-logged-in-atom' => [get_post_comments_feed_link($ids['second'], 'atom'), []],
    'comments-feed-logged-in-304' => [get_post_comments_feed_link($ids['published']), ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT']],
    'feed-logged-in-author' => [$base . '/?author=1&feed=rss2', []],
    'feed-logged-in-search' => [$base . '/?s=fixture&feed=atom', []],
    'feed-logged-in-304-modified' => [get_feed_link('rss2'), ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT']],
    'feed-logged-in-304-etag' => [get_feed_link('rss2'), ['If-None-Match' => $feed_etag]],
    'feed-logged-in-304-stale' => [get_feed_link('rss2'), ['If-Modified-Since' => 'Mon, 01 Jan 2001 00:00:00 GMT']],
    'feed-logged-in-304-paged-404' => [$base . '/?feed=rss2&paged=9', ['If-Modified-Since' => 'Fri, 01 Jan 2100 00:00:00 GMT']],
] as $feed_case => [$feed_url, $feed_headers]) {
    $add($feed_case, $feed_url);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie] + $feed_headers;
}
$add('rest-cookie-no-nonce', $base . '/?rest_route=/wp/v2/users');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie];
$add('rest-cookie-bad-nonce', $base . '/?rest_route=/wp/v2/users');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie, 'X-WP-Nonce' => 'deadbeef00'];
$add('rest-cookie-bad-hash', $base . '/?rest_route=/wp/v2/users');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => LOGGED_IN_COOKIE . '=wprs_admin%7C2000000000%7C' . $session_token . '%7Cbad', 'X-WP-Nonce' => 'deadbeef00'];
$add('rest-me-anonymous', $base . '/?rest_route=/wp/v2/users/me');
$add('rest-me', $base . '/?rest_route=/wp/v2/users/me');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie];
$corpus[array_key_last($corpus)]['wp_nonce_user'] = 1;
$corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
$add('rest-logged-in-user', $base . '/?rest_route=/wp/v2/users/1');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie];
$corpus[array_key_last($corpus)]['wp_nonce_user'] = 1;
$corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
$add('rest-logged-in-other-user', $base . '/?rest_route=/wp/v2/users/' . get_user_by('login', 'wprs_subscriber')->ID);
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie];
$corpus[array_key_last($corpus)]['wp_nonce_user'] = 1;
$corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
$subscriber = get_user_by('login', 'wprs_subscriber');
$subscriber_token = 'wprs-harness-subscriber-token-00000000000000';
update_user_meta($subscriber->ID, 'session_tokens', [hash('sha256', $subscriber_token) => ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000]]);
$subscriber_cookie = LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($subscriber->ID, 2000000000, 'logged_in', $subscriber_token));
// Front-end documents authenticated through real persisted cookie sessions.
foreach (['administrator', 'editor', 'author', 'subscriber'] as $front_role) {
    $front_user = $front_role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $front_role);
    $front_token = $front_role === 'administrator' ? $session_token : ($front_role === 'subscriber' ? $subscriber_token : 'wprs-harness-front-' . $front_role . '-token-00000000');
    update_user_meta($front_user->ID, 'session_tokens', [hash('sha256', $front_token) => ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000]]);
    $front_cookie = LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($front_user->ID, 2000000000, 'logged_in', $front_token));
    $role_cookies[$front_role] = $front_cookie;
    foreach (['home' => $base . '/', 'post' => get_permalink($ids['published']), 'page' => get_permalink($ids['page']), 'archive' => get_term_link((int)$category['term_id'], 'category'), 'search' => get_search_link('fixture'), '404' => $base . '/?p=999999999'] as $front_kind => $front_url) {
        $add('front-' . $front_role . '-' . $front_kind, $front_url);
        $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $front_cookie];
    }
}
// Feeds requested by each non-administrator role: the nocache headers are the
// same, but read_private_posts decides whether the private post is listed.
foreach (['editor', 'author', 'subscriber'] as $feed_role) {
    foreach ([
        'feed' => get_feed_link('rss2'),
        'feed-atom' => get_feed_link('atom'),
        'comments-feed' => get_feed_link('comments_rss2'),
        'comments-feed-private' => get_post_comments_feed_link($ids['private']),
        'feed-private-post' => $base . '/?p=' . $ids['private'] . '&feed=rss2',
    ] as $feed_kind => $feed_url) {
        $add($feed_kind . '-logged-in-' . $feed_role, $feed_url);
        $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $role_cookies[$feed_role]];
    }
}
foreach (['mobile-agent' => ['User-Agent' => 'Mobile'], 'mobile-hint' => ['Sec-CH-UA-Mobile' => '?1'], 'desktop-hint' => ['Sec-CH-UA-Mobile' => '?0', 'User-Agent' => 'Mobile']] as $mobile_case => $mobile_headers) {
    $add('front-' . $mobile_case, $base . '/');
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $logged_in_cookie] + $mobile_headers;
}
$add('front-invalid-cookie', $base . '/');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => LOGGED_IN_COOKIE . '=wprs_admin%7C2000000000%7C' . $session_token . '%7Cbad'];
$add('front-expired-cookie', $base . '/');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie(1, 1700000000, 'logged_in', $session_token))];
$add('front-missing-session', $base . '/');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie(1, 2000000000, 'logged_in', 'wprs-no-persisted-session-token-0000000000'))];
$hidden_user = get_user_by('login', 'wprs_contributor');
update_user_meta($hidden_user->ID, 'show_admin_bar_front', 'false');
$hidden_token = 'wprs-hidden-toolbar-session-token-00000000';
update_user_meta($hidden_user->ID, 'session_tokens', [hash('sha256', $hidden_token) => ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000]]);
$add('front-toolbar-hidden', get_permalink($ids['published']));
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($hidden_user->ID, 2000000000, 'logged_in', $hidden_token))];
$rest_draft_page = $ensure_post('wprs-rest-draft-page', ['post_type' => 'page', 'post_status' => 'draft']);
$rest_trash_id = (int)get_option('wprs_rest_trash_fixture', 0);
if (!$rest_trash_id || !get_post($rest_trash_id)) {
    $rest_trash_id = $ensure_post('wprs-rest-already-trash', ['post_status' => 'draft']);
    wp_trash_post($rest_trash_id);
    update_option('wprs_rest_trash_fixture', $rest_trash_id, false);
}
foreach ([
    'rest-admin-post' => ['/wp/v2/posts/' . $ids['published'], $logged_in_cookie, 1],
    'rest-admin-draft' => ['/wp/v2/posts/' . $ids['draft'], $logged_in_cookie, 1],
    'rest-admin-private' => ['/wp/v2/posts/' . $ids['private'], $logged_in_cookie, 1],
    'rest-admin-future' => ['/wp/v2/posts/' . $ids['future'], $logged_in_cookie, 1],
    'rest-admin-password' => ['/wp/v2/posts/' . $ids['password'], $logged_in_cookie, 1],
    'rest-admin-page' => ['/wp/v2/pages/' . $ids['page'], $logged_in_cookie, 1],
    'rest-admin-edit-post' => ['/wp/v2/posts/' . $ids['published'] . '&context=edit', $logged_in_cookie, 1],
    'rest-admin-edit-draft' => ['/wp/v2/posts/' . $ids['draft'] . '&context=edit', $logged_in_cookie, 1],
    'rest-admin-edit-password' => ['/wp/v2/posts/' . $ids['password'] . '&context=edit', $logged_in_cookie, 1],
    'rest-admin-edit-future' => ['/wp/v2/posts/' . $ids['future'] . '&context=edit', $logged_in_cookie, 1],
    'rest-admin-edit-page' => ['/wp/v2/pages/' . $ids['page'] . '&context=edit', $logged_in_cookie, 1],
    'rest-admin-edit-hello' => ['/wp/v2/posts/1&context=edit', $logged_in_cookie, 1],
    'rest-subscriber-edit-post' => ['/wp/v2/posts/' . $ids['published'] . '&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-post' => ['/wp/v2/posts/' . $ids['published'], $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-draft' => ['/wp/v2/posts/' . $ids['draft'], $subscriber_cookie, $subscriber->ID],
    'rest-admin-posts' => ['/wp/v2/posts', $logged_in_cookie, 1],
    'rest-admin-pages' => ['/wp/v2/pages', $logged_in_cookie, 1],
    'rest-admin-posts-edit' => ['/wp/v2/posts&context=edit', $logged_in_cookie, 1],
    'rest-admin-pages-edit' => ['/wp/v2/pages&context=edit', $logged_in_cookie, 1],
    'rest-admin-posts-draft' => ['/wp/v2/posts&status=draft', $logged_in_cookie, 1],
    'rest-admin-posts-private' => ['/wp/v2/posts&status=private', $logged_in_cookie, 1],
    'rest-admin-posts-future-edit' => ['/wp/v2/posts&status=future&context=edit', $logged_in_cookie, 1],
    'rest-admin-posts-any' => ['/wp/v2/posts&status=any&per_page=2', $logged_in_cookie, 1],
    'rest-admin-posts-statuses' => ['/wp/v2/posts&status=publish,draft,private&context=edit', $logged_in_cookie, 1],
    'rest-admin-posts-search' => ['/wp/v2/posts&search=Harness', $logged_in_cookie, 1],
    'rest-admin-posts-invalid-status' => ['/wp/v2/posts&status=missing', $logged_in_cookie, 1],
    'rest-subscriber-posts' => ['/wp/v2/posts', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-posts-edit' => ['/wp/v2/posts&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-pages-edit' => ['/wp/v2/pages&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-posts-private' => ['/wp/v2/posts&status=private', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-posts-draft' => ['/wp/v2/posts&status=draft', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-me' => ['/wp/v2/users/me', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-admin-user' => ['/wp/v2/users/1', $subscriber_cookie, $subscriber->ID],
    'rest-block-types-all' => ['/wp/v2/block-types', $logged_in_cookie, 1],
    'rest-block-types-namespace' => ['/wp/v2/block-types/core&context=embed&_fields=name,attributes.content', $logged_in_cookie, 1],
    'rest-block-types-namespace-query' => ['/wp/v2/block-types/missing&namespace=core&_fields=name', $logged_in_cookie, 1],
    'rest-block-types-empty-namespace' => ['/wp/v2/block-types&namespace=missing', $logged_in_cookie, 1],
    'rest-block-types-dynamic' => ['/wp/v2/block-types/core/template-part&context=edit', $logged_in_cookie, 1],
    'rest-block-types-missing' => ['/wp/v2/block-types/core/wprs-missing', $logged_in_cookie, 1],
    'rest-block-types-subscriber' => ['/wp/v2/block-types/core/wprs-missing', $subscriber_cookie, $subscriber->ID],
    'rest-icons-all' => ['/wp/v2/icons&per_page=1&page=2', $logged_in_cookie, 1],
    'rest-icons-search' => ['/wp/v2/icons&collection=core&search=%20ARROW%20DOWN%20LEFT%20', $logged_in_cookie, 1],
    'rest-icons-collection-override' => ['/wp/v2/icons/wprs-missing&collection=core&_fields=name', $logged_in_cookie, 1],
    'rest-icons-item' => ['/wp/v2/icons/core/plus&context=edit&_embed=1', $logged_in_cookie, 1],
    'rest-icons-item-override' => ['/wp/v2/icons/core/plus&name=core/arrow-up&_fields=label', $logged_in_cookie, 1],
    'rest-icons-item-missing' => ['/wp/v2/icons/core/wprs-missing', $logged_in_cookie, 1],
    'rest-icons-collection-missing' => ['/wp/v2/icons/wprs-missing', $logged_in_cookie, 1],
    'rest-icons-invalid-collection' => ['/wp/v2/icons/core&collection=Core', $logged_in_cookie, 1],
    'rest-icons-invalid-search' => ['/wp/v2/icons/core&search[]=arrow&context=invalid&collection=Core', $logged_in_cookie, 1],
    'rest-icons-subscriber' => ['/wp/v2/icons/core/wprs-missing', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-list' => ['/wp-abilities/v1/abilities', $logged_in_cookie, 1],
    'rest-abilities-list-subscriber' => ['/wp-abilities/v1/abilities&context=embed', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-list-page' => ['/wp-abilities/v1/abilities&per_page=1&page=2', $logged_in_cookie, 1],
    'rest-abilities-list-category' => ['/wp-abilities/v1/abilities&category=user&_fields=name,category', $logged_in_cookie, 1],
    'rest-abilities-list-namespace' => ['/wp-abilities/v1/abilities&namespace=core&_fields=name', $logged_in_cookie, 1],
    'rest-abilities-list-namespace-none' => ['/wp-abilities/v1/abilities&namespace=wprs&per_page=5', $logged_in_cookie, 1],
    'rest-abilities-list-edit' => ['/wp-abilities/v1/abilities&context=edit&per_page=2', $logged_in_cookie, 1],
    'rest-abilities-item' => ['/wp-abilities/v1/abilities/core/get-site-info', $logged_in_cookie, 1],
    'rest-abilities-item-user' => ['/wp-abilities/v1/abilities/core/get-user-info&context=embed', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-item-env-fields' => ['/wp-abilities/v1/abilities/core/get-environment-info&_fields=name,meta,_links', $logged_in_cookie, 1],
    'rest-abilities-item-missing' => ['/wp-abilities/v1/abilities/core/wprs-missing', $logged_in_cookie, 1],
    'rest-abilities-item-bad-context' => ['/wp-abilities/v1/abilities/core/get-site-info&context=wprs', $logged_in_cookie, 1],
    'rest-abilities-categories' => ['/wp-abilities/v1/categories', $logged_in_cookie, 1],
    'rest-abilities-categories-subscriber' => ['/wp-abilities/v1/categories&context=embed&per_page=1', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-categories-page' => ['/wp-abilities/v1/categories&per_page=1&page=2', $logged_in_cookie, 1],
    'rest-abilities-category' => ['/wp-abilities/v1/categories/site', $logged_in_cookie, 1],
    'rest-abilities-category-missing' => ['/wp-abilities/v1/categories/wprs-missing', $logged_in_cookie, 1],
    'rest-abilities-run-site-info' => ['/wp-abilities/v1/abilities/core/get-site-info/run', $logged_in_cookie, 1],
    'rest-abilities-run-site-info-subscriber' => ['/wp-abilities/v1/abilities/core/get-site-info/run', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-run-user-info' => ['/wp-abilities/v1/abilities/core/get-user-info/run', $logged_in_cookie, 1],
    'rest-abilities-run-user-info-subscriber' => ['/wp-abilities/v1/abilities/core/get-user-info/run&_fields=id,roles,locale,user_login', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-run-missing' => ['/wp-abilities/v1/abilities/core/wprs-missing/run', $logged_in_cookie, 1],
    'rest-icons-collections' => ['/wp/v2/icon-collections&search=wprs-missing', $logged_in_cookie, 1],
    'rest-icons-collection-item' => ['/wp/v2/icon-collections/core&context=embed', $logged_in_cookie, 1],
    'rest-icons-collection-item-missing' => ['/wp/v2/icon-collections/core&slug=wprs-missing', $logged_in_cookie, 1],
    'rest-plugins-active' => ['/wp/v2/plugins&status=active&context=edit', $logged_in_cookie, 1],
    'rest-plugins-search' => ['/wp/v2/plugins&search=wprs-no-matching-plugin', $logged_in_cookie, 1],
    'rest-plugins-missing' => ['/wp/v2/plugins/wprs-missing/main', $logged_in_cookie, 1],
    'rest-plugins-index' => ['/wp/v2/plugins/index', $logged_in_cookie, 1],
    'rest-plugins-invalid-plugin-argument' => ['/wp/v2/plugins/wprs-missing&plugin=C%3Ainvalid', $logged_in_cookie, 1],
    'rest-plugins-subscriber' => ['/wp/v2/plugins', $subscriber_cookie, $subscriber->ID],
    'rest-plugins-subscriber-item' => ['/wp/v2/plugins/wprs-missing/main', $subscriber_cookie, $subscriber->ID],
    'rest-plugins-subscriber-context-invalid' => ['/wp/v2/plugins&context=unknown', $subscriber_cookie, $subscriber->ID],
    'rest-statuses-admin' => ['/wp/v2/statuses', $logged_in_cookie, 1],
    'rest-statuses-admin-edit' => ['/wp/v2/statuses&context=edit', $logged_in_cookie, 1],
    'rest-statuses-admin-embed' => ['/wp/v2/statuses&context=embed', $logged_in_cookie, 1],
    'rest-statuses-subscriber' => ['/wp/v2/statuses', $subscriber_cookie, $subscriber->ID],
    'rest-statuses-subscriber-edit' => ['/wp/v2/statuses&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-status-admin-draft' => ['/wp/v2/statuses/draft&context=edit', $logged_in_cookie, 1],
    'rest-status-admin-trash' => ['/wp/v2/statuses/trash&context=edit&_fields=name,slug,show_in_list,_links', $logged_in_cookie, 1],
    'rest-status-admin-override' => ['/wp/v2/statuses/publish&status=pending&context=embed', $logged_in_cookie, 1],
    'rest-status-admin-internal' => ['/wp/v2/statuses/auto-draft', $logged_in_cookie, 1],
    'rest-status-subscriber-publish' => ['/wp/v2/statuses/publish&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-status-subscriber-draft' => ['/wp/v2/statuses/draft', $subscriber_cookie, $subscriber->ID],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}

$add('rest-icons-null-list-arguments', $base . '/?rest_route=/wp/v2/icons&_fields=name');
$corpus[array_key_last($corpus)] += [
    'json' => ['search' => null, 'page' => null, 'per_page' => null],
    'headers' => ['Cookie' => $logged_in_cookie],
    'wp_nonce_user' => 1,
    'wp_nonce_user_action' => 'wp_rest',
];
$add('rest-anon-posts-edit', $base . '/?rest_route=/wp/v2/posts&context=edit');
$add('rest-anon-posts-private', $base . '/?rest_route=/wp/v2/posts&status=private');
$add('rest-plugins-anonymous', $base . '/?rest_route=/wp/v2/plugins');
$add('rest-statuses-anon-edit', $base . '/?rest_route=/wp/v2/statuses&context=edit');
foreach ([
    'rest-plugins-context-update-invalid' => ['PUT', '/wprs-missing', ['context' => 'unknown'], $logged_in_cookie, 1],
    'rest-plugins-context-delete-array' => ['DELETE', '/wprs-missing', ['context' => ['view']], $subscriber_cookie, $subscriber->ID],
    'rest-plugins-context-update-null' => ['PATCH', '/wprs-missing', ['context' => null], $logged_in_cookie, 1],
    'rest-plugins-context-create-ignored' => ['POST', '', ['slug' => 'wprs-missing', 'context' => ['view']], $subscriber_cookie, $subscriber->ID],
    'rest-plugins-install-offline' => ['POST', '', ['slug' => 'wprs-missing', 'status' => 'active'], $logged_in_cookie, 1],
    'rest-plugins-install-missing-slug' => ['POST', '', ['status' => 'unknown'], $logged_in_cookie, 1],
    'rest-plugins-install-invalid-args' => ['POST', '', ['status' => ['active'], 'slug' => '.!'], $subscriber_cookie, $subscriber->ID],
    'rest-plugins-install-null-status' => ['POST', '', ['slug' => 'wprs-missing', 'status' => null], $logged_in_cookie, 1],
    'rest-plugins-update-missing' => ['PUT', '/wprs-missing/main', ['status' => 'active'], $logged_in_cookie, 1],
    'rest-plugins-update-invalid-args' => ['PATCH', '/wprs-missing', ['status' => 'network-active', 'plugin' => 'C:invalid', 'context' => 'unknown'], $logged_in_cookie, 1],
    'rest-plugins-update-index' => ['POST', '/index', ['status' => 'active'], $logged_in_cookie, 1],
    'rest-plugins-delete-index' => ['DELETE', '/index', (object) [], $logged_in_cookie, 1],
    'rest-plugins-delete-missing' => ['DELETE', '/wprs-missing', (object) [], $logged_in_cookie, 1],
    'rest-plugins-delete-invalid-plugin' => ['DELETE', '/wprs-missing', ['plugin' => ['wprs-missing']], $subscriber_cookie, $subscriber->ID],
] as $case => [$method, $path, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/plugins' . $path);
    $corpus[array_key_last($corpus)] += [
        'method' => $method,
        'json' => $body,
        'headers' => ['Cookie' => $cookie],
        'wp_nonce_user' => $user,
        'wp_nonce_user_action' => 'wp_rest',
    ];
}
foreach ([
    'rest-create-draft' => ['/wp/v2/posts', ['title' => 'REST draft & café', 'content' => 'A draft with <strong>content</strong>.'], $logged_in_cookie, 1],
    'rest-create-draft-date' => ['/wp/v2/posts', ['title' => ['raw' => 'REST dated draft'], 'content' => ['raw' => 'Stored <em>HTML</em> & text.'], 'excerpt' => 'An excerpt.', 'slug' => 'rest-created-draft', 'date' => '2024-02-29T12:34:56'], $logged_in_cookie, 1],
    'rest-create-pending' => ['/wp/v2/posts', ['title' => 'REST pending', 'status' => 'pending', 'date_gmt' => '2024-02-29T04:34:56', 'comment_status' => 'closed', 'ping_status' => 'closed'], $logged_in_cookie, 1],
    'rest-create-page' => ['/wp/v2/pages', ['title' => 'REST root page', 'content' => 'Page body.', 'slug' => 'rest-created-page', 'menu_order' => 4, 'parent' => 0], $logged_in_cookie, 1],
    'rest-create-save-filters' => ['/wp/v2/posts', ['title' => " \tTrim title\n\v", 'content' => 'Convert &#128; &#129; &#159; but keep &#160;.', 'excerpt' => '&#145;Excerpt&#146;'], $logged_in_cookie, 1],
    'rest-create-empty' => ['/wp/v2/posts', [], $logged_in_cookie, 1],
    'rest-create-subscriber' => ['/wp/v2/posts', ['title' => 'Forbidden draft'], $subscriber_cookie, $subscriber->ID],
    'rest-create-page-subscriber' => ['/wp/v2/pages', ['title' => 'Forbidden page'], $subscriber_cookie, $subscriber->ID],
] as $case => [$route, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
foreach ([
    'rest-update-draft-post' => ['/wp/v2/posts/' . $ids['draft'], 'POST', ['title' => 'An updated draft', 'content' => 'Updated <strong>body</strong>.', 'excerpt' => 'Updated excerpt.'], $logged_in_cookie, 1],
    'rest-update-draft-put' => ['/wp/v2/posts/' . $ids['draft'], 'PUT', ['title' => ['raw' => 'PUT draft'], 'status' => 'pending'], $logged_in_cookie, 1],
    'rest-update-draft-patch' => ['/wp/v2/posts/' . $ids['draft'], 'PATCH', ['comment_status' => 'closed', 'ping_status' => 'closed', 'date' => '2024-03-01T12:00:00'], $logged_in_cookie, 1],
    'rest-update-save-filters' => ['/wp/v2/posts/' . $ids['draft'], 'PATCH', ['title' => "\tSaved title \n", 'content' => '&#128; &#130; &#157; &#159;', 'excerpt' => '&#147;Excerpt&#148;'], $logged_in_cookie, 1],
    'rest-update-draft-noop' => ['/wp/v2/posts/' . $ids['draft'], 'POST', [], $logged_in_cookie, 1],
    'rest-update-draft-page' => ['/wp/v2/pages/' . $rest_draft_page, 'POST', ['title' => 'Updated draft page', 'content' => 'Updated page body.'], $logged_in_cookie, 1],
    'rest-update-subscriber' => ['/wp/v2/posts/' . $ids['draft'], 'PATCH', ['title' => 'Forbidden edit'], $subscriber_cookie, $subscriber->ID],
    'rest-update-missing' => ['/wp/v2/posts/999999999', 'PUT', ['title' => 'Missing post'], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
foreach ([
    'rest-trash-draft' => ['/wp/v2/posts/' . $ids['draft'], [], $logged_in_cookie, 1],
    'rest-trash-draft-page' => ['/wp/v2/pages/' . $rest_draft_page, [], $logged_in_cookie, 1],
    'rest-force-draft' => ['/wp/v2/posts/' . $ids['draft'] . '&force=true', [], $logged_in_cookie, 1],
    'rest-force-draft-page' => ['/wp/v2/pages/' . $rest_draft_page, ['force' => true], $logged_in_cookie, 1],
    'rest-trash-already' => ['/wp/v2/posts/' . $rest_trash_id, [], $logged_in_cookie, 1],
    'rest-force-trashed' => ['/wp/v2/posts/' . $rest_trash_id, ['force' => true], $logged_in_cookie, 1],
    'rest-delete-subscriber' => ['/wp/v2/posts/' . $ids['draft'], [], $subscriber_cookie, $subscriber->ID],
    'rest-delete-missing' => ['/wp/v2/posts/999999999', [], $logged_in_cookie, 1],
    // Published posts: deleted with their comments and term counts.
    'rest-force-published' => ['/wp/v2/posts/' . $ids['third'], ['force' => true], $logged_in_cookie, 1],
    'rest-trash-published' => ['/wp/v2/posts/' . $ids['third'], [], $logged_in_cookie, 1],
    // A sticky post is unstuck; the privacy policy page resets its option.
    'rest-force-sticky' => ['/wp/v2/posts/' . $ids['published'], ['force' => true], $logged_in_cookie, 1],
    'rest-force-privacy-page' => ['/wp/v2/pages/' . (int) get_option('wp_page_for_privacy_policy'), ['force' => true], $logged_in_cookie, 1],
] as $case => [$route, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => 'DELETE', 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// /wp-abilities/v1/abilities/<name>/run: every core ability is read-only, so
// any method but GET answers rest_ability_invalid_method before input checks.
foreach ([
    'rest-abilities-run-post' => ['POST', 'core/get-site-info', $logged_in_cookie, 1],
    'rest-abilities-run-put-user' => ['PUT', 'core/get-user-info', $logged_in_cookie, 1],
    'rest-abilities-run-patch' => ['PATCH', 'core/get-site-info', $subscriber_cookie, $subscriber->ID],
    'rest-abilities-run-delete' => ['DELETE', 'core/get-user-info', $logged_in_cookie, 1],
    'rest-abilities-run-post-missing' => ['POST', 'core/wprs-missing', $logged_in_cookie, 1],
] as $case => [$method, $ability, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp-abilities/v1/abilities/' . $ability . '/run');
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)[], 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// /wp-block-editor/v1/url-details: has_valid_params (required, wp_http_validate_url),
// then permissions; a blocked external fetch answers no_response.
foreach ([
    'rest-url-details-missing' => ['', $logged_in_cookie, 1],
    'rest-url-details-private-ip' => ['&url=' . rawurlencode('http://192.168.1.10/page'), $logged_in_cookie, 1],
    'rest-url-details-credentials' => ['&url=' . rawurlencode('https://user:pass@example.com/'), $logged_in_cookie, 1],
    'rest-url-details-bad-port' => ['&url=' . rawurlencode('https://example.com:9999/'), $logged_in_cookie, 1],
    'rest-url-details-blocked' => ['&url=' . rawurlencode('https://example.com/a-page/'), $logged_in_cookie, 1],
    'rest-url-details-subscriber' => ['&url=' . rawurlencode('https://example.com/'), $subscriber_cookie, $subscriber->ID],
] as $case => [$query, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp-block-editor/v1/url-details' . $query);
    $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// /wp/v2/block-directory/search: arguments, then install_plugins and
// activate_plugins; the wordpress.org lookup is blocked on both sides
// (plugins_api_failed, status 500).
foreach ([
    'rest-block-directory-admin' => ['&term=wprs', $logged_in_cookie, 1],
    'rest-block-directory-admin-paged' => ['&term=gallery&per_page=5&page=2', $logged_in_cookie, 1],
    'rest-block-directory-admin-missing-term' => ['', $logged_in_cookie, 1],
    'rest-block-directory-admin-empty-term' => ['&term=', $logged_in_cookie, 1],
    'rest-block-directory-admin-per-page' => ['&term=wprs&per_page=0', $logged_in_cookie, 1],
    'rest-block-directory-subscriber' => ['&term=wprs', $subscriber_cookie, $subscriber->ID],
] as $case => [$query, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/block-directory/search' . $query);
    $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
$add('rest-block-directory-anonymous', $base . '/?rest_route=/wp/v2/block-directory/search&term=wprs');
// /wp/v2/pattern-directory/patterns: edit_posts permission, then blocked
// wordpress.org lookup (http_request_not_executed, status 500).
foreach ([
    'rest-pattern-directory-admin' => ['', $logged_in_cookie, 1],
    'rest-pattern-directory-admin-search' => ['&search=hero&per_page=10&page=2&category=3', $logged_in_cookie, 1],
    'rest-pattern-directory-subscriber' => ['', $subscriber_cookie, $subscriber->ID],
] as $case => [$query, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/pattern-directory/patterns' . $query);
    $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// Use distinct search keys to cover persisted errors and successful pattern objects.
$pattern_cache_entries = [
    'cached-error' => new WP_Error('fixture_pattern_error', 'Previously cached lookup error.'),
    'cached-pattern' => [(object) [
        'id' => 37,
        'title' => (object) ['rendered' => '<b>Cached Pattern</b>'],
        'pattern_content' => '<p>A cached paragraph.</p>',
        'category_slugs' => ['Block Theme'],
        'meta' => (object) [
            'wpop_keywords' => 'header, archive',
            'wpop_description' => 'Saved on the site',
            'wpop_viewport_width' => 720,
            'wpop_block_types' => ['core/paragraph'],
        ],
    ]],
];
foreach ($pattern_cache_entries as $search => $cached_value) {
    $query = [
        'page' => 1, 'per_page' => 100, 'order' => 'desc', 'orderby' => 'date', 'search' => $search,
        'locale' => get_user_locale(1), 'wp-version' => wp_get_wp_version(),
    ];
    set_site_transient('wp_remote_block_patterns_' . md5(serialize($query)), $cached_value);
    $add('rest-pattern-directory-' . $search, $base . '/?rest_route=/wp/v2/pattern-directory/patterns&search=' . $search);
    $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $logged_in_cookie], 'wp_nonce_user' => 1, 'wp_nonce_user_action' => 'wp_rest'];
}
$add('rest-pattern-directory-anonymous', $base . '/?rest_route=/wp/v2/pattern-directory/patterns');
$add('rest-url-details-anonymous', $base . '/?rest_route=/wp-block-editor/v1/url-details&url=' . rawurlencode('https://example.com/'));
$add('rest-anon-bad-nonce', $base . '/?rest_route=/wp/v2/posts/' . $ids['published']);
$corpus[array_key_last($corpus)]['headers'] = ['X-WP-Nonce' => 'deadbeef00'];
$add('rest-anon-nonce', $base . '/?rest_route=/wp/v2/posts/' . $ids['published']);
$corpus[array_key_last($corpus)]['wp_nonce'] = 'wp_rest';
$fixture_comments = get_comments(['post_id' => $ids['published'], 'meta_key' => 'wprs_fixture', 'number' => 0, 'status' => 'all', 'orderby' => 'comment_ID', 'order' => 'ASC']);
$add('rest-comment', $base . '/?rest_route=/wp/v2/comments/' . $fixture_comments[0]->comment_ID);
$add('rest-comment-reply', $base . '/?rest_route=/wp/v2/comments/' . $fixture_comments[1]->comment_ID);
$add('rest-comment-held', $base . '/?rest_route=/wp/v2/comments/' . $fixture_comments[4]->comment_ID);
$add('rest-comment-missing', $base . '/?rest_route=/wp/v2/comments/999999999');
$add('rest-tag', $base . '/?rest_route=/wp/v2/tags/' . (int)$tag['term_id']);
$add('rest-tag-missing', $base . '/?rest_route=/wp/v2/tags/999999999');
$add('rest-page-missing', $base . '/?rest_route=/wp/v2/pages/' . $ids['published']);
$add('login', $base . '/wp-login.php');
$add('login-lostpassword', $base . '/wp-login.php?action=lostpassword');
$add('login-lostpassword-invalidkey', $base . '/wp-login.php?action=lostpassword&error=invalidkey&redirect_to=%2Fwp-admin%2F');
$add('login-lostpassword-post-empty', $base . '/wp-login.php?action=lostpassword');
$corpus[array_key_last($corpus)]['method'] = 'POST';
$corpus[array_key_last($corpus)]['form'] = ['user_login' => '', 'redirect_to' => ''];
$add('login-lostpassword-post-unknown', $base . '/wp-login.php?action=lostpassword');
$corpus[array_key_last($corpus)]['method'] = 'POST';
$corpus[array_key_last($corpus)]['form'] = ['user_login' => ' wprs_missing_"x" ', 'redirect_to' => '/after'];
$add('login-lostpassword-post-unknown-email', $base . '/wp-login.php?action=lostpassword');
$corpus[array_key_last($corpus)]['method'] = 'POST';
$corpus[array_key_last($corpus)]['form'] = ['user_login' => 'nobody-here@example.test', 'redirect_to' => ''];
$add('login-lostpassword-post-at-start', $base . '/wp-login.php?action=lostpassword');
$corpus[array_key_last($corpus)]['method'] = 'POST';
$corpus[array_key_last($corpus)]['form'] = ['user_login' => '@wprs', 'redirect_to' => ''];
$add('login-lostpassword-post-error', $base . '/wp-login.php?action=lostpassword&error=expiredkey');
$corpus[array_key_last($corpus)]['method'] = 'POST';
$corpus[array_key_last($corpus)]['form'] = ['user_login' => ''];
$add('login-register-disabled', $base . '/wp-login.php?action=register');
$add('login-registration-disabled', $base . '/wp-login.php?registration=disabled');
$add('login-logout-no-nonce', $base . '/wp-login.php?action=logout');
$add('login-logout-bad-nonce', $base . '/wp-login.php?action=logout&_wpnonce=0123456789&redirect_to=%2Fwp-admin%2F');
$add('login-logout-valid-nonce', $base . '/wp-login.php?action=logout');
$corpus[array_key_last($corpus)]['query_nonce'] = 'log-out';
$add('login-logout-valid-nonce-redirect', $base . '/wp-login.php?action=logout&redirect_to=' . rawurlencode($base . '/?p=5'));
$corpus[array_key_last($corpus)]['query_nonce'] = 'log-out';
$add('login-loggedout', $base . '/wp-login.php?loggedout=true');
$add('login-interim', $base . '/wp-login.php?interim-login=1');
$add('login-checkemail-confirm', $base . '/wp-login.php?checkemail=confirm');
$add('login-checkemail-registered', $base . '/wp-login.php?checkemail=registered');
$add('login-redirect-to', $base . '/wp-login.php?redirect_to=http%3A%2F%2F127.0.0.1%3A8081%2Fwp-admin%2Fedit.php%3Fa%3D1%26b%3D%22x%22');
$add('login-unknown-action', $base . '/wp-login.php?action=wprs-unknown&user_id=7');
$add('admin-anonymous', $base . '/wp-admin/');
$add('xmlrpc-get', $base . '/xmlrpc.php');
$add('xmlrpc-rsd', $base . '/xmlrpc.php?rsd');
$add('xmlrpc-get-query', $base . '/xmlrpc.php?foo=bar');
$add('ajax-anonymous', $base . '/wp-admin/admin-ajax.php?action=wprs-missing');
$add('ajax-no-action', $base . '/wp-admin/admin-ajax.php');
$add('ajax-empty-action', $base . '/wp-admin/admin-ajax.php?action=');
// wp_ajax_rest_nonce() for the fixed administrator session (auth cookie).
$add('ajax-rest-nonce', $base . '/wp-admin/admin-ajax.php?action=rest-nonce');
$corpus[array_key_last($corpus)]['headers'] = ['Cookie' => AUTH_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie(1, 2000000000, 'auth', $session_token))];
// HEAD runs as GET without a body (template-loader.php exit_on_http_head).
$add('head-home', $base . '/');
$corpus[array_key_last($corpus)]['method'] = 'HEAD';
// REST index, namespace indexes and the search route.
foreach ([
    'rest-index' => '/',
    'rest-index-fields' => '/&_fields=name,description,namespaces,site_logo,site_icon_url',
    'rest-index-routes-field' => '/&_fields=routes./wp/v2/posts,_links',
    'rest-namespace-wp' => '/wp/v2',
    'rest-namespace-oembed' => '/oembed/1.0',
    'rest-namespace-site-health' => '/wp-site-health/v1',
    'rest-namespace-block-editor' => '/wp-block-editor/v1',
    'rest-namespace-abilities' => '/wp-abilities/v1',
    'rest-abilities-run-site-info-anonymous' => '/wp-abilities/v1/abilities/core/get-site-info/run',
    'rest-abilities-run-user-info-anonymous' => '/wp-abilities/v1/abilities/core/get-user-info/run',
    'rest-namespace-param' => '/wp/v2&namespace=oembed/1.0',
    'rest-namespace-invalid' => '/wp/v2&namespace=wprs-missing',
    'rest-namespace-unknown' => '/wprs/v9',
    'rest-search' => '/wp/v2/search',
    'rest-search-term' => '/wp/v2/search&search=wprs',
    'rest-search-paged' => '/wp/v2/search&per_page=2&page=2',
    'rest-search-page-past' => '/wp/v2/search&page=99',
    'rest-search-zero' => '/wp/v2/search&search=0&per_page=3',
    'rest-search-include' => '/wp/v2/search&include=' . $ids['published'] . ',' . $ids['page'] . '&_fields=id,title,subtype',
    'rest-search-exclude' => '/wp/v2/search&search=harness&exclude=' . $ids['published'],
    'rest-search-embed' => '/wp/v2/search&search=wprs-page&_embed',
    'rest-search-type-invalid' => '/wp/v2/search&type=wprs',
    'rest-search-per-page-invalid' => '/wp/v2/search&per_page=101',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Posts and pages collection parameters.
foreach ([
    'rest-posts-slug' => '/wp/v2/posts&slug=wprs-second,WPRS%20Third&per_page=1&_fields=id,slug',
    'rest-posts-include-slugs' => '/wp/v2/posts&slug=wprs-third,wprs-second&orderby=include_slugs&_fields=id,slug',
    'rest-posts-orderby-include-list' => '/wp/v2/posts&include=' . $ids['published'] . ',' . $ids['second'] . ',' . $ids['third'] . '&orderby=include&_fields=id',
    'rest-posts-include-paged' => '/wp/v2/posts&include=' . $ids['published'] . ',' . $ids['second'] . ',' . $ids['third'] . '&per_page=1&_fields=id',
    'rest-posts-offset' => '/wp/v2/posts&offset=2&page=2&per_page=2&_fields=id',
    'rest-posts-offset-past' => '/wp/v2/posts&offset=50&_fields=id',
    'rest-posts-offset-invalid' => '/wp/v2/posts&offset=x',
    'rest-posts-sticky' => '/wp/v2/posts&sticky=true&_fields=id',
    'rest-posts-not-sticky' => '/wp/v2/posts&sticky=false&per_page=1&_fields=id',
    'rest-posts-sticky-include' => '/wp/v2/posts&include=' . $ids['second'] . '&sticky=true&_fields=id',
    'rest-posts-sticky-invalid' => '/wp/v2/posts&sticky=maybe',
    'rest-posts-ignore-sticky-false' => '/wp/v2/posts&ignore_sticky=false&page=2&per_page=2&_fields=id',
    'rest-posts-categories' => '/wp/v2/posts&categories=' . (int)$category['term_id'] . '&_fields=id',
    'rest-posts-categories-exclude' => '/wp/v2/posts&categories_exclude=' . (int)$category['term_id'] . '&_fields=id',
    'rest-posts-tags-and-categories' => '/wp/v2/posts&tags=' . (int)$tag['term_id'] . '&categories=1&tax_relation=AND&_fields=id',
    'rest-posts-tags-exclude' => '/wp/v2/posts&tags_exclude=' . (int)$tag['term_id'] . '&categories=' . (int)$category['term_id'] . '&_fields=id',
    'rest-posts-tax-relation-invalid' => '/wp/v2/posts&tax_relation=XOR',
    'rest-posts-search-trimmed' => '/wp/v2/posts&search=%20Harness%20&per_page=1&_fields=id',
    'rest-pages-parent' => '/wp/v2/pages&parent=0,' . $ids['page'] . '&orderby=parent&_fields=id',
    'rest-pages-parent-exclude-menu-order' => '/wp/v2/pages&parent_exclude=' . $ids['page'] . '&menu_order=0&_fields=id',
    'rest-pages-slug' => '/wp/v2/pages&slug=wprs-page',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// `_fields` combined with `_embed`.
foreach ([
    'rest-embed-fields-id' => '/wp/v2/posts/' . $ids['published'] . '&_fields=id&_embed',
    'rest-embed-fields-embedded' => '/wp/v2/posts/' . $ids['published'] . '&_fields=id,_embedded&_embed',
    'rest-embed-fields-links' => '/wp/v2/posts/' . $ids['published'] . '&_fields=id,_links&_embed',
    'rest-embed-fields-nested' => '/wp/v2/posts/' . $ids['published'] . '&_fields=id,_embedded.author&_embed=author',
    'rest-embed-fields-collection' => '/wp/v2/posts&_fields=id,_links,_embedded&_embed=author&per_page=2',
    'rest-embed-fields-collection-no-links' => '/wp/v2/posts&_fields=id,_embedded&_embed&per_page=2',
    'rest-embed-fields-index' => '/&_fields=name&_embed',
    'rest-embed-fields-comments' => '/wp/v2/comments&_fields=id,_links&_embed=up&per_page=3',
    'rest-embed-fields-search' => '/wp/v2/search&_fields=id,_links&_embed&search=wprs',
    'rest-embed-fields-category' => '/wp/v2/categories/' . (int)$category['term_id'] . '&_fields=name,_embedded&_embed',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Categories and tags collection parameters.
$cat_id = (int)$category['term_id'];
$tag_id = (int)$tag['term_id'];
foreach ([
    'rest-categories-search' => '/wp/v2/categories&search=harn',
    'rest-categories-search-miss' => '/wp/v2/categories&search=zzz',
    'rest-categories-include-order' => '/wp/v2/categories&include=' . $cat_id . ',1&orderby=include',
    'rest-categories-include-desc' => '/wp/v2/categories&include=' . $cat_id . ',1&orderby=include&order=desc&_fields=id',
    'rest-categories-exclude' => '/wp/v2/categories&exclude=1&_fields=id',
    'rest-categories-orderby-id' => '/wp/v2/categories&orderby=id&order=desc&_fields=id',
    'rest-categories-orderby-count' => '/wp/v2/categories&orderby=count&_fields=id',
    'rest-categories-orderby-slug' => '/wp/v2/categories&orderby=slug&_fields=id',
    'rest-categories-orderby-description' => '/wp/v2/categories&orderby=description&_fields=id',
    'rest-categories-hide-empty' => '/wp/v2/categories&hide_empty=true&_fields=id',
    'rest-categories-parent-top' => '/wp/v2/categories&parent=0&_fields=id',
    'rest-categories-parent-leaf' => '/wp/v2/categories&parent=1&_fields=id',
    'rest-categories-include-slugs' => '/wp/v2/categories&slug=wprs-category,uncategorized&orderby=include_slugs&_fields=id,slug',
    'rest-categories-slug-sanitized' => '/wp/v2/categories&slug=Wprs%20Category&_fields=id',
    'rest-categories-search-paged' => '/wp/v2/categories&per_page=1&search=a',
    'rest-categories-post-ordered' => '/wp/v2/categories&post=' . $ids['published'] . '&orderby=id&order=desc&_fields=id',
    'rest-categories-hide-empty-invalid' => '/wp/v2/categories&hide_empty=maybe',
    'rest-categories-orderby-invalid' => '/wp/v2/categories&orderby=bogus',
    'rest-tags-offset' => '/wp/v2/tags&offset=1',
    'rest-tags-hide-empty' => '/wp/v2/tags&offset=0&hide_empty=1',
    'rest-tags-search-desc' => '/wp/v2/tags&search=tag&order=desc',
    'rest-tags-include-missing' => '/wp/v2/tags&include=999999999',
    'rest-namespace-fields' => '/wp/v2&_fields=namespace',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Settings and the index for logged-in users.
$add('rest-settings-anonymous', $base . '/?rest_route=/wp/v2/settings');
foreach ([
    'rest-admin-settings' => ['/wp/v2/settings', $logged_in_cookie, 1],
    'rest-admin-settings-fields' => ['/wp/v2/settings&_fields=title,language,use_smilies', $logged_in_cookie, 1],
    'rest-subscriber-settings' => ['/wp/v2/settings', $subscriber_cookie, $subscriber->ID],
    'rest-admin-index' => ['/', $logged_in_cookie, 1],
    'rest-admin-index-links' => ['/&_fields=name,_links', $logged_in_cookie, 1],
    'rest-subscriber-index' => ['/', $subscriber_cookie, $subscriber->ID],
    'rest-admin-namespace' => ['/wp/v2', $logged_in_cookie, 1],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Media (the capability fixture attachments; att-self has a parent cycle on
// which PHP exhausts its memory, so collections exclude it).
$att_self = $cap_ids['att-self'];
foreach ([
    'rest-media' => '/wp/v2/media&exclude=' . $att_self,
    'rest-media-unattached' => '/wp/v2/media/' . $cap_ids['att-unattached'],
    'rest-media-missing-parent' => '/wp/v2/media/' . $cap_ids['att-missing-parent'],
    'rest-media-private-parent' => '/wp/v2/media/' . $cap_ids['att-private-parent'],
    'rest-media-private' => '/wp/v2/media/' . $cap_ids['att-private'],
    'rest-media-missing' => '/wp/v2/media/999999999',
    'rest-media-not-attachment' => '/wp/v2/media/' . $ids['published'],
    'rest-media-status-private' => '/wp/v2/media&status=private',
    'rest-media-parent-zero' => '/wp/v2/media&parent=0&exclude=' . $att_self,
    'rest-media-embed-context' => '/wp/v2/media&exclude=' . $att_self . '&context=embed',
    'rest-media-paged' => '/wp/v2/media&exclude=' . $att_self . '&per_page=1&page=2',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
foreach ([
    'rest-admin-media' => ['/wp/v2/media', $logged_in_cookie, 1],
    'rest-admin-media-private-trash' => ['/wp/v2/media&status=private,trash', $logged_in_cookie, 1],
    'rest-admin-media-self' => ['/wp/v2/media/' . $att_self, $logged_in_cookie, 1],
    'rest-admin-media-private-parent' => ['/wp/v2/media/' . $cap_ids['att-private-parent'], $logged_in_cookie, 1],
    'rest-subscriber-media-status-private' => ['/wp/v2/media&status=private', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-media' => ['/wp/v2/media&exclude=' . $att_self, $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-media-private-parent' => ['/wp/v2/media/' . $cap_ids['att-private-parent'], $subscriber_cookie, $subscriber->ID],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Users collection parameters (logged out).
foreach ([
    'rest-users-search' => '/wp/v2/users&search=wprs',
    'rest-users-search-id' => '/wp/v2/users&search=1',
    'rest-users-search-miss' => '/wp/v2/users&search=zzz',
    'rest-users-include-order' => '/wp/v2/users&include=1,2&orderby=include',
    'rest-users-exclude' => '/wp/v2/users&exclude=1',
    'rest-users-orderby-id' => '/wp/v2/users&orderby=id&order=desc&_fields=id',
    'rest-users-orderby-slug' => '/wp/v2/users&orderby=slug&_fields=id',
    'rest-users-orderby-url' => '/wp/v2/users&orderby=url&_fields=id',
    'rest-users-orderby-include-empty' => '/wp/v2/users&orderby=include&_fields=id',
    'rest-users-orderby-email' => '/wp/v2/users&orderby=email',
    'rest-users-orderby-registered' => '/wp/v2/users&orderby=registered_date',
    'rest-users-roles' => '/wp/v2/users&roles=administrator',
    'rest-users-capabilities' => '/wp/v2/users&capabilities=edit_posts',
    'rest-users-who-authors' => '/wp/v2/users&who=authors',
    'rest-users-slug' => '/wp/v2/users&slug=wprs_admin,admin&_fields=id,slug',
    'rest-users-include-slugs' => '/wp/v2/users&slug=admin&orderby=include_slugs&_fields=id',
    'rest-users-include-slugs-empty' => '/wp/v2/users&orderby=include_slugs&_fields=id',
    'rest-users-offset' => '/wp/v2/users&offset=1&per_page=1',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Comments collection parameters (logged out).
$fc = array_map(static fn($c) => (int)$c->comment_ID, $fixture_comments);
foreach ([
    'rest-comments-search' => '/wp/v2/comments&search=reader',
    'rest-comments-search-content' => '/wp/v2/comments&search=Comment%201',
    'rest-comments-order-asc' => '/wp/v2/comments&order=asc&_fields=id',
    'rest-comments-orderby-id' => '/wp/v2/comments&orderby=id&_fields=id',
    'rest-comments-orderby-date' => '/wp/v2/comments&orderby=date&order=asc&_fields=id',
    'rest-comments-orderby-post' => '/wp/v2/comments&orderby=post&_fields=id',
    'rest-comments-orderby-parent' => '/wp/v2/comments&orderby=parent&order=asc&_fields=id',
    'rest-comments-orderby-type' => '/wp/v2/comments&orderby=type&_fields=id',
    'rest-comments-orderby-include' => '/wp/v2/comments&include=' . $fc[0] . ',' . $fc[2] . ',' . $fc[1] . '&orderby=include&_fields=id',
    'rest-comments-exclude' => '/wp/v2/comments&exclude=' . $fc[0] . '&_fields=id',
    'rest-comments-parent' => '/wp/v2/comments&parent=0&_fields=id',
    'rest-comments-parent-exclude' => '/wp/v2/comments&parent_exclude=0&_fields=id',
    'rest-comments-offset' => '/wp/v2/comments&offset=1&per_page=2&_fields=id',
    'rest-comments-author-forbidden' => '/wp/v2/comments&author=1',
    'rest-comments-status-forbidden' => '/wp/v2/comments&status=hold',
    'rest-comments-defaults-explicit' => '/wp/v2/comments&status=approve&type=comment&_fields=id',
    'rest-comments-params-forbidden' => '/wp/v2/comments&type=pingback&author_exclude=2',
    'rest-comments-status-key' => '/wp/v2/comments&status=Approve&_fields=id',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Menu locations and block pattern categories.
foreach (['rest-menu-locations-anonymous' => '/wp/v2/menu-locations', 'rest-menu-location-anonymous' => '/wp/v2/menu-locations/primary', 'rest-pattern-categories-anonymous' => '/wp/v2/block-patterns/categories'] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
foreach ([
    'rest-admin-menu-locations' => ['/wp/v2/menu-locations', $logged_in_cookie, 1],
    'rest-admin-menu-location-missing' => ['/wp/v2/menu-locations/primary', $logged_in_cookie, 1],
    'rest-admin-pattern-categories' => ['/wp/v2/block-patterns/categories', $logged_in_cookie, 1],
    'rest-admin-pattern-categories-fields' => ['/wp/v2/block-patterns/categories&_fields=name', $logged_in_cookie, 1],
    'rest-subscriber-menu-locations' => ['/wp/v2/menu-locations', $subscriber_cookie, $subscriber->ID],
    'rest-subscriber-pattern-categories' => ['/wp/v2/block-patterns/categories', $subscriber_cookie, $subscriber->ID],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Date filters (WP_Date_Query through WP_Query and WP_Comment_Query).
foreach ([
    'rest-posts-before' => '/wp/v2/posts&before=2024-03-01T00:00:00&_fields=id,date',
    'rest-posts-before-early' => '/wp/v2/posts&before=2024-02-29T12:34:56&_fields=id',
    'rest-posts-after' => '/wp/v2/posts&after=2024-02-29T12:00:00&_fields=id',
    'rest-posts-after-none' => '/wp/v2/posts&after=2025-01-01%2000:00:00&_fields=id',
    'rest-posts-before-utc' => '/wp/v2/posts&before=2024-02-29T04:34:57Z&_fields=id',
    'rest-posts-after-offset' => '/wp/v2/posts&after=2024-02-29T06:00:00.5%2B02:00&_fields=id',
    'rest-posts-after-overflow' => '/wp/v2/posts&after=2024-02-30T24:00:00&_fields=id',
    'rest-posts-between' => '/wp/v2/posts&after=2024-01-01T00:00:00&before=2024-12-31T23:59:59&per_page=2&_fields=id',
    'rest-posts-modified-after' => '/wp/v2/posts&modified_after=2000-01-01T00:00:00&_fields=id',
    'rest-posts-modified-before' => '/wp/v2/posts&modified_before=2000-01-01T00:00:00&_fields=id',
    'rest-posts-before-invalid' => '/wp/v2/posts&before=2024-13-01T00:00:00',
    'rest-posts-before-shape' => '/wp/v2/posts&before=yesterday',
    'rest-posts-after-lowercase-z' => '/wp/v2/posts&after=2024-01-01T00:00:00z',
    'rest-posts-dates-invalid' => '/wp/v2/posts&after=2024-01-01&modified_before=2024-01-01T25:00:00',
    'rest-pages-after' => '/wp/v2/pages&after=2020-01-01T00:00:00&_fields=id',
    'rest-pages-before' => '/wp/v2/pages&before=2020-01-01T00:00:00&_fields=id',
    'rest-media-before' => '/wp/v2/media&before=2100-01-01T00:00:00&exclude=' . $att_self . '&_fields=id',
    'rest-media-modified-after' => '/wp/v2/media&modified_after=2100-01-01T00:00:00&_fields=id',
    'rest-comments-before' => '/wp/v2/comments&before=2024-03-01T12:00:00&_fields=id',
    'rest-comments-after' => '/wp/v2/comments&after=2024-03-01T11:59:59&_fields=id',
    'rest-comments-between' => '/wp/v2/comments&after=2024-01-01T00:00:00%2B08:00&before=2024-03-01T04:00:01Z&_fields=id',
    'rest-comments-before-invalid' => '/wp/v2/comments&before=2024-03-01',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}

// REST post writes beyond drafts: publishing, scheduling, private posts,
// sticky, terms, slugs, authors and status transitions, by role.
$role_cookie = static function (string $role, string $token): array {
    $user = get_user_by('login', 'wprs_' . $role);
    return [LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token)), $user->ID];
};
[$editor_cookie, $editor_id] = $role_cookie('editor', 'wprs-harness-front-editor-token-00000000');
[$author_cookie, $author_id] = $role_cookie('author', 'wprs-harness-front-author-token-00000000');
[$contributor_cookie, $contributor_id] = $role_cookie('contributor', $hidden_token);
$cat_term = (int)$category['term_id'];
$tag_term = (int)$tag['term_id'];
foreach ([
    'rest-publish-create' => ['/wp/v2/posts', 'POST', ['title' => 'REST published', 'content' => 'Published <em>body</em>.', 'status' => 'publish', 'categories' => [$cat_term], 'tags' => [$tag_term], 'sticky' => true], $logged_in_cookie, 1],
    'rest-publish-create-default-category' => ['/wp/v2/posts', 'POST', ['title' => 'REST default category', 'status' => 'publish'], $logged_in_cookie, 1],
    'rest-publish-create-slug-collision' => ['/wp/v2/posts', 'POST', ['title' => 'WPRS Second', 'status' => 'publish'], $logged_in_cookie, 1],
    'rest-publish-create-explicit-slug' => ['/wp/v2/posts', 'POST', ['title' => 'Explicit slug', 'slug' => 'wprs-third', 'status' => 'publish'], $logged_in_cookie, 1],
    'rest-publish-create-draft-slug-collision' => ['/wp/v2/posts', 'POST', ['title' => 'Draft slug', 'slug' => 'wprs-third'], $logged_in_cookie, 1],
    'rest-publish-create-future' => ['/wp/v2/posts', 'POST', ['title' => 'REST scheduled', 'status' => 'publish', 'date' => '2099-06-01T10:00:00'], $logged_in_cookie, 1],
    'rest-publish-create-future-past' => ['/wp/v2/posts', 'POST', ['title' => 'REST past future', 'status' => 'future', 'date_gmt' => '2020-01-01T00:00:00'], $logged_in_cookie, 1],
    'rest-publish-create-private-password' => ['/wp/v2/posts', 'POST', ['title' => 'REST private', 'status' => 'private', 'password' => 'secret'], $logged_in_cookie, 1],
    'rest-publish-create-password' => ['/wp/v2/posts', 'POST', ['title' => 'REST protected', 'status' => 'publish', 'password' => 'secret', 'comment_status' => 'closed'], $logged_in_cookie, 1],
    'rest-publish-create-sticky-password' => ['/wp/v2/posts', 'POST', ['title' => 'Sticky secret', 'sticky' => true, 'password' => 'secret'], $logged_in_cookie, 1],
    'rest-publish-create-empty-categories' => ['/wp/v2/posts', 'POST', ['title' => 'No categories', 'status' => 'publish', 'categories' => []], $logged_in_cookie, 1],
    'rest-publish-create-missing-term' => ['/wp/v2/posts', 'POST', ['title' => 'Missing term', 'status' => 'publish', 'tags' => [999999]], $logged_in_cookie, 1],
    'rest-publish-create-other-author' => ['/wp/v2/posts', 'POST', ['title' => 'For the editor', 'status' => 'publish', 'author' => $editor_id], $logged_in_cookie, 1],
    'rest-publish-create-invalid-author' => ['/wp/v2/posts', 'POST', ['title' => 'Nobody', 'author' => 999999], $logged_in_cookie, 1],
    'rest-publish-create-page' => ['/wp/v2/pages', 'POST', ['title' => 'REST published page', 'status' => 'publish', 'parent' => $ids['page'], 'menu_order' => 2], $logged_in_cookie, 1],
    'rest-publish-create-page-numeric' => ['/wp/v2/pages', 'POST', ['title' => '2024', 'status' => 'publish'], $logged_in_cookie, 1],
    'rest-publish-create-page-invalid-parent' => ['/wp/v2/pages', 'POST', ['title' => 'Orphan', 'parent' => 999999], $logged_in_cookie, 1],
    'rest-publish-editor-create' => ['/wp/v2/posts', 'POST', ['title' => 'Editor published', 'content' => 'Editor body.', 'status' => 'publish', 'categories' => [$cat_term], 'sticky' => true], $editor_cookie, $editor_id],
    'rest-publish-editor-other-author' => ['/wp/v2/posts', 'POST', ['title' => 'Editor as admin', 'status' => 'draft', 'author' => 1], $editor_cookie, $editor_id],
    'rest-publish-author-sticky' => ['/wp/v2/posts', 'POST', ['title' => 'Author sticky', 'status' => 'publish', 'sticky' => true], $author_cookie, $author_id],
    'rest-publish-author-other-author' => ['/wp/v2/posts', 'POST', ['title' => 'Author as admin', 'author' => 1], $author_cookie, $author_id],
    'rest-publish-contributor-publish' => ['/wp/v2/posts', 'POST', ['title' => 'Contributor publish', 'status' => 'publish'], $contributor_cookie, $contributor_id],
    'rest-publish-contributor-private' => ['/wp/v2/posts', 'POST', ['title' => 'Contributor private', 'status' => 'private'], $contributor_cookie, $contributor_id],
    'rest-publish-contributor-page' => ['/wp/v2/pages', 'POST', ['title' => 'Contributor page', 'status' => 'publish'], $contributor_cookie, $contributor_id],
    'rest-publish-update-draft' => ['/wp/v2/posts/' . $ids['draft'], 'POST', ['status' => 'publish'], $logged_in_cookie, 1],
    'rest-publish-update-draft-dated' => ['/wp/v2/posts/' . $ids['draft'], 'PATCH', ['status' => 'publish', 'date' => '2024-03-02T08:00:00', 'tags' => [$tag_term]], $logged_in_cookie, 1],
    'rest-publish-update-title' => ['/wp/v2/posts/' . $ids['second'], 'POST', ['title' => 'Edited second', 'content' => 'Edited <strong>content</strong>.'], $logged_in_cookie, 1],
    'rest-publish-update-slug' => ['/wp/v2/posts/' . $ids['second'], 'PUT', ['slug' => 'wprs-second-renamed'], $logged_in_cookie, 1],
    'rest-publish-update-date' => ['/wp/v2/posts/' . $ids['third'], 'PATCH', ['date' => '2024-03-05T10:00:00'], $logged_in_cookie, 1],
    'rest-publish-update-unstick' => ['/wp/v2/posts/' . $ids['published'], 'POST', ['sticky' => false], $logged_in_cookie, 1],
    'rest-publish-update-stick' => ['/wp/v2/posts/' . $ids['third'], 'POST', ['sticky' => true], $logged_in_cookie, 1],
    'rest-publish-update-sticky-password' => ['/wp/v2/posts/' . $ids['password'], 'POST', ['sticky' => true], $logged_in_cookie, 1],
    'rest-publish-update-password-sticky' => ['/wp/v2/posts/' . $ids['published'], 'POST', ['password' => 'secret'], $logged_in_cookie, 1],
    'rest-publish-update-terms' => ['/wp/v2/posts/' . $ids['published'], 'POST', ['categories' => [1, $cat_term], 'tags' => []], $logged_in_cookie, 1],
    'rest-publish-update-unpublish' => ['/wp/v2/posts/' . $ids['second'], 'POST', ['status' => 'draft'], $logged_in_cookie, 1],
    'rest-publish-update-private' => ['/wp/v2/posts/' . $ids['third'], 'POST', ['status' => 'private'], $logged_in_cookie, 1],
    'rest-publish-update-reschedule' => ['/wp/v2/posts/' . $ids['future'], 'POST', ['date' => '2099-02-01T12:00:00'], $logged_in_cookie, 1],
    'rest-publish-update-future-publish' => ['/wp/v2/posts/' . $ids['future'], 'POST', ['status' => 'publish', 'date' => '2024-01-01T00:00:00'], $logged_in_cookie, 1],
    'rest-publish-update-page' => ['/wp/v2/pages/' . $rest_draft_page, 'POST', ['status' => 'publish', 'title' => 'Published draft page'], $logged_in_cookie, 1],
    'rest-publish-update-page-same-status' => ['/wp/v2/pages/' . $ids['page'], 'PATCH', ['status' => 'publish', 'menu_order' => 3], $logged_in_cookie, 1],
    'rest-publish-editor-update-other' => ['/wp/v2/posts/' . $ids['second'], 'POST', ['title' => 'Editor edit'], $editor_cookie, $editor_id],
    'rest-publish-author-update-others' => ['/wp/v2/posts/' . $ids['second'], 'POST', ['title' => 'Author edit'], $author_cookie, $author_id],
    'rest-publish-author-unstick' => ['/wp/v2/posts/' . $ids['published'], 'POST', ['sticky' => false], $author_cookie, $author_id],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// REST category and tag writes: create, update and force-delete, by role.
foreach ([
    'rest-term-create-category' => ['/wp/v2/categories', 'POST', ['name' => 'REST <b>category</b> & more', 'description' => 'A <em>described</em> <script>x</script> term.'], $logged_in_cookie, 1],
    'rest-term-create-child-category' => ['/wp/v2/categories', 'POST', ['name' => 'Child category', 'slug' => 'Child Slug', 'parent' => $cat_term], $logged_in_cookie, 1],
    'rest-term-create-category-exists' => ['/wp/v2/categories', 'POST', ['name' => 'Harness category'], $logged_in_cookie, 1],
    'rest-term-create-category-slug-taken' => ['/wp/v2/categories', 'POST', ['name' => 'Another', 'slug' => 'wprs-tag'], $logged_in_cookie, 1],
    'rest-term-create-category-bad-parent' => ['/wp/v2/categories', 'POST', ['name' => 'Bad parent', 'parent' => 999999], $logged_in_cookie, 1],
    'rest-term-create-category-missing-name' => ['/wp/v2/categories', 'POST', ['description' => 'No name'], $logged_in_cookie, 1],
    'rest-term-create-category-blank-name' => ['/wp/v2/categories', 'POST', ['name' => '   '], $logged_in_cookie, 1],
    'rest-term-create-tag' => ['/wp/v2/tags', 'POST', ['name' => 'REST tag'], $logged_in_cookie, 1],
    'rest-term-create-tag-exists' => ['/wp/v2/tags', 'POST', ['name' => 'harness TAG'], $logged_in_cookie, 1],
    'rest-term-create-tag-parent' => ['/wp/v2/tags', 'POST', ['name' => 'Tag parent', 'parent' => 1], $logged_in_cookie, 1],
    'rest-term-author-create-tag' => ['/wp/v2/tags', 'POST', ['name' => 'Author tag'], $author_cookie, $author_id],
    'rest-term-author-create-category' => ['/wp/v2/categories', 'POST', ['name' => 'Author category'], $author_cookie, $author_id],
    'rest-term-editor-create-category' => ['/wp/v2/categories', 'POST', ['name' => 'Editor category'], $editor_cookie, $editor_id],
    'rest-term-subscriber-create-tag' => ['/wp/v2/tags', 'POST', ['name' => 'Subscriber tag'], $subscriber_cookie, $subscriber->ID],
    'rest-term-update-category' => ['/wp/v2/categories/' . $cat_term, 'POST', ['name' => 'Renamed category', 'description' => 'New description.'], $logged_in_cookie, 1],
    'rest-term-update-category-slug' => ['/wp/v2/categories/' . $cat_term, 'PATCH', ['slug' => 'renamed-category'], $logged_in_cookie, 1],
    'rest-term-update-category-parent' => ['/wp/v2/categories/' . $cat_term, 'PUT', ['parent' => 1], $logged_in_cookie, 1],
    'rest-term-update-category-duplicate-slug' => ['/wp/v2/categories/' . $cat_term, 'POST', ['slug' => 'uncategorized'], $logged_in_cookie, 1],
    'rest-term-update-tag-noop' => ['/wp/v2/tags/' . $tag_term, 'POST', [], $logged_in_cookie, 1],
    'rest-term-update-tag' => ['/wp/v2/tags/' . $tag_term, 'POST', ['name' => 'Renamed tag'], $logged_in_cookie, 1],
    'rest-term-update-tag-parent' => ['/wp/v2/tags/' . $tag_term, 'POST', ['parent' => 0], $logged_in_cookie, 1],
    'rest-term-update-missing' => ['/wp/v2/tags/999999', 'POST', ['name' => 'Missing'], $logged_in_cookie, 1],
    'rest-term-author-update-tag' => ['/wp/v2/tags/' . $tag_term, 'POST', ['name' => 'Author rename'], $author_cookie, $author_id],
    'rest-term-delete-category-no-force' => ['/wp/v2/categories/' . $cat_term, 'DELETE', [], $logged_in_cookie, 1],
    'rest-term-delete-category' => ['/wp/v2/categories/' . $cat_term . '&force=true', 'DELETE', [], $logged_in_cookie, 1],
    'rest-term-delete-default-category' => ['/wp/v2/categories/1', 'DELETE', ['force' => true], $logged_in_cookie, 1],
    'rest-term-delete-tag' => ['/wp/v2/tags/' . $tag_term, 'DELETE', ['force' => true], $logged_in_cookie, 1],
    'rest-term-editor-delete-tag' => ['/wp/v2/tags/' . $tag_term, 'DELETE', ['force' => true], $editor_cookie, $editor_id],
    'rest-term-author-delete-tag' => ['/wp/v2/tags/' . $tag_term, 'DELETE', ['force' => true], $author_cookie, $author_id],
    'rest-term-delete-missing' => ['/wp/v2/categories/999999', 'DELETE', ['force' => true], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// Logged-in category and tag reads, including the edit context.
foreach ([
    'rest-term-read-admin-categories-edit' => ['/wp/v2/categories&context=edit', $logged_in_cookie, 1],
    'rest-term-read-admin-tag-edit' => ['/wp/v2/tags/' . $tag_term . '&context=edit', $logged_in_cookie, 1],
    'rest-term-read-author-tags-edit' => ['/wp/v2/tags&context=edit', $author_cookie, $author_id],
    'rest-term-read-author-category-edit' => ['/wp/v2/categories/' . $cat_term . '&context=edit', $author_cookie, $author_id],
    'rest-term-read-subscriber-tags' => ['/wp/v2/tags', $subscriber_cookie, $subscriber->ID],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// REST settings updates, by role.
foreach ([
    'rest-settings-update-title' => ['POST', ['title' => 'REST <b>site</b> & "title"', 'description' => "Tag\tline &amp; more"], $logged_in_cookie, 1],
    'rest-settings-update-reading' => ['PUT', ['posts_per_page' => 5, 'use_smilies' => false, 'start_of_week' => '3'], $logged_in_cookie, 1],
    'rest-settings-update-front' => ['PATCH', ['show_on_front' => 'page', 'page_on_front' => $ids['page'], 'default_comment_status' => 'closed'], $logged_in_cookie, 1],
    'rest-settings-update-formats' => ['POST', ['date_format' => 'Y-m-d', 'time_format' => 'H:i', 'default_ping_status' => 'closed', 'default_category' => $cat_term], $logged_in_cookie, 1],
    'rest-settings-update-same' => ['POST', ['posts_per_page' => 2], $logged_in_cookie, 1],
    'rest-settings-update-empty' => ['POST', [], $logged_in_cookie, 1],
    'rest-settings-update-timezone' => ['POST', ['timezone' => 'Pacific/Honolulu'], $logged_in_cookie, 1],
    'rest-settings-update-timezone-link' => ['POST', ['timezone' => 'US/Eastern'], $logged_in_cookie, 1],
    'rest-settings-update-timezone-invalid' => ['POST', ['timezone' => 'Mars/Olympus_Mons'], $logged_in_cookie, 1],
    'rest-settings-update-editor' => ['POST', ['title' => 'Editor title'], $editor_cookie, $editor_id],
    'rest-settings-update-subscriber' => ['POST', ['title' => 'Subscriber title'], $subscriber_cookie, $subscriber->ID],
] as $case => [$method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/settings');
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// Block editor REST reads (edit-form-blocks.php and site-editor.php preload
// paths), by role.
$editor_get = static function (array $cases) use (&$corpus, $add, $base): void {
    foreach ($cases as $case => [$route, $cookie, $user]) {
        $add($case, $base . '/?rest_route=' . $route);
        if ($cookie !== null) {
            $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
            $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
            $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
        }
    }
};
$editor_get([
    'rest-editor-types-view' => ['/wp/v2/types&context=view', $logged_in_cookie, 1],
    'rest-editor-types-edit' => ['/wp/v2/types&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-post-edit' => ['/wp/v2/types/post&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-page-edit' => ['/wp/v2/types/page&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-attachment-edit' => ['/wp/v2/types/attachment&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-template-edit' => ['/wp/v2/types/wp_template&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-template-part-edit' => ['/wp/v2/types/wp_template_part&context=edit', $logged_in_cookie, 1],
    'rest-editor-type-hidden-edit' => ['/wp/v2/types/revision&context=edit', $logged_in_cookie, 1],
    'rest-editor-types-edit-editor' => ['/wp/v2/types&context=edit', $editor_cookie, $editor_id],
    'rest-editor-types-edit-author' => ['/wp/v2/types&context=edit', $author_cookie, $author_id],
    'rest-editor-types-edit-contributor' => ['/wp/v2/types&context=edit', $contributor_cookie, $contributor_id],
    'rest-editor-types-edit-subscriber' => ['/wp/v2/types&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-editor-type-page-edit-author' => ['/wp/v2/types/page&context=edit', $author_cookie, $author_id],
    'rest-editor-type-post-edit-subscriber' => ['/wp/v2/types/post&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-editor-types-edit-anonymous' => ['/wp/v2/types&context=edit', null, 0],
    'rest-editor-type-post-edit-anonymous' => ['/wp/v2/types/post&context=edit', null, 0],
    'rest-editor-type-post-fields' => ['/wp/v2/types/post&context=edit&_fields=labels.singular_name,supports,viewable', $logged_in_cookie, 1],
    'rest-editor-taxonomies-view' => ['/wp/v2/taxonomies&context=view', $logged_in_cookie, 1],
    'rest-editor-taxonomies-edit' => ['/wp/v2/taxonomies&context=edit', $logged_in_cookie, 1],
    'rest-editor-taxonomy-category-edit' => ['/wp/v2/taxonomies/category&context=edit', $logged_in_cookie, 1],
    'rest-editor-taxonomy-pattern-edit' => ['/wp/v2/taxonomies/wp_pattern_category&context=edit', $logged_in_cookie, 1],
    'rest-editor-taxonomies-edit-author' => ['/wp/v2/taxonomies&context=edit', $author_cookie, $author_id],
    'rest-editor-taxonomies-edit-subscriber' => ['/wp/v2/taxonomies&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-editor-taxonomy-menus-edit-author' => ['/wp/v2/taxonomies/nav_menu&context=edit', $author_cookie, $author_id],
    'rest-editor-taxonomies-edit-anonymous' => ['/wp/v2/taxonomies&context=edit', null, 0],
    'rest-editor-taxonomy-hidden' => ['/wp/v2/taxonomies/post_format', $logged_in_cookie, 1],
    'rest-editor-taxonomy-tag-fields' => ['/wp/v2/taxonomies/post_tag&context=edit&_fields=capabilities.assign_terms,labels.name,visibility.show_ui', $editor_cookie, $editor_id],
    'rest-editor-type-embed' => ['/wp/v2/types/wp_block&context=embed', $author_cookie, $author_id],
]);
// Featured media links: drafts (no anonymous listing shows them) whose
// thumbnails are a published attachment, a private attachment, a missing
// post and a post that is not an attachment.
$thumb_ids = [];
foreach ([
    'thumb-unattached' => [$cap_ids['att-unattached'], 1],
    'thumb-private' => [$cap_ids['att-private'], $contributor_id],
    'thumb-missing' => [999999999, 1],
    'thumb-post' => [$ids['published'], 1],
] as $slug => [$thumbnail, $owner]) {
    $thumb_ids[$slug] = $ensure_post('wprs-' . $slug, ['post_status' => 'draft', 'post_author' => $owner]);
    update_post_meta($thumb_ids[$slug], '_thumbnail_id', $thumbnail);
}
foreach ([
    'rest-featured-unattached' => ['/wp/v2/posts/' . $thumb_ids['thumb-unattached'], $logged_in_cookie, 1],
    'rest-featured-unattached-embed' => ['/wp/v2/posts/' . $thumb_ids['thumb-unattached'] . '&_embed=wp:featuredmedia', $logged_in_cookie, 1],
    'rest-featured-private-admin' => ['/wp/v2/posts/' . $thumb_ids['thumb-private'], $logged_in_cookie, 1],
    'rest-featured-private-contributor' => ['/wp/v2/posts/' . $thumb_ids['thumb-private'], $contributor_cookie, $contributor_id],
    'rest-featured-missing' => ['/wp/v2/posts/' . $thumb_ids['thumb-missing'], $logged_in_cookie, 1],
    'rest-featured-post' => ['/wp/v2/posts/' . $thumb_ids['thumb-post'] . '&_embed=wp:featuredmedia', $logged_in_cookie, 1],
    'rest-featured-drafts' => ['/wp/v2/posts&status=draft&search=thumb&_fields=id,featured_media,_links', $logged_in_cookie, 1],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// The `password` argument of single post reads (and its raw use in collections).
foreach ([
    'rest-password-match' => '/wp/v2/posts/' . $ids['password'] . '&password=harness-password',
    'rest-password-wrong' => '/wp/v2/posts/' . $ids['password'] . '&password=wrong',
    'rest-password-zero' => '/wp/v2/posts/' . $ids['password'] . '&password=0',
    'rest-password-empty' => '/wp/v2/posts/' . $ids['password'] . '&password=',
    'rest-password-unprotected' => '/wp/v2/posts/' . $ids['published'] . '&password=wrong',
    'rest-password-page' => '/wp/v2/pages/' . $ids['page'] . '&password=harness-password',
    'rest-password-collection' => '/wp/v2/posts&password=harness-password&_fields=id,content,excerpt',
    'rest-password-embed' => '/wp/v2/posts/' . $ids['password'] . '&password=harness-password&context=embed',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// excerpt_length (registered on single reads, raw in collections).
foreach ([
    'rest-excerpt-length' => '/wp/v2/posts/' . $ids['published'] . '&excerpt_length=3&_fields=excerpt',
    'rest-excerpt-length-zero' => '/wp/v2/posts/' . $ids['published'] . '&excerpt_length=0&_fields=excerpt',
    'rest-excerpt-length-invalid' => '/wp/v2/posts/' . $ids['published'] . '&excerpt_length=abc',
    'rest-excerpt-length-page' => '/wp/v2/pages/' . $ids['page'] . '&excerpt_length=2',
    'rest-excerpt-length-collection' => '/wp/v2/posts&excerpt_length=4&_fields=id,excerpt',
    'rest-excerpt-length-collection-text' => '/wp/v2/posts&excerpt_length=two&_fields=id,excerpt',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Comments of a password-protected post and the `password` argument.
$protected_comment = (int) (get_comments(['post_id' => $ids['password'], 'meta_key' => 'wprs_protected_fixture', 'number' => 1, 'status' => 'all', 'fields' => 'ids'])[0] ?? 0);
if (!$protected_comment) {
    $protected_comment = wp_insert_comment(['comment_post_ID' => $ids['password'], 'comment_author' => 'Harness protected reader', 'comment_author_email' => 'protected@example.test', 'comment_content' => 'Protected comment', 'comment_approved' => '1', 'comment_date' => '2024-03-02 12:00:00', 'comment_date_gmt' => '2024-03-02 04:00:00']);
    add_comment_meta($protected_comment, 'wprs_protected_fixture', '1');
}
foreach ([
    'rest-comments-protected' => '/wp/v2/comments&post=' . $ids['password'],
    'rest-comments-protected-password' => '/wp/v2/comments&post=' . $ids['password'] . '&password=harness-password',
    'rest-comments-protected-wrong' => '/wp/v2/comments&post=' . $ids['password'] . '&password=wrong',
    'rest-comments-protected-two-posts' => '/wp/v2/comments&post=' . $ids['password'] . ',' . $ids['published'] . '&password=harness-password',
    'rest-comments-all-password' => '/wp/v2/comments&password=harness-password&_fields=id,post',
    'rest-comment-protected' => '/wp/v2/comments/' . $protected_comment,
    'rest-comment-protected-password' => '/wp/v2/comments/' . $protected_comment . '&password=harness-password',
    'rest-comment-protected-wrong' => '/wp/v2/comments/' . $protected_comment . '&password=wrong',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// author_email: email validation, then a protected parameter.
foreach ([
    'rest-comments-author-email' => '/wp/v2/comments&author_email=reader0@example.test',
    'rest-comments-author-email-invalid' => '/wp/v2/comments&author_email=not-an-email',
    'rest-comments-author-email-empty' => '/wp/v2/comments&author_email=',
    'rest-comments-author-email-with-type' => '/wp/v2/comments&author_email=reader0@example.test&type=pingback&status=hold',
    'rest-comments-author-email-array' => '/wp/v2/comments&author_email[]=reader0@example.test',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// has_published_posts: boolean or a list of REST post types.
foreach ([
    'rest-users-published-true' => '/wp/v2/users&has_published_posts=true',
    'rest-users-published-false' => '/wp/v2/users&has_published_posts=0',
    'rest-users-published-page' => '/wp/v2/users&has_published_posts=page',
    'rest-users-published-list' => '/wp/v2/users&has_published_posts=page,post',
    'rest-users-published-array' => '/wp/v2/users&has_published_posts[]=attachment',
    'rest-users-published-empty' => '/wp/v2/users&has_published_posts=',
    'rest-users-published-invalid' => '/wp/v2/users&has_published_posts=post,revision',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// search_columns on post collections.
foreach ([
    'rest-posts-search-title' => '/wp/v2/posts&search=fixture&search_columns=post_title&_fields=id',
    'rest-posts-search-content' => '/wp/v2/posts&search=fixture&search_columns=post_content&_fields=id',
    'rest-posts-search-excerpt-title' => '/wp/v2/posts&search=third&search_columns=post_excerpt,post_title,post_excerpt&_fields=id',
    'rest-posts-search-columns-invalid' => '/wp/v2/posts&search=fixture&search_columns=post_name',
    'rest-posts-search-columns-no-search' => '/wp/v2/posts&search_columns[]=post_title&_fields=id',
    'rest-pages-search-columns' => '/wp/v2/pages&search=page&search_columns=post_title&_fields=id',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// search_columns on the users collection (logged out: no email column).
foreach ([
    'rest-users-search-name' => '/wp/v2/users&search=admin&search_columns=name',
    'rest-users-search-slug-id' => '/wp/v2/users&search=1&search_columns=slug,id,slug',
    'rest-users-search-email-only' => '/wp/v2/users&search=example&search_columns=email',
    'rest-users-search-columns-invalid' => '/wp/v2/users&search=admin&search_columns=url',
    'rest-users-search-columns-no-search' => '/wp/v2/users&search_columns=username',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// REST search: term and post-format handlers, subtype.
foreach ([
    'rest-search-terms' => '/wp/v2/search&type=term',
    'rest-search-terms-harness' => '/wp/v2/search&type=term&search=harness',
    'rest-search-terms-tags' => '/wp/v2/search&type=term&subtype=post_tag',
    'rest-search-terms-paged' => '/wp/v2/search&type=term&per_page=1&page=2',
    'rest-search-terms-include' => '/wp/v2/search&type=term&include=1&exclude=1',
    'rest-search-terms-exclude' => '/wp/v2/search&type=term&exclude=1&_fields=id,type',
    'rest-search-terms-embed' => '/wp/v2/search&type=term&search=tag&_embed=1',
    'rest-search-formats' => '/wp/v2/search&type=post-format',
    'rest-search-formats-search' => '/wp/v2/search&type=post-format&search=ASI',
    'rest-search-subtype-page' => '/wp/v2/search&subtype=page',
    'rest-search-subtype-mixed' => '/wp/v2/search&subtype=category,post&per_page=1',
    'rest-search-subtype-any' => '/wp/v2/search&subtype=page,any',
    'rest-search-subtype-invalid' => '/wp/v2/search&subtype=post,post,bogus',
    'rest-search-subtype-bad-type' => '/wp/v2/search&type=bogus&subtype=post',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Canonical redirect of the posts page requested by page_id.
foreach ([
    'canonical-posts-page' => ['/?page_id=' . $ids['page'], (string) $ids['page']],
    'canonical-posts-page-paged' => ['/?page_id=' . $ids['page'] . '&paged=2', (string) $ids['page']],
    'canonical-posts-page-other' => ['/?page_id=' . $ids['page'], '0'],
] as $case => [$path, $posts_page]) {
    $add($case, $base . $path);
    $corpus[array_key_last($corpus)]['option_overrides'] = ['show_on_front' => 'page', 'page_for_posts' => $posts_page];
}
// Taxonomy relations and the format filter on post collections.
foreach ([
    'rest-posts-tax-or' => '/wp/v2/posts&categories=' . (int)$category['term_id'] . '&tags=' . (int)$tag['term_id'] . '&tax_relation=OR&_fields=id',
    'rest-posts-tax-or-exclude' => '/wp/v2/posts&categories=1&categories_exclude=' . (int)$category['term_id'] . '&tax_relation=OR&_fields=id',
    'rest-posts-tax-and' => '/wp/v2/posts&categories=' . (int)$category['term_id'] . '&tags=' . (int)$tag['term_id'] . '&tax_relation=AND&_fields=id',
    'rest-posts-format-standard' => '/wp/v2/posts&format=standard&_fields=id,format',
    'rest-posts-format-aside' => '/wp/v2/posts&format=aside&_fields=id,format',
    'rest-posts-format-mixed' => '/wp/v2/posts&format=standard,aside&categories=' . (int)$category['term_id'] . '&_fields=id',
    'rest-posts-format-or' => '/wp/v2/posts&format=aside&tags=' . (int)$tag['term_id'] . '&tax_relation=OR&_fields=id',
    'rest-posts-format-duplicate' => '/wp/v2/posts&format=aside,aside',
    'rest-posts-format-invalid' => '/wp/v2/posts&format=bogus',
    'rest-posts-format-empty' => '/wp/v2/posts&format=&_fields=id',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// search_semantics=exact.
foreach ([
    'rest-posts-search-exact' => '/wp/v2/posts&search=Harness%20wprs-third&search_semantics=exact&_fields=id',
    'rest-posts-search-exact-miss' => '/wp/v2/posts&search=third&search_semantics=exact&_fields=id',
    'rest-posts-search-semantics-invalid' => '/wp/v2/posts&search=third&search_semantics=fuzzy',
    'rest-pages-search-exact' => '/wp/v2/pages&search=Harness%20wprs-page&search_semantics=exact&_fields=id',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// Paths a web server hands to index.php: missing root PHP files (old feed
// file names among them) and core directories without their slash.
foreach ([
    'index-missing-php' => '/missing.php',
    'index-old-feed' => '/wp-rss2.php',
    'index-old-atom' => '/wp-atom.php',
    'index-wp-admin' => '/wp-admin',
    'index-wp-content' => '/wp-content',
    'index-wp-includes' => '/wp-includes?p=' . $ids['published'],
] as $case => $path) {
    $add($case, $base . $path);
}
// Term reads for one post by role (check_read_terms_permission_for_post).
foreach ([
    'rest-terms-post-draft-admin' => ['/wp/v2/categories&post=' . $ids['draft'], $logged_in_cookie, 1],
    'rest-terms-post-private-admin' => ['/wp/v2/tags&post=' . $ids['private'], $logged_in_cookie, 1],
    'rest-terms-post-private-subscriber' => ['/wp/v2/categories&post=' . $ids['private'], $subscriber_cookie, $subscriber->ID],
    'rest-terms-post-published-subscriber' => ['/wp/v2/categories&post=' . $ids['published'], $subscriber_cookie, $subscriber->ID],
    'rest-terms-post-draft-contributor' => ['/wp/v2/categories&post=' . $cap_ids['contributor-draft'], $contributor_cookie, $contributor_id],
    'rest-terms-post-other-draft-contributor' => ['/wp/v2/categories&post=' . $cap_ids['author-draft'], $contributor_cookie, $contributor_id],
    'rest-terms-page-admin' => ['/wp/v2/categories&post=' . $ids['page'], $logged_in_cookie, 1],
    'rest-terms-post-missing-admin' => ['/wp/v2/tags&post=999999999', $logged_in_cookie, 1],
    'rest-terms-post-embed-admin' => ['/wp/v2/posts/' . $ids['draft'] . '&_embed=wp:term', $logged_in_cookie, 1],
    'rest-terms-post-embed-published-admin' => ['/wp/v2/posts/' . $ids['published'] . '&_embed=wp:term,author', $logged_in_cookie, 1],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Logged-in comment collections with the default status and type.
foreach ([
    'rest-comments-admin' => ['/wp/v2/comments', $logged_in_cookie, 1],
    'rest-comments-subscriber' => ['/wp/v2/comments', $subscriber_cookie, $subscriber->ID],
    'rest-comments-contributor' => ['/wp/v2/comments&per_page=2&page=2', $contributor_cookie, $contributor_id],
    'rest-comments-admin-protected' => ['/wp/v2/comments&post=' . $ids['password'], $logged_in_cookie, 1],
    'rest-comments-subscriber-protected' => ['/wp/v2/comments&post=' . $ids['password'], $subscriber_cookie, $subscriber->ID],
    'rest-comments-admin-search' => ['/wp/v2/comments&search=Comment&orderby=id&order=asc', $logged_in_cookie, 1],
    'rest-comments-admin-embed-post' => ['/wp/v2/posts/' . $ids['published'] . '&_embed=replies', $logged_in_cookie, 1],
    'rest-comments-editor-hold' => ['/wp/v2/comments&status=hold', $editor_cookie, $editor_id],
    'rest-comments-editor-all' => ['/wp/v2/comments&status=all&_fields=id,status', $editor_cookie, $editor_id],
    'rest-comments-admin-any' => ['/wp/v2/comments&status=any&_fields=id,status', $logged_in_cookie, 1],
    'rest-comments-admin-spam' => ['/wp/v2/comments&status=spam', $logged_in_cookie, 1],
    'rest-comments-subscriber-hold' => ['/wp/v2/comments&status=hold', $subscriber_cookie, $subscriber->ID],
    'rest-comments-author-hold' => ['/wp/v2/comments&status=hold', $author_cookie, $author_id],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// User collections through WP_User_Query for list_users and authors.
foreach ([
    'rest-users-admin' => ['/wp/v2/users', $logged_in_cookie, 1],
    'rest-users-admin-who-authors' => ['/wp/v2/users&who=authors&_fields=id,slug', $logged_in_cookie, 1],
    'rest-users-admin-who-authors-roles' => ['/wp/v2/users&who=authors&roles=subscriber&_fields=id', $logged_in_cookie, 1],
    'rest-users-editor-who-authors' => ['/wp/v2/users&who=authors&_fields=id,name', $editor_cookie, $editor_id],
    'rest-users-author-who-authors-published' => ['/wp/v2/users&who=authors&has_published_posts=page&_fields=id', $author_cookie, $author_id],
    'rest-users-subscriber-who-authors' => ['/wp/v2/users&who=authors', $subscriber_cookie, $subscriber->ID],
    'rest-users-admin-roles' => ['/wp/v2/users&roles=administrator,editor&_fields=id,slug', $logged_in_cookie, 1],
    'rest-users-admin-roles-missing' => ['/wp/v2/users&roles=nothing', $logged_in_cookie, 1],
    'rest-users-admin-capabilities-multi' => ['/wp/v2/users&capabilities=edit_pages,upload_files&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-roles-capabilities' => ['/wp/v2/users&roles=subscriber&capabilities=read&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-search' => ['/wp/v2/users&search=wprs&_fields=id,slug', $logged_in_cookie, 1],
    'rest-users-admin-search-email' => ['/wp/v2/users&search=example.test&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-search-columns' => ['/wp/v2/users&search=wprs&search_columns=email,username&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-orderby-email' => ['/wp/v2/users&orderby=email&order=desc&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-published' => ['/wp/v2/users&has_published_posts=true&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-exclude-paged' => ['/wp/v2/users&exclude=1&per_page=2&page=2&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-slug-order' => ['/wp/v2/users&slug=wprs_editor,admin,wprs_author&orderby=include_slugs&_fields=id', $logged_in_cookie, 1],
    'rest-users-admin-edit' => ['/wp/v2/users&context=edit&roles=subscriber,author', $logged_in_cookie, 1],
    'rest-users-subscriber-edit' => ['/wp/v2/users&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-users-editor-roles' => ['/wp/v2/users&roles=editor', $editor_cookie, $editor_id],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Taxonomy filters in the object form.
foreach ([
    'rest-posts-tax-object-terms' => '/wp/v2/posts&categories[terms][]=' . (int)$category['term_id'] . '&categories[terms][]=1&_fields=id',
    'rest-posts-tax-object-and' => '/wp/v2/posts&categories[terms]=' . (int)$category['term_id'] . ',1&categories[operator]=AND&_fields=id',
    'rest-posts-tax-object-children' => '/wp/v2/posts&categories[terms]=1&categories[include_children]=true&_fields=id',
    'rest-posts-tax-object-exclude' => '/wp/v2/posts&categories_exclude[terms]=' . (int)$category['term_id'] . '&categories_exclude[include_children]=1&_fields=id',
    'rest-posts-tax-object-tags-or' => '/wp/v2/posts&tags[terms]=' . (int)$tag['term_id'] . '&tags[operator]=OR&_fields=id',
    'rest-posts-tax-object-no-terms' => '/wp/v2/posts&categories[operator]=AND&_fields=id',
    'rest-posts-tax-object-relation' => '/wp/v2/posts&categories[terms]=1&tags[terms][]=' . (int)$tag['term_id'] . '&tax_relation=OR&_fields=id',
] as $case => $route) {
    $add($case, $base . '/?rest_route=' . $route);
}
// wp-links-opml.php and its link_cat argument.
foreach ([
    'opml' => '/wp-links-opml.php',
    'opml-all' => '/wp-links-opml.php?link_cat=all',
    'opml-zero' => '/wp-links-opml.php?link_cat=0',
    'opml-category' => '/wp-links-opml.php?link_cat=2',
    'opml-letters' => '/wp-links-opml.php?link_cat=abc',
] as $case => $path) {
    $add($case, $base . $path);
}
// REST comment deletes: trash, force, permissions.
$fixture_comments = array_map('intval', get_comments(['post_id' => $ids['published'], 'meta_key' => 'wprs_fixture', 'number' => 0, 'status' => 'all', 'orderby' => 'comment_ID', 'order' => 'ASC', 'fields' => 'ids']));
foreach ([
    'rest-comment-delete-trash' => ['/wp/v2/comments/' . $fixture_comments[2], [], $logged_in_cookie, 1],
    'rest-comment-delete-force' => ['/wp/v2/comments/' . $fixture_comments[3] . '&force=true', [], $logged_in_cookie, 1],
    'rest-comment-delete-held-force-body' => ['/wp/v2/comments/' . $fixture_comments[4], ['force' => true], $logged_in_cookie, 1],
    'rest-comment-delete-parent-force' => ['/wp/v2/comments/' . $fixture_comments[0] . '&force=1', [], $logged_in_cookie, 1],
    'rest-comment-delete-editor' => ['/wp/v2/comments/' . $fixture_comments[2], [], $editor_cookie, $editor_id],
    'rest-comment-delete-subscriber' => ['/wp/v2/comments/' . $fixture_comments[2], [], $subscriber_cookie, $subscriber->ID],
    'rest-comment-delete-missing' => ['/wp/v2/comments/999999', [], $logged_in_cookie, 1],
] as $case => [$route, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => 'DELETE', 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
$add('rest-comment-item-edit-anonymous', $base . '/?rest_route=/wp/v2/comments/' . $fixture_comments[0] . '&context=edit');
// REST comment creation by logged-in users.
foreach ([
    'rest-comment-create-admin' => [['post' => $ids['published'], 'content' => '  REST comment body  '], $logged_in_cookie, 1],
    'rest-comment-create-admin-html' => [['post' => $ids['published'], 'content' => 'Hello <b>bold</b> <a href="http://example.com/">link</a>'], $logged_in_cookie, 1],
    'rest-comment-create-subscriber' => [['post' => $ids['published'], 'content' => 'Subscriber <b>says</b> <script>x()</script> <a href="http://example.com/">hi</a>'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-editor-reply' => [['post' => $ids['published'], 'parent' => $fixture_comments[0], 'content' => 'Editor reply'], $editor_cookie, $editor_id],
    'rest-comment-create-author-name-only' => [['post' => $ids['published'], 'content' => 'Named', 'author_name' => 'Somebody'], $logged_in_cookie, 1],
    'rest-comment-create-empty' => [['post' => $ids['published'], 'content' => '   '], $logged_in_cookie, 1],
    'rest-comment-create-no-content' => [['post' => $ids['published']], $logged_in_cookie, 1],
    'rest-comment-create-no-post' => [['content' => 'Orphan'], $logged_in_cookie, 1],
    'rest-comment-create-missing-post' => [['post' => 999999, 'content' => 'Missing'], $logged_in_cookie, 1],
    'rest-comment-create-draft-post' => [['post' => $ids['draft'], 'content' => 'On a draft'], $logged_in_cookie, 1],
    'rest-comment-create-private-subscriber' => [['post' => $ids['private'], 'content' => 'Private'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-page' => [['post' => $ids['page'], 'content' => 'On a page', 'type' => 'comment'], $author_cookie, $author_id],
    'rest-comment-create-string-post' => [['post' => (string)$ids['published'], 'content' => 'String post ID'], $logged_in_cookie, 1],
] as $case => [$body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/comments');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// REST comment updates.
foreach ([
    'rest-comment-update-content' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['content' => ' Edited <b>text</b> <script>x()</script> <a href="http://example.com/">l</a> '], $logged_in_cookie, 1],
    'rest-comment-update-put-name' => ['/wp/v2/comments/' . $fixture_comments[3], 'PUT', ['author_name' => ' Renamed <i>reader</i> '], $logged_in_cookie, 1],
    'rest-comment-update-hold' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['status' => 'hold'], $logged_in_cookie, 1],
    'rest-comment-update-spam' => ['/wp/v2/comments/' . $fixture_comments[1], 'PATCH', ['status' => 'spam'], $logged_in_cookie, 1],
    'rest-comment-update-trash' => ['/wp/v2/comments/' . $fixture_comments[3], 'POST', ['status' => 'trash'], $logged_in_cookie, 1],
    'rest-comment-update-same-status' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['status' => 'approved'], $logged_in_cookie, 1],
    'rest-comment-update-bad-status' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['status' => 'Nonsense!'], $logged_in_cookie, 1],
    'rest-comment-update-parent' => ['/wp/v2/comments/' . $fixture_comments[3], 'POST', ['parent' => $fixture_comments[2]], $logged_in_cookie, 1],
    'rest-comment-update-empty' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['content' => '  '], $logged_in_cookie, 1],
    'rest-comment-update-nothing' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', [], $logged_in_cookie, 1],
    'rest-comment-update-editor' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['content' => 'Editor edit'], $editor_cookie, $editor_id],
    'rest-comment-update-subscriber' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['content' => 'Nope'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-update-missing' => ['/wp/v2/comments/999999', 'POST', ['content' => 'Missing'], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// Logged-in single comment reads.
foreach ([
    'rest-comment-item-admin' => ['/wp/v2/comments/' . $fixture_comments[0], $logged_in_cookie, 1],
    'rest-comment-item-admin-edit' => ['/wp/v2/comments/' . $fixture_comments[0] . '&context=edit', $logged_in_cookie, 1],
    'rest-comment-item-admin-held' => ['/wp/v2/comments/' . $fixture_comments[4] . '&context=edit', $logged_in_cookie, 1],
    'rest-comment-item-subscriber-held' => ['/wp/v2/comments/' . $fixture_comments[4], $subscriber_cookie, $subscriber->ID],
    'rest-comment-item-subscriber' => ['/wp/v2/comments/' . $fixture_comments[1], $subscriber_cookie, $subscriber->ID],
    'rest-comment-item-author-edit' => ['/wp/v2/comments/' . $fixture_comments[1] . '&context=edit', $author_cookie, $author_id],
    'rest-comment-item-editor-held-embed' => ['/wp/v2/comments/' . $fixture_comments[4] . '&context=embed', $editor_cookie, $editor_id],
    'rest-comment-item-protected-admin' => ['/wp/v2/comments/' . $protected_comment, $logged_in_cookie, 1],
    'rest-comment-item-protected-subscriber' => ['/wp/v2/comments/' . $protected_comment, $subscriber_cookie, $subscriber->ID],
    'rest-comment-item-missing-admin' => ['/wp/v2/comments/999999', $logged_in_cookie, 1],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// Anonymous REST comment creation (rest_allow_anonymous_comments is false).
foreach ([
    'rest-comment-create-anonymous' => ['post' => $ids['published'], 'content' => 'Anonymous', 'author_name' => 'Guest', 'author_email' => 'guest@example.test'],
    'rest-comment-create-anonymous-note' => ['post' => $ids['published'], 'content' => 'Note', 'type' => 'note'],
] as $case => $body) {
    $add($case, $base . '/?rest_route=/wp/v2/comments');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body];
}
// REST comment author fields and create-time status.
foreach ([
    'rest-comment-create-admin-as-subscriber' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'On behalf', 'author' => $subscriber->ID], $logged_in_cookie, 1],
    'rest-comment-create-admin-guest' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Guest data', 'author_name' => 'Guest <b>Name</b>', 'author_email' => 'guest@example.test', 'author_url' => 'example.org/guest path'], $logged_in_cookie, 1],
    'rest-comment-create-admin-hold' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Held on create', 'status' => 'hold'], $logged_in_cookie, 1],
    'rest-comment-create-admin-bad-author' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Bad', 'author' => 999999], $logged_in_cookie, 1],
    'rest-comment-create-admin-empty-email' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'No email', 'author_name' => 'Named', 'author_email' => ''], $logged_in_cookie, 1],
    'rest-comment-create-subscriber-as-admin' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Spoof', 'author' => 1], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-subscriber-as-self' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Self', 'author' => $subscriber->ID], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-subscriber-status' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Status', 'status' => 'approve'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-update-email-url' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['author_email' => 'changed@example.test', 'author_url' => 'http://example.com/changed'], $logged_in_cookie, 1],
    'rest-comment-update-author' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['author' => $editor_id], $logged_in_cookie, 1],
    'rest-comment-update-bad-author' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['author' => 999999], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// REST comment dates.
foreach ([
    'rest-comment-create-date' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Dated', 'date' => '2024-05-01T10:00:00'], $logged_in_cookie, 1],
    'rest-comment-create-date-gmt' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Dated GMT', 'date_gmt' => '2024-05-01T10:00:00'], $logged_in_cookie, 1],
    'rest-comment-create-both-dates' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Both', 'date' => '2024-05-02T08:30:00', 'date_gmt' => '2020-01-01T00:00:00'], $logged_in_cookie, 1],
    'rest-comment-update-date' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['date' => '2023-12-31T23:59:59'], $logged_in_cookie, 1],
    'rest-comment-update-date-gmt' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['date_gmt' => '2023-12-31T23:59:59'], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// REST comment author_ip and author_user_agent.
foreach ([
    'rest-comment-create-admin-ip-agent' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'With IP', 'author_ip' => '10.1.2.3', 'author_user_agent' => ' Agent <b>X</b> 1.0 '], $logged_in_cookie, 1],
    'rest-comment-create-admin-agent-zero' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Zero agent', 'author_user_agent' => '0'], $logged_in_cookie, 1],
    'rest-comment-create-subscriber-other-ip' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Other IP', 'author_ip' => '10.1.2.3'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-subscriber-own-ip' => ['/wp/v2/comments', 'POST', ['post' => $ids['published'], 'content' => 'Own IP', 'author_ip' => '127.0.0.1', 'author_user_agent' => 'Subscriber agent'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-update-ip-agent' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['author_ip' => '192.168.0.9', 'author_user_agent' => 'Updated <i>agent</i>'], $logged_in_cookie, 1],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// The Allow header's create check with author_ip on comment collections.
foreach ([
    'rest-comments-subscriber-author-ip' => ['/wp/v2/comments&author_ip=127.0.0.1', $subscriber_cookie, $subscriber->ID],
    'rest-comments-author-note-own-ip' => ['/wp/v2/comments&type=note&status=all&post=' . $ids['published'] . '&author_ip=127.0.0.1', $author_cookie, $author_id],
    'rest-comments-author-note-other-ip' => ['/wp/v2/comments&type=note&status=all&post=' . $ids['published'] . '&author_ip=10.0.0.1', $author_cookie, $author_id],
    'rest-comments-admin-note-other-ip' => ['/wp/v2/comments&type=note&status=all&post=' . $ids['published'] . '&author_ip=10.0.0.1', $logged_in_cookie, 1],
] as $case => [$route, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)]['headers'] = ['Cookie' => $cookie];
    $corpus[array_key_last($corpus)]['wp_nonce_user'] = $user;
    $corpus[array_key_last($corpus)]['wp_nonce_user_action'] = 'wp_rest';
}
// REST comment updates that move a comment onto another post.
foreach ([
    'rest-comment-update-move-page' => ['/wp/v2/comments/' . $fixture_comments[3], 'POST', ['post' => $ids['page']], $logged_in_cookie, 1],
    'rest-comment-update-move-same' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['post' => (string)$ids['published'], 'content' => 'Same post'], $logged_in_cookie, 1],
    'rest-comment-update-move-missing' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['post' => 999999], $logged_in_cookie, 1],
    'rest-comment-update-move-zero' => ['/wp/v2/comments/' . $fixture_comments[2], 'POST', ['post' => 0], $logged_in_cookie, 1],
    'rest-comment-update-move-author' => ['/wp/v2/comments/' . $fixture_comments[1], 'POST', ['post' => $ids['page']], $author_cookie, $author_id],
] as $case => [$route, $method, $body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=' . $route);
    $corpus[array_key_last($corpus)] += ['method' => $method, 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// REST note creation (no notification email is due in these cases).
foreach ([
    'rest-comment-create-note-admin' => [['post' => $ids['published'], 'type' => 'note', 'content' => 'An editorial <b>note</b>.'], $logged_in_cookie, 1],
    'rest-comment-create-note-admin-draft' => [['post' => $ids['draft'], 'type' => 'note', 'content' => 'Note on a draft'], $logged_in_cookie, 1],
    'rest-comment-create-note-admin-hold' => [['post' => $ids['published'], 'type' => 'note', 'content' => 'Held note', 'status' => 'hold'], $logged_in_cookie, 1],
    'rest-comment-create-note-admin-reply' => [['post' => $ids['published'], 'type' => 'note', 'content' => 'Note reply', 'parent' => $fixture_comments[0]], $logged_in_cookie, 1],
    'rest-comment-create-note-empty' => [['post' => $ids['published'], 'type' => 'note', 'content' => ' '], $logged_in_cookie, 1],
    'rest-comment-create-note-no-post' => [['type' => 'note', 'content' => 'Orphan note'], $logged_in_cookie, 1],
    'rest-comment-create-note-missing-post' => [['post' => 999999, 'type' => 'note', 'content' => 'Missing'], $logged_in_cookie, 1],
    'rest-comment-create-note-subscriber' => [['post' => $ids['published'], 'type' => 'note', 'content' => 'Sub note'], $subscriber_cookie, $subscriber->ID],
    'rest-comment-create-note-author-other' => [['post' => $ids['published'], 'type' => 'note', 'content' => 'Not mine', 'status' => 'hold'], $author_cookie, $author_id],
] as $case => [$body, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/comments');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body, 'headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
// Comment collection filters and a thread on the private post in the editor.
$private_note = get_comments(['post_id' => $ids['private'], 'type' => 'note', 'parent' => 0, 'meta_key' => 'wprs_fixture_note', 'number' => 1, 'fields' => 'ids']);
if (!$private_note) {
    $private_note = wp_insert_comment([
        'comment_post_ID' => $ids['private'],
        'comment_type' => 'note',
        'comment_content' => 'Editorial note',
        'comment_approved' => '1',
        'comment_date' => '2024-03-04 12:00:00',
        'comment_date_gmt' => '2024-03-04 04:00:00',
        'user_id' => 1,
    ]);
    add_comment_meta($private_note, 'wprs_fixture_note', '1');
    wp_insert_comment([
        'comment_post_ID' => $ids['private'],
        'comment_type' => 'note',
        'comment_parent' => $private_note,
        'comment_content' => 'Pending reply',
        'comment_approved' => '0',
        'comment_date' => '2024-03-05 12:00:00',
        'comment_date_gmt' => '2024-03-05 04:00:00',
        'user_id' => $editor_id,
    ]);
} else {
    $private_note = (int)$private_note[0];
}
foreach ([
    'rest-comments-list-admin-edit' => ['&context=edit&status=hold&post=' . $ids['published'], $logged_in_cookie, 1],
    'rest-comments-list-admin-email' => ['&author_email=reader0%40example.test', $logged_in_cookie, 1],
    'rest-comments-list-admin-author' => ['&type=all&status=all&post=' . $ids['private'] . '&author=1', $logged_in_cookie, 1],
    'rest-comments-list-admin-author-exclude' => ['&type=all&status=all&post=' . $ids['private'] . '&author_exclude=1,' . $editor_id, $logged_in_cookie, 1],
    'rest-comments-list-admin-ping' => ['&type=pings&status=hold&post=' . $ids['private'], $logged_in_cookie, 1],
    'rest-comments-list-admin-notes' => ['&type=note&status=all&context=edit&post=' . $ids['private'], $logged_in_cookie, 1],
    'rest-comments-list-admin-notes-page' => ['&type=note&status=all&context=edit&post=' . $ids['private'] . '&per_page=1&page=2', $logged_in_cookie, 1],
    'rest-comments-list-editor-note-reply' => ['&type=note&status=all&parent=' . $private_note, $editor_cookie, $editor_id],
    'rest-comments-list-author-note-forbidden' => ['&type=note&status=all&context=edit&post=' . $ids['private'], $author_cookie, $author_id],
    'rest-comments-list-subscriber-email-forbidden' => ['&author_email=reader0%40example.test', $subscriber_cookie, $subscriber->ID],
    'rest-comments-list-admin-negative-offset' => ['&offset=-1&per_page=2&_fields=id', $logged_in_cookie, 1],
    'rest-comments-list-admin-negative-post' => ['&post=-' . $ids['published'] . '&_fields=id', $logged_in_cookie, 1],
] as $case => [$query, $cookie, $user]) {
    $add($case, $base . '/?rest_route=/wp/v2/comments' . $query);
    $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
}
foreach ([
    'rest-comment-note-resolve-parent' => [$private_note, ['status' => 'approved']],
    'rest-comment-note-approve-parent' => [$private_note, ['status' => 'approve']],
    'rest-comment-note-reopen-parent' => [$private_note, ['status' => 'hold']],
    'rest-comment-note-resolved-reply' => [0, ['status' => 'approved', 'content' => ' ', 'meta' => ['_wp_note_status' => 'resolved']]],
    'rest-comment-note-reopen-reply' => [0, ['status' => 'hold', 'content' => 'Reopening this thread.', 'meta' => ['_wp_note_status' => 'reopen']]],
    'rest-comment-note-reopen-empty' => [0, ['meta' => ['_wp_note_status' => 'reopen']]],
    'rest-comment-note-update-meta' => [$private_note, ['meta' => ['_wp_note_status' => 'resolved']]],
    'rest-comment-note-update-empty-content' => [$private_note, ['content' => '', 'meta' => ['_wp_note_status' => 'resolved']]],
    'rest-comment-note-clear-unset-meta' => [$private_note, ['meta' => ['_wp_note_status' => null]]],
    'rest-comment-note-invalid-empty-reply' => [0, ['content' => '', 'meta' => ['_wp_note_status' => 'invalid']]],
    'rest-comment-note-invalid-meta' => [0, ['content' => 'Valid note content.', 'meta' => ['_wp_note_status' => 'invalid']]],
    'rest-comment-note-invalid-meta-type' => [$private_note, ['meta' => ['_wp_note_status' => 1]]],
    'rest-comment-note-invalid-meta-container' => [$private_note, ['meta' => 'resolved']],
] as $case => [$note_id, $body]) {
    if (!$note_id) {
        $body += ['post' => $ids['private'], 'parent' => $private_note, 'type' => 'note'];
    }
    $add($case, $base . '/?rest_route=/wp/v2/comments' . ($note_id ? '/' . $note_id : ''));
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body, 'headers' => ['Cookie' => $logged_in_cookie], 'wp_nonce_user' => 1, 'wp_nonce_user_action' => 'wp_rest'];
}
foreach ([
    'rest-comment-note-editor-create' => [['post' => $ids['private'], 'type' => 'note', 'content' => 'Editor note for post author.']],
    'rest-comment-note-editor-empty-reply' => [['post' => $ids['private'], 'parent' => $private_note, 'type' => 'note', 'content' => '', 'meta' => ['_wp_note_status' => 'resolved']]],
] as $case => [$body]) {
    $add($case, $base . '/?rest_route=/wp/v2/comments');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body, 'headers' => ['Cookie' => $editor_cookie], 'wp_nonce_user' => $editor_id, 'wp_nonce_user_action' => 'wp_rest'];
}
$add('rest-comment-note-delete-trash', $base . '/?rest_route=/wp/v2/comments/' . $private_note);
$corpus[array_key_last($corpus)] += ['method' => 'DELETE', 'headers' => ['Cookie' => $logged_in_cookie], 'wp_nonce_user' => 1, 'wp_nonce_user_action' => 'wp_rest'];
$new_user = ['username' => 'rest_new_user', 'email' => 'rest-new@example.test', 'password' => 'Test-only password 2026!'];
foreach ([
    'rest-user-create-missing' => [null, 0, []],
    'rest-user-create-anonymous' => [null, 0, $new_user],
    'rest-user-create-editor' => [$editor_cookie, $editor_id, $new_user],
    'rest-user-create-invalid-username-password' => [$logged_in_cookie, 1, ['username' => '<bad>', 'password' => 'back\\slash'] + $new_user],
    'rest-user-create-empty-password' => [$logged_in_cookie, 1, ['password' => '0'] + $new_user],
    'rest-user-create-email-schema' => [$logged_in_cookie, 1, ['email' => 'invalid', 'password' => ''] + $new_user],
    'rest-user-create-roles-schema' => [$logged_in_cookie, 1, ['roles' => ['editor', 2]] + $new_user],
    'rest-user-create-unknown-role' => [$logged_in_cookie, 1, ['roles' => 'editor, nonexisting'] + $new_user],
    'rest-user-create-locale' => [$logged_in_cookie, 1, ['locale' => 'unknown_LOCALE'] + $new_user],
    'rest-user-create-duplicate-login' => [$logged_in_cookie, 1, ['username' => get_userdata(1)->user_login] + $new_user],
    'rest-user-create-duplicate-email' => [$logged_in_cookie, 1, ['email' => get_userdata(1)->user_email] + $new_user],
    'rest-user-create-existing-id' => [$logged_in_cookie, 1, ['id' => 1] + $new_user],
] as $case => [$cookie, $user, $body]) {
    $add($case, $base . '/?rest_route=/wp/v2/users');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => (object)$body];
    if ($cookie !== null) {
        $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
    }
}
foreach ([
    'rest-user-update-missing-user' => [99999, null, 0, ['name' => 'Nobody']],
    'rest-user-update-anonymous' => [$editor_id, null, 0, ['name' => 'Anonymous']],
    'rest-user-update-editor-other' => [1, $editor_cookie, $editor_id, ['name' => 'Editor on admin']],
    'rest-user-update-editor-roles' => [$editor_id, $editor_cookie, $editor_id, ['roles' => ['administrator']]],
    'rest-user-update-schema' => [$editor_id, $logged_in_cookie, 1, ['email' => 'invalid', 'password' => '', 'name' => ['x'], 'username' => '<bad>']],
    'rest-user-update-email-taken' => [$editor_id, $logged_in_cookie, 1, ['email' => get_userdata(1)->user_email]],
    'rest-user-update-username' => [$editor_id, $logged_in_cookie, 1, ['username' => 'renamed_editor']],
    'rest-user-update-slug-taken' => [$editor_id, $logged_in_cookie, 1, ['slug' => get_userdata(1)->user_nicename]],
    'rest-user-update-unknown-role' => [$editor_id, $logged_in_cookie, 1, ['roles' => ['author', 'nonexisting']]],
    'rest-user-update-preferences-object-type' => [$editor_id, $logged_in_cookie, 1, ['meta' => ['persisted_preferences' => false]]],
    'rest-user-update-preferences-modified-type' => [$editor_id, $logged_in_cookie, 1, ['meta' => ['persisted_preferences' => ['_modified' => null]]]],
    'rest-user-update-preferences-editor-other' => [1, $editor_cookie, $editor_id, ['meta' => ['persisted_preferences' => ['_modified' => false]]]],
    'rest-user-update-preferences-anonymous' => [$editor_id, null, 0, ['meta' => ['persisted_preferences' => false]]],
    'rest-user-update-preferences-and-profile-schema' => [$editor_id, $logged_in_cookie, 1, ['name' => ['x'], 'meta' => false]],
    'rest-user-update-own-role' => [1, $logged_in_cookie, 1, ['roles' => ['subscriber']]],
] as $case => [$target, $cookie, $user, $body]) {
    $add($case, $base . '/?rest_route=/wp/v2/users/' . $target);
    $corpus[array_key_last($corpus)] += ['method' => 'PUT', 'json' => (object)$body];
    if ($cookie !== null) {
        $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
    }
}
$oembed_proxy = $base . '/?rest_route=/oembed/1.0/proxy';
$oembed_post_url = '&url=' . rawurlencode($base . '/?p=' . $ids['published']);
$oembed_page_url = '&url=' . rawurlencode($base . '/?page_id=' . $ids['page']);
foreach ([
    'rest-oembed-proxy-post' => [$oembed_post_url, $editor_cookie, $editor_id],
    'rest-oembed-proxy-page-xml-format' => [$oembed_page_url . '&format=xml&maxwidth=-320&maxheight=50&discover=false', $logged_in_cookie, 1],
    'rest-oembed-proxy-invalid-format' => [$oembed_post_url . '&format=unknown', $editor_cookie, $editor_id],
    'rest-oembed-proxy-invalid-url-type' => ['&url%5B%5D=x', $editor_cookie, $editor_id],
    'rest-oembed-proxy-missing-url' => ['', $logged_in_cookie, 1],
    'rest-oembed-proxy-missing-url-before-format' => ['&format=unknown', null, 0],
    'rest-oembed-proxy-subscriber' => [$oembed_post_url, $subscriber_cookie, $subscriber->ID],
    'rest-oembed-proxy-anonymous' => [$oembed_post_url, null, 0],
] as $case => [$query, $cookie, $user]) {
    $add($case, $oembed_proxy . $query);
    if ($cookie !== null) {
        $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
    }
}
$add('rest-oembed-embed-local-post', $base . '/?rest_route=/oembed/1.0/embed' . $oembed_post_url);
$block_renderer = $base . '/?rest_route=/wp/v2/block-renderer/';
foreach ([
    'rest-block-renderer-search' => ['core/search&context=edit&attributes%5Blabel%5D=Find&attributes%5BshowLabel%5D=true', $editor_cookie, $editor_id],
    'rest-block-renderer-post-title' => ['core/post-title&context=edit&post_id=' . $ids['published'] . '&attributes%5Blevel%5D=3', $editor_cookie, $editor_id],
    'rest-block-renderer-fields' => ['core/search&context=edit&_fields=unavailable', $editor_cookie, $editor_id],
    'rest-block-renderer-static' => ['core/paragraph&context=edit', $editor_cookie, $editor_id],
    'rest-block-renderer-missing' => ['core/wprs-missing&context=edit&attributes=ignored', $editor_cookie, $editor_id],
    'rest-block-renderer-missing-post' => ['core/search&context=edit&post_id=99999999', $editor_cookie, $editor_id],
    'rest-block-renderer-invalid-attributes' => ['core/search&context=view&attributes%5BshowLabel%5D=wrong&post_id=bad', null, 0],
    'rest-block-renderer-unknown-attribute' => ['core/search&context=edit&attributes%5Bunregistered%5D=ignored', $editor_cookie, $editor_id],
    'rest-block-renderer-subscriber' => ['core/search&context=edit', $subscriber_cookie, $subscriber->ID],
    'rest-block-renderer-subscriber-post' => ['core/post-title&context=edit&post_id=' . $ids['published'], $subscriber_cookie, $subscriber->ID],
    'rest-block-renderer-invalid-post-id' => ['core/search&context=edit&post_id=bad', $editor_cookie, $editor_id],
    'rest-block-renderer-default-context' => ['core/search', $editor_cookie, $editor_id],
    'rest-block-renderer-anonymous' => ['core/search&context=edit', null, 0],
] as $case => [$route, $cookie, $user]) {
    $add($case, $block_renderer . $route);
    if ($cookie !== null) {
        $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
    }
}
$add('rest-block-renderer-post', $block_renderer . 'core/search');
$corpus[array_key_last($corpus)] += [
    'method' => 'POST',
    'headers' => ['Cookie' => $editor_cookie],
    'wp_nonce_user' => $editor_id,
    'wp_nonce_user_action' => 'wp_rest',
    'json' => ['context' => 'edit', 'attributes' => ['label' => 'Find', 'showLabel' => true]],
];
$batch_unknown = ['path' => '/wp/v2/batch-fixture-missing'];
$batch_unparseable = ['path' => 'http://'];
foreach ([
    'missing-requests' => ['validation' => 'invalid'],
    'null-requests' => ['requests' => null],
    'requests-object' => ['requests' => ['item' => $batch_unknown]],
    'requests-scalar' => ['requests' => 'first, second'],
    'requests-empty-list' => ['requests' => " , \t"],
    'requests-at-limit' => ['requests' => array_fill(0, 25, $batch_unknown)],
    'requests-over-limit' => ['requests' => array_fill(0, 26, $batch_unknown)],
    'item-before-size' => ['requests' => array_merge(array_fill(0, 25, $batch_unknown), [false])],
    'missing-path' => ['requests' => [['method' => 'GET']]],
    'invalid-path-type' => ['requests' => [['path' => null]]],
    'invalid-method' => ['requests' => [['path' => '/wp/v2/posts', 'method' => 'GET']]],
    'invalid-body' => ['requests' => [$batch_unknown + ['body' => 'value']]],
    'invalid-header' => ['requests' => [$batch_unknown + ['headers' => ['X-Test' => ['ok', 10]]]]],
    'invalid-headers-object' => ['requests' => [$batch_unknown + ['headers' => true]]],
    'invalid-validation' => ['requests' => [], 'validation' => 'invalid'],
    'invalid-validation-type' => ['requests' => [], 'validation' => null],
    'multiple-schema-errors' => ['validation' => false, 'requests' => [$batch_unknown + ['body' => true]]],
    'unparseable-path' => ['requests' => [$batch_unparseable, $batch_unknown]],
    'unparseable-require-all' => [
        'requests' => [['path' => '/wp/v2/posts', 'body' => ['title' => 'Batch validation']], $batch_unparseable],
        'validation' => 'require-all-validate',
    ],
    'headers-and-empty-body' => [
        'requests' => [$batch_unknown + ['headers' => ['Content-Type' => 'application/json', 'X-Test' => ['a', 'b']], 'body' => '']],
    ],
] as $name => $body) {
    $add('rest-batch-' . $name, $base . '/?rest_route=/batch/v1');
    $corpus[array_key_last($corpus)] += ['method' => 'POST', 'json' => $body];
}
$themes = $base . '/?rest_route=/wp/v2/themes';
// Only the full collection read creates the active theme's global styles
// post. The HTTP runner compares independent GETs in parallel.
foreach ([
    'all' => ['', $logged_in_cookie, 1],
    'both-statuses' => ['&status=inactive,active&_fields=stylesheet,status', $logged_in_cookie, 1],
    'inactive' => ['&status=inactive', $logged_in_cookie, 1],
    'empty-statuses' => ['&status=', $logged_in_cookie, 1],
    'active' => ['&status=active&_fields=stylesheet,status', $editor_cookie, $editor_id],
    'active-item' => ['/twentytwentyfive&_fields=stylesheet,status,theme_supports', $editor_cookie, $editor_id],
    'inactive-item' => ['/twentytwentyfour', $logged_in_cookie, 1],
    'missing-item' => ['/wprs-missing-theme', $logged_in_cookie, 1],
    'decoded-item' => ['/%2574wentytwentyfive&_fields=stylesheet,status', $editor_cookie, $editor_id],
    'inactive-editor' => ['/twentytwentyfour', $editor_cookie, $editor_id],
    'active-subscriber' => ['/twentytwentyfive', $subscriber_cookie, $subscriber->ID],
    'active-anonymous' => ['/twentytwentyfive', null, 0],
    'nested-fields' => ['&_fields=name.rendered,theme_supports.post-formats,status', $logged_in_cookie, 1],
    'support-fields' => ['&status=active&_fields=theme_supports.formats', $editor_cookie, $editor_id],
    'links-only' => ['/twentytwentythree&_fields=_links', $logged_in_cookie, 1],
] as $name => [$suffix, $cookie, $user]) {
    $add('rest-themes-' . $name, $themes . $suffix);
    if ($cookie !== null) {
        $corpus[array_key_last($corpus)] += ['headers' => ['Cookie' => $cookie], 'wp_nonce_user' => $user, 'wp_nonce_user_action' => 'wp_rest'];
    }
}
file_put_contents($args[0], wp_json_encode(['family' => 'smoke', 'reference_version' => get_bloginfo('version'), 'cases' => $corpus], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo count($corpus) . " smoke HTTP cases generated\n";
