<?php
// Harness only: generate the HTTP differential corpus from the fixture itself
// (SPEC.md §11.2), under the settings currently applied to the reference.
// Nothing here is chosen by what the Rust port can already serve.
//
// args: <output file> <variant name> <per-kind limit, 0 = every row>
[$out, $variant, $limit] = [$args[0], $args[1], (int) $args[2]];
$home = untrailingslashit(home_url());
$cases = [];
$seen = [];
$add = static function (string $kind, string $key, string $url) use (&$cases, &$seen, $home, $variant) {
    if (!str_starts_with($url, $home)) { return; }
    $path = substr($url, strlen($home));
    if ($path === '' || $path[0] !== '/') { $path = '/' . $path; }
    $id = "http:$variant:$kind:$key";
    if (isset($seen[$id])) { throw new RuntimeException("Duplicate corpus case $id"); }
    $seen[$id] = true;
    $cases[] = ['id' => $id, 'path' => $path];
};
// Evenly spaced deterministic sample when a kind has more rows than the limit.
$sample = static function (array $rows) use ($limit): array {
    $count = count($rows);
    if ($limit <= 0 || $count <= $limit) { return $rows; }
    $picked = [];
    for ($i = 0; $i < $limit; $i++) { $picked[] = $rows[intdiv($i * $count, $limit)]; }
    return $picked;
};
$paged = static function (string $url, int $page): string {
    global $wp_rewrite;
    if ($wp_rewrite->using_permalinks() && !str_contains($url, '?')) {
        return trailingslashit($url) . 'page/' . $page . '/';
    }
    return add_query_arg('paged', $page, $url);
};
global $wpdb;
$per_page = (int) get_option('posts_per_page');

// Home and its pages.
$add('home', 'index', home_url('/'));
$published = (int) $wpdb->get_var("SELECT COUNT(*) FROM $wpdb->posts WHERE post_type='post' AND post_status='publish'");
$pages = (int) ceil($published / max(1, $per_page));
foreach ($sample(range(2, max(2, $pages + 1))) as $page) { $add('home', "page-$page", $paged(home_url('/'), $page)); }

// Every post, page and attachment, in every status. Unpublished rows are
// requested by ID: the visibility and 404 rules are part of the contract.
$rows = $wpdb->get_results("SELECT ID, post_name, post_type, post_status, post_content, post_password FROM $wpdb->posts
    WHERE post_type IN ('post','page','attachment') AND post_status NOT IN ('auto-draft') ORDER BY ID");
foreach (['post', 'page', 'attachment'] as $type) {
    $typed = array_values(array_filter($rows, static fn($r) => $r->post_type === $type));
    foreach ($sample($typed) as $row) {
        $key = $row->ID . '-' . ($row->post_name !== '' ? $row->post_name : 'unnamed');
        $public = $row->post_status === 'publish' || ($type === 'attachment' && $row->post_status === 'inherit');
        if ($public) {
            $link = $type === 'attachment' ? get_attachment_link($row->ID) : get_permalink($row->ID);
            $add($type, $key, $link);
            $parts = substr_count($row->post_content, '<!--nextpage-->');
            for ($n = 2; $n <= $parts + 2; $n++) {
                // One page past the end is included: it must redirect or 404 as the reference does.
                $base = get_permalink($row->ID);
                $add($type, "$key:part-$n", get_option('permalink_structure') && !str_contains($base, '?')
                    ? trailingslashit($base) . user_trailingslashit((string) $n, 'single_paged') : add_query_arg('page', $n, $base));
                if ($parts === 0) { break; }
            }
            $comments = (int) get_comments_number($row->ID);
            $per = (int) get_option('comments_per_page');
            if (get_option('page_comments') && $comments > $per) {
                for ($n = 1; $n <= (int) ceil($comments / $per); $n++) { $add($type, "$key:comments-$n", get_comments_pagenum_link($n, 0) ? add_query_arg('cpage', $n, get_permalink($row->ID)) : ''); }
            }
            if ($type !== 'attachment' && $comments > 0) { $add('feed', "comments-of-$key", get_post_comments_feed_link($row->ID)); }
        }
        // The raw query form is always requested: canonical redirect or 404.
        $add($type, "$key:by-id", home_url($type === 'page' ? "/?page_id=$row->ID" : ($type === 'attachment' ? "/?attachment_id=$row->ID" : "/?p=$row->ID")));
    }
}

// Every term of the public core taxonomies, with paged archives and feeds.
foreach (['category', 'post_tag', 'post_format'] as $taxonomy) {
    $terms = get_terms(['taxonomy' => $taxonomy, 'hide_empty' => false, 'orderby' => 'term_id']);
    foreach ($sample($terms) as $term) {
        $link = get_term_link($term);
        if (is_wp_error($link)) { continue; }
        $key = "$taxonomy:$term->term_id-$term->slug";
        $add('term', $key, $link);
        for ($page = 2; $page <= min(3, (int) ceil($term->count / max(1, $per_page)) + 1); $page++) { $add('term', "$key:page-$page", $paged($link, $page)); }
        if ($term->count > 0) { $add('feed', "term-$key", get_term_feed_link($term->term_id, $taxonomy)); }
    }
    foreach ($sample(array_slice($terms, 0, 40)) as $term) {
        $query = $taxonomy === 'category' ? "/?cat=$term->term_id" : ($taxonomy === 'post_tag' ? "/?tag=$term->slug" : "/?post_format=" . str_replace('post-format-', '', $term->slug));
        $add('term', "$taxonomy:$term->term_id-$term->slug:by-query", home_url($query));
    }
}

// Every user: author archive, feed and the ?author= form.
$users = get_users(['orderby' => 'ID', 'fields' => ['ID', 'user_nicename']]);
foreach ($sample($users) as $user) {
    $key = "$user->ID-$user->user_nicename";
    $add('author', $key, get_author_posts_url($user->ID));
    $add('author', "$key:page-2", $paged(get_author_posts_url($user->ID), 2));
    $add('author', "$key:by-id", home_url("/?author=$user->ID"));
    if (count_user_posts($user->ID) > 0) { $add('feed', "author-$key", get_author_feed_link($user->ID)); }
}

// Every year, month and day that has a published post.
$dates = $wpdb->get_col("SELECT DISTINCT DATE(post_date) FROM $wpdb->posts WHERE post_type='post' AND post_status='publish' ORDER BY 1");
$years = $months = [];
foreach ($dates as $date) {
    [$y, $m, $d] = array_map('intval', explode('-', $date));
    $years[$y] = true;
    $months["$y-$m"] = [$y, $m];
}
foreach ($sample(array_keys($years)) as $y) {
    $add('date', "year-$y", get_year_link($y));
    $add('date', "year-$y:page-2", $paged(get_year_link($y), 2));
    $add('date', "year-$y:by-query", home_url("/?m=$y"));
}
foreach ($sample(array_values($months)) as [$y, $m]) {
    $add('date', sprintf('month-%d-%02d', $y, $m), get_month_link($y, $m));
    $add('date', sprintf('month-%d-%02d:by-query', $y, $m), home_url(sprintf('/?m=%d%02d', $y, $m)));
}
foreach ($sample($dates) as $date) {
    [$y, $m, $d] = array_map('intval', explode('-', $date));
    $add('date', "day-$date", get_day_link($y, $m, $d));
}

// Search: hits, misses, multiple words, quoting, markup and an empty term.
foreach (['hit' => 'the', 'miss' => 'zzzwprsnomatchzzz', 'words' => 'hello world', 'quoted' => '"sample page"',
          'exclude' => 'post -sample', 'markup' => '<b>bold</b>', 'unicode' => 'café', 'empty' => '', 'long' => str_repeat('a', 300)] as $key => $term) {
    $add('search', $key, home_url('/?s=' . rawurlencode($term)));
}
$add('search', 'page-2', $paged(home_url('/?s=the'), 2));
$add('search', 'feed', home_url('/?s=the&feed=rss2'));

// Feeds in every format, sitemaps, robots and other entry points.
foreach (['rss2', 'atom', 'rdf', 'rss'] as $feed) {
    $add('feed', "posts-$feed", get_feed_link($feed));
    $add('feed', "comments-$feed", get_feed_link("comments_$feed"));
    $add('feed', "posts-$feed:by-query", home_url("/?feed=$feed"));
}
$add('sitemap', 'index', home_url('/wp-sitemap.xml'));
$add('sitemap', 'index:by-query', home_url('/?sitemap=index'));
$add('sitemap', 'stylesheet', home_url('/wp-sitemap.xsl'));
$add('sitemap', 'index-stylesheet', home_url('/wp-sitemap-index.xsl'));
foreach (['posts-post-1', 'posts-post-2', 'posts-page-1', 'taxonomies-category-1', 'taxonomies-post_tag-1', 'users-1', 'posts-post-999', 'nothing-here-1'] as $map) {
    $add('sitemap', $map, home_url("/wp-sitemap-$map.xml"));
}
$add('entry', 'robots', home_url('/robots.txt'));
$add('entry', 'favicon', home_url('/favicon.ico'));
$add('entry', 'login', home_url('/wp-login.php'));
$add('entry', 'admin-anonymous', home_url('/wp-admin/'));
$add('entry', 'comments-post-get', home_url('/wp-comments-post.php'));
$add('entry', 'trackback-get', home_url('/wp-trackback.php'));
$add('entry', 'opml', home_url('/wp-links-opml.php'));
// wp-cron.php is left out: it runs scheduled events and writes to the
// database, so it belongs with the write-path state tests (SPEC.md §11.4).
foreach (['index' => '/', 'posts' => '/wp/v2/posts', 'posts-page-2' => '/wp/v2/posts&page=2', 'pages' => '/wp/v2/pages',
          'categories' => '/wp/v2/categories', 'tags' => '/wp/v2/tags', 'users' => '/wp/v2/users', 'comments' => '/wp/v2/comments',
          'media' => '/wp/v2/media', 'types' => '/wp/v2/types', 'taxonomies' => '/wp/v2/taxonomies', 'statuses' => '/wp/v2/statuses',
          'search' => '/wp/v2/search&search=the', 'missing' => '/wp/v2/nothing'] as $key => $route) {
    $add('rest', $key, home_url('/?rest_route=' . $route));
}
$add('rest', 'pretty-index', home_url('/wp-json/'));
$add('rest', 'pretty-posts', home_url('/wp-json/wp/v2/posts'));

// Not found, malformed and canonical-redirect-triggering requests.
foreach ([
    'missing-path' => '/no-such-page-wprs/', 'missing-deep' => '/no/such/deep/path/', 'missing-post' => '/?p=999999999',
    'missing-page' => '/?page_id=999999999', 'missing-cat' => '/?cat=999999999', 'missing-tag' => '/?tag=zzz-wprs-none',
    'missing-author' => '/?author=999999999', 'missing-year' => '/?m=1999', 'missing-name' => '/?name=zzz-wprs-none',
    'missing-php' => '/missing.php', 'missing-feed' => '/?feed=nothing', 'missing-asset' => '/wp-content/uploads/none.png',
] as $key => $path) { $add('notfound', $key, $home . $path); }
foreach ([
    'p-letters' => '/?p=abc', 'p-negative' => '/?p=-1', 'p-array' => '/?p[]=1', 'paged-negative' => '/?paged=-1',
    'paged-huge' => '/?paged=999999', 'paged-letters' => '/?paged=x', 'm-month-13' => '/?m=202413', 'm-letters' => '/?m=abcd',
    'bad-utf8' => '/%ff%fe/', 'bad-utf8-query' => '/?s=%ff%fe', 'nul' => '/?s=%00', 'double-slash' => '//',
    'double-slash-path' => '//no-such//page//', 'dot-segments' => '/a/../b/./c/', 'encoded-slash' => '/a%2Fb/',
    'long-query' => '/?' . str_repeat('x=1&', 200), 'many-vars' => '/?p=1&page_id=2&cat=1&author=1&s=a&feed=rss2',
    'orderby' => '/?orderby=title&order=asc', 'order-bad' => '/?orderby=nothing&order=sideways', 'year-bad' => '/?year=99999',
    'monthnum-bad' => '/?year=2020&monthnum=13', 'day-bad' => '/?year=2020&monthnum=2&day=31', 'cat-list' => '/?cat=1,2,-3',
    'tag-and' => '/?tag=one+two', 'tag-or' => '/?tag=one,two', 'post-type-bad' => '/?post_type=nothing', 'preview' => '/?p=1&preview=true',
    'error-var' => '/?error=404', 'embed' => '/?p=1&embed=true', 'tb' => '/?p=1&tb=1', 'replytocom' => '/?p=1&replytocom=1',
    'static-missing' => '/wp-includes/js/none.js', 'traversal' => '/wp-content/../wprs.toml', 'php-source' => '/wp-config.php',
] as $key => $path) { $add('malformed', $key, $home . $path); }
$first = $wpdb->get_row("SELECT ID, post_name FROM $wpdb->posts WHERE post_type='post' AND post_status='publish' ORDER BY ID LIMIT 1");
$first_page = $wpdb->get_row("SELECT ID, post_name FROM $wpdb->posts WHERE post_type='page' AND post_status='publish' ORDER BY ID LIMIT 1");
$canonical = [
    'index-php' => '/index.php', 'index-php-slash' => '/index.php/', 'page-1' => '/page/1/', 'paged-1' => '/?paged=1',
    'feed-query' => '/?feed=rss2', 'feed-path' => '/feed', 'feed-rss2-path' => '/feed/rss2/', 'comments-feed' => '/comments/feed',
    'uppercase' => '/INDEX.PHP', 'trailing-query' => '/?', 'name-query' => $first ? "/?name=$first->post_name" : '/?name=x',
    'pagename-query' => $first_page ? "/?pagename=$first_page->post_name" : '/?pagename=x',
    'post-no-slash' => $first ? untrailingslashit(substr(get_permalink($first->ID), strlen($home))) : '/x',
    'post-extra-slash' => $first ? substr(get_permalink($first->ID), strlen($home)) . '/' : '/x//',
    'post-upper' => $first ? strtoupper(substr(get_permalink($first->ID), strlen($home))) : '/X',
    'post-prefix-guess' => $first ? '/' . substr($first->post_name, 0, max(3, strlen($first->post_name) - 2)) : '/x',
    'author-name-query' => '/?author_name=' . ($users ? $users[0]->user_nicename : 'x'),
    'category-name-query' => '/?category_name=uncategorized', 'year-query' => '/?year=' . ($dates ? substr($dates[0], 0, 4) : '2020'),
    'www-style-path' => '/wp-admin', 'login-path' => '/login', 'admin-path' => '/admin', 'dashboard-path' => '/dashboard',
];
foreach ($canonical as $key => $path) { $add('canonical', $key, $home . ($path === '' ? '/' : $path)); }

file_put_contents($out, wp_json_encode(['variant' => $variant, 'reference_version' => get_bloginfo('version'),
    'limit' => $limit, 'cases' => $cases], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n");
echo count($cases) . " HTTP cases generated for variant $variant\n";
