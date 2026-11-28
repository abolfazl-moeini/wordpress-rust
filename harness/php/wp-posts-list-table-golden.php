<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/screen.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
require_once ABSPATH . 'wp-admin/includes/post.php';
require_once ABSPATH . 'wp-admin/includes/taxonomy.php';
require_once ABSPATH . 'wp-admin/includes/list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-posts-list-table.php';

function wprs_plt_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_plt_wire($key), wprs_plt_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_plt_norm($html) {
    $html = preg_replace('/_wpnonce=[0-9a-f]+/', '_wpnonce=NONCE', $html);
    $html = preg_replace('/name="_inline_edit" value="[0-9a-f]+"/', 'name="_inline_edit" value="NONCE"', $html);
    return $html;
}

// Deterministic harness state controlled per operation (zero DB writes).
$GLOBALS['wprs_plt_state'] = [
    'user_posts_count' => null,
    'sticky_posts_option' => null,
    'sticky_posts_count' => null,
    'post_counts' => null,
    'user_setting_mode' => 'list',
    'months' => null,
    'categories' => null,
    'used_formats' => null,
    'dropdown_users' => null,
    'pages' => null,
    'page_templates' => null,
    'caps_override' => null,
    'post_caps' => [],
    'pending_comments' => [],
    'post_locks' => [],
    'password_required' => [],
    'posts_pre_query' => null,
    'query_found_posts' => 0,
    'query_orderby' => null,
    'show_on_front' => 'posts',
    'page_on_front' => 0,
    'page_for_posts' => 0,
    'post_terms' => [],
    'post_formats' => [],
    'hidden_columns' => [],
];
$wprs_plt_state =& $GLOBALS['wprs_plt_state'];

wp_set_current_user(1);

add_filter('admin_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/wp-admin/' . ltrim((string) $path, '/');
}, 9999, 2);

add_filter('home_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/' . ltrim((string) $path, '/');
}, 9999, 2);

add_filter('site_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/' . ltrim((string) $path, '/');
}, 9999, 2);

add_filter('pre_option_permalink_structure', function () {
    return '';
}, 9999);

add_filter('pre_option_show_on_front', function () use (&$wprs_plt_state) {
    return $wprs_plt_state['show_on_front'];
}, 9999);

add_filter('pre_option_page_on_front', function () use (&$wprs_plt_state) {
    return $wprs_plt_state['page_on_front'];
}, 9999);

add_filter('pre_option_page_for_posts', function () use (&$wprs_plt_state) {
    return $wprs_plt_state['page_for_posts'];
}, 9999);

add_filter('pre_option_sticky_posts', function () use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['sticky_posts_option']) {
        return $wprs_plt_state['sticky_posts_option'];
    }
    return [];
}, 9999);

add_filter('query', function ($query) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['user_posts_count'] && str_contains($query, 'SELECT COUNT( 1 )') && str_contains($query, 'AND post_author =')) {
        return 'SELECT ' . (int) $wprs_plt_state['user_posts_count'];
    }
    if (null !== $wprs_plt_state['sticky_posts_count'] && str_contains($query, 'SELECT COUNT( 1 )') && str_contains($query, 'AND ID IN (')) {
        return 'SELECT ' . (int) $wprs_plt_state['sticky_posts_count'];
    }
    if (str_contains($query, "comment_approved = '0'") && str_contains($query, 'GROUP BY comment_post_ID')) {
        if (empty($wprs_plt_state['pending_comments'])) {
            return 'SELECT 0 AS comment_post_ID, 0 AS num_comments WHERE 1=0';
        }
        $parts = [];
        foreach ($wprs_plt_state['pending_comments'] as $pid => $cnt) {
            $parts[] = 'SELECT ' . (int) $pid . ' AS comment_post_ID, ' . (int) $cnt . ' AS num_comments';
        }
        return implode(' UNION ALL ', $parts);
    }
    return $query;
}, 9999);

add_filter('wp_count_posts', function ($counts) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['post_counts']) {
        $obj = new stdClass();
        foreach (get_post_stati() as $s) {
            $obj->$s = (int) ($wprs_plt_state['post_counts'][$s] ?? 0);
        }
        return $obj;
    }
    return $counts;
}, 9999);

add_filter('get_user_option_user-settings', function () use (&$wprs_plt_state) {
    return 'posts_list_mode=' . $wprs_plt_state['user_setting_mode'];
}, 9999);

add_filter('pre_months_dropdown_query', function ($months) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['months']) {
        return array_map(fn($m) => (object) ['year' => (int) $m['year'], 'month' => (int) $m['month']], $wprs_plt_state['months']);
    }
    return [];
}, 9999);

add_filter('terms_pre_query', function ($terms, $query) use (&$wprs_plt_state) {
    $taxes = (array) ($query->query_vars['taxonomy'] ?? []);
    if (in_array('category', $taxes, true) && null !== $wprs_plt_state['categories']) {
        $list = $wprs_plt_state['categories'];
        usort($list, fn($a, $b) => strcasecmp($a['name'], $b['name']));
        return array_map(function ($t) {
            return new WP_Term((object) [
                'term_id' => (int) $t['term_id'],
                'name' => $t['name'],
                'slug' => $t['slug'],
                'term_group' => 0,
                'term_taxonomy_id' => (int) $t['term_id'],
                'taxonomy' => 'category',
                'description' => '',
                'parent' => (int) ($t['parent'] ?? 0),
                'count' => 1,
                'filter' => 'raw',
            ]);
        }, $list);
    }
    if (in_array('post_format', $taxes, true) && null !== $wprs_plt_state['used_formats']) {
        $out = [];
        foreach ($wprs_plt_state['used_formats'] as $idx => $slug) {
            $out[] = new WP_Term((object) [
                'term_id' => 500 + $idx,
                'name' => $slug,
                'slug' => 'post-format-' . $slug,
                'term_group' => 0,
                'term_taxonomy_id' => 500 + $idx,
                'taxonomy' => 'post_format',
                'description' => '',
                'parent' => 0,
                'count' => 1,
                'filter' => 'raw',
            ]);
        }
        return $out;
    }
    return $terms;
}, 9999, 2);

add_filter('get_the_terms', function ($terms, $post_id, $taxonomy) use (&$wprs_plt_state) {
    if (isset($wprs_plt_state['post_terms'][$post_id])) {
        if ('post_format' === $taxonomy && !empty($wprs_plt_state['post_formats'][$post_id])) {
            $fmt = $wprs_plt_state['post_formats'][$post_id];
            return [new WP_Term((object) [
                'term_id' => 600,
                'name' => $fmt,
                'slug' => 'post-format-' . $fmt,
                'taxonomy' => 'post_format',
                'filter' => 'raw',
            ])];
        }
        $list = $wprs_plt_state['post_terms'][$post_id][$taxonomy] ?? null;
        if (null === $list || empty($list)) {
            return false;
        }
        return array_map(fn($t) => new WP_Term((object) [
            'term_id' => (int) $t['term_id'],
            'name' => $t['name'],
            'slug' => $t['slug'],
            'taxonomy' => $taxonomy,
            'filter' => 'raw',
        ]), $list);
    }
    return $terms;
}, 9999, 3);

add_filter('get_post_metadata', function ($val, $object_id, $meta_key, $single) use (&$wprs_plt_state) {
    if ('_edit_lock' === $meta_key && isset($wprs_plt_state['post_locks'][$object_id])) {
        $uid = (int) $wprs_plt_state['post_locks'][$object_id];
        if ($uid > 0) {
            $lock = time() . ':' . $uid;
            return $single ? $lock : [$lock];
        }
        return $single ? '' : [];
    }
    if ('_wp_page_template' === $meta_key && $object_id >= 90000) {
        $p = wp_cache_get($object_id, 'posts');
        $tpl = ($p && !empty($p->page_template)) ? $p->page_template : '';
        return $single ? $tpl : [$tpl];
    }
    if ('_customize_changeset_uuid' === $meta_key && $object_id >= 90000) {
        return $single ? '' : [];
    }
    if ('_thumbnail_id' === $meta_key && $object_id >= 90000) {
        return $single ? '' : [];
    }
    return $val;
}, 9999, 4);

add_filter('post_password_required', function ($req, $post) use (&$wprs_plt_state) {
    if ($post && isset($wprs_plt_state['password_required'][$post->ID])) {
        return (bool) $wprs_plt_state['password_required'][$post->ID];
    }
    return $req;
}, 9999, 2);

add_filter('get_avatar', function ($avatar, $id_or_email, $size) {
    $uid = is_numeric($id_or_email) ? (int) $id_or_email : 1;
    return "<img alt='' src='http://127.0.0.1:8889/avatar/{$uid}.png' class='avatar avatar-{$size} photo' height='{$size}' width='{$size}' />";
}, 9999, 3);

add_filter('user_has_cap', function ($allcaps, $caps, $args) use (&$wprs_plt_state) {
    $cap_req = $args[0] ?? '';
    $obj_id = isset($args[2]) ? (int) $args[2] : 0;
    if ($obj_id && isset($wprs_plt_state['post_caps'][$cap_req . ':' . $obj_id])) {
        $allowed = (bool) $wprs_plt_state['post_caps'][$cap_req . ':' . $obj_id];
        foreach ($caps as $c) {
            $allcaps[$c] = $allowed;
        }
        $allcaps[$cap_req] = $allowed;
        return $allcaps;
    }
    if (null !== $wprs_plt_state['caps_override']) {
        foreach ($wprs_plt_state['caps_override'] as $c => $allowed) {
            $allcaps[$c] = (bool) $allowed;
        }
    }
    return $allcaps;
}, 9999, 3);

add_filter('hidden_columns', function () use (&$wprs_plt_state) {
    return $wprs_plt_state['hidden_columns'];
}, 9999);

add_filter('posts_pre_query', function ($posts, $query) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['posts_pre_query']) {
        $query->found_posts = (int) $wprs_plt_state['query_found_posts'];
        if (null !== $wprs_plt_state['query_orderby']) {
            $query->query['orderby'] = $wprs_plt_state['query_orderby'];
        }
        return $wprs_plt_state['posts_pre_query'];
    }
    return $posts;
}, 9999, 2);

add_filter('users_pre_query', function ($results, $query) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['dropdown_users']) {
        return array_map(fn($u) => (object) [
            'ID' => (int) $u['id'],
            'user_login' => $u['login'],
            'display_name' => $u['display_name'],
        ], $wprs_plt_state['dropdown_users']);
    }
    return $results;
}, 9999, 2);

add_filter('get_pages', function ($pages) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['pages']) {
        return $wprs_plt_state['pages'];
    }
    return $pages;
}, 9999);

add_filter('theme_page_templates', function ($templates) use (&$wprs_plt_state) {
    if (null !== $wprs_plt_state['page_templates']) {
        // WP stores file => label in theme_page_templates, then get_page_templates flips it.
        return array_flip($wprs_plt_state['page_templates']);
    }
    return $templates;
}, 9999);

add_filter('wp_is_large_user_count', '__return_false', 9999);

function wprs_plt_make_post($d) {
    global $wprs_plt_state;
    $id = (int) ($d['ID'] ?? 1);
    $date = $d['post_date'] ?? '2020-05-10 14:25:30';
    $date_gmt = $d['post_date_gmt'] ?? $date;
    $obj = (object) [
        'ID' => $id,
        'post_author' => (string) ($d['post_author'] ?? 1),
        'post_date' => $date,
        'post_date_gmt' => $date_gmt,
        'post_content' => $d['post_content'] ?? '',
        'post_title' => $d['post_title'] ?? '',
        'post_excerpt' => $d['post_excerpt'] ?? '',
        'post_status' => $d['post_status'] ?? 'publish',
        'comment_status' => $d['comment_status'] ?? 'open',
        'ping_status' => $d['ping_status'] ?? 'open',
        'post_password' => $d['post_password'] ?? '',
        'post_name' => $d['post_name'] ?? '',
        'to_ping' => '',
        'pinged' => '',
        'post_modified' => $date,
        'post_modified_gmt' => $date_gmt,
        'post_content_filtered' => '',
        'post_parent' => (int) ($d['post_parent'] ?? 0),
        'guid' => '',
        'menu_order' => (int) ($d['menu_order'] ?? 0),
        'post_type' => $d['post_type'] ?? 'post',
        'post_mime_type' => '',
        'comment_count' => (string) ($d['comment_count'] ?? 0),
        'filter' => 'raw',
        'page_template' => $d['page_template'] ?? '',
    ];
    $wp_post = new WP_Post($obj);
    wp_cache_set($id, $obj, 'posts');
    $wprs_plt_state['post_locks'][$id] = (int) ($d['lock_user_id'] ?? 0);
    $wprs_plt_state['password_required'][$id] = (bool) ($d['password_required'] ?? false);
    $wprs_plt_state['post_terms'][$id] = $d['terms'] ?? [];
    if (!empty($d['post_format'])) {
        $wprs_plt_state['post_formats'][$id] = $d['post_format'];
    } else {
        unset($wprs_plt_state['post_formats'][$id]);
    }
    // Prime term relationship caches so get_inline_data doesn't query DB.
    foreach (['category', 'post_tag', 'wprs_genre'] as $tx) {
        $tlist = $d['terms'][$tx] ?? [];
        $ids = array_map(fn($t) => (int) $t['term_id'], $tlist);
        wp_cache_set($id, $ids, $tx . '_relationships');
        foreach ($tlist as $t) {
            wp_cache_set((int) $t['term_id'], (object) [
                'term_id' => (int) $t['term_id'],
                'name' => $t['name'],
                'slug' => $t['slug'],
                'term_group' => 0,
                'term_taxonomy_id' => (int) $t['term_id'],
                'taxonomy' => $tx,
                'description' => '',
                'parent' => (int) ($t['parent'] ?? 0),
                'count' => 1,
            ], 'terms');
        }
    }
    if (!empty($d['sticky'])) {
        $wprs_plt_state['sticky_posts_option'] = array_values(array_unique(array_merge($wprs_plt_state['sticky_posts_option'] ?? [], [$id])));
    }
    return $wp_post;
}

function wprs_plt_prime_users($users = null) {
    if (null === $users) {
        $users = [
            ['id' => 1, 'login' => 'wprs_admin', 'display_name' => 'wprs_admin'],
            ['id' => 2, 'login' => 'wprs_editor', 'display_name' => 'Editor Two'],
        ];
    }
    // Clear 999 cache
    wp_cache_delete(999, 'users');
    foreach ($users as $u) {
        $obj = (object) [
            'ID' => (string) $u['id'],
            'user_login' => $u['login'],
            'user_nicename' => $u['login'],
            'user_email' => $u['login'] . '@example.com',
            'user_url' => '',
            'user_registered' => '2020-01-01 00:00:00',
            'user_activation_key' => '',
            'user_status' => '0',
            'display_name' => $u['display_name'],
        ];
        wp_cache_set((int) $u['id'], $obj, 'users');
    }
}

function wprs_plt_make_screen($screen_id, $post_type) {
    $screen = WP_Screen::get($screen_id);
    $screen->post_type = $post_type;
    $screen->base = 'edit';
    return $screen;
}

function wprs_plt_reset_state() {
    global $wprs_plt_state;
    $wprs_plt_state['user_posts_count'] = 0;
    $wprs_plt_state['sticky_posts_option'] = [];
    $wprs_plt_state['sticky_posts_count'] = 0;
    $wprs_plt_state['post_counts'] = null;
    $wprs_plt_state['user_setting_mode'] = 'list';
    $wprs_plt_state['months'] = [];
    $wprs_plt_state['categories'] = [];
    $wprs_plt_state['used_formats'] = [];
    $wprs_plt_state['dropdown_users'] = [];
    $wprs_plt_state['pages'] = [];
    $wprs_plt_state['page_templates'] = [];
    $wprs_plt_state['caps_override'] = null;
    $wprs_plt_state['post_caps'] = [];
    $wprs_plt_state['pending_comments'] = [];
    $wprs_plt_state['post_locks'] = [];
    $wprs_plt_state['password_required'] = [];
    $wprs_plt_state['posts_pre_query'] = null;
    $wprs_plt_state['query_found_posts'] = 0;
    $wprs_plt_state['query_orderby'] = null;
    $wprs_plt_state['show_on_front'] = 'posts';
    $wprs_plt_state['page_on_front'] = 0;
    $wprs_plt_state['page_for_posts'] = 0;
    $wprs_plt_state['post_terms'] = [];
    $wprs_plt_state['post_formats'] = [];
    $wprs_plt_state['hidden_columns'] = [];
    $_GET = [];
    $_REQUEST = [];
    $GLOBALS['mode'] = 'list';
    $GLOBALS['cat'] = 0;
    $GLOBALS['locked_post_status'] = '';
    $GLOBALS['avail_post_stati'] = ['publish', 'future', 'draft', 'pending', 'private', 'trash'];
    $GLOBALS['per_page'] = 20;
    $GLOBALS['wp_column_headers'] = [];
    $_COOKIE['wp-settings-1'] = 'posts_list_mode=list';
    $GLOBALS['_updated_user_settings'] = null;
    for ($pid = 90001; $pid <= 90320; $pid++) {
        wp_cache_delete($pid, 'posts');
    }
    wprs_plt_prime_users();
}

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    wprs_plt_reset_state();
    $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-post', 'post')]);
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;

        if ('construct' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $sid = $op[2];
            $wprs_plt_state['user_posts_count'] = (int) $op[3];
            $wprs_plt_state['sticky_posts_option'] = $op[4];
            $wprs_plt_state['sticky_posts_count'] = (int) $op[5];
            if (!$op[6]) {
                $wprs_plt_state['caps_override'] = ['edit_others_posts' => false, 'edit_others_pages' => false];
            }
            $_REQUEST = $op[7] ?? [];
            $_GET = [];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen($sid, $pt)]);
            $rp_u = new ReflectionProperty(WP_Posts_List_Table::class, 'user_posts_count');
            $rp_u->setAccessible(true);
            $rp_s = new ReflectionProperty(WP_Posts_List_Table::class, 'sticky_posts_count');
            $rp_s->setAccessible(true);
            $res = [
                'user_posts_count' => $rp_u->getValue($table),
                'sticky_posts_count' => $rp_s->getValue($table),
                'get_author' => $_GET['author'] ?? null,
            ];
        } elseif ('set_hierarchical_display' === $fn) {
            $table->set_hierarchical_display((bool) $op[1]);
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'hierarchical_display');
            $rp->setAccessible(true);
            $res = (bool) $rp->getValue($table);
        } elseif ('ajax_user_can' === $fn) {
            $wprs_plt_state['caps_override'] = $op[1] ? null : ['edit_posts' => false, 'edit_pages' => false];
            $res = $table->ajax_user_can();
            $wprs_plt_state['caps_override'] = null;
        } elseif ('prepare_items' === $fn) {
            wprs_plt_reset_state();
            $opts = $op[1];
            $pt = $opts['post_type'] ?? 'post';
            $wprs_plt_state['user_posts_count'] = (int) ($opts['user_posts_count'] ?? 0);
            $sticky_cnt = (int) ($opts['sticky_posts_count'] ?? 0);
            $wprs_plt_state['sticky_posts_option'] = $sticky_cnt > 0 ? [1] : [];
            $wprs_plt_state['sticky_posts_count'] = $sticky_cnt;
            $wprs_plt_state['user_setting_mode'] = $opts['user_setting_mode'] ?? 'list';
            $_COOKIE['wp-settings-1'] = 'posts_list_mode=' . $wprs_plt_state['user_setting_mode'];
            if (!empty($opts['mode_req'])) {
                $_REQUEST['mode'] = $opts['mode_req'];
            }
            if (isset($opts['paged'])) {
                $_REQUEST['paged'] = $opts['paged'];
            }
            if (isset($opts['post_status'])) {
                $_REQUEST['post_status'] = $opts['post_status'];
            }
            if (!empty($opts['show_sticky'])) {
                $_REQUEST['show_sticky'] = 1;
            }
            if (isset($opts['get_author'])) {
                $_GET['author'] = (int) $opts['get_author'];
            }
            if (isset($opts['post_counts'])) {
                $wprs_plt_state['post_counts'] = $opts['post_counts'];
            }
            $posts = [];
            for ($i = 0; $i < (int) ($opts['post_count'] ?? 0); $i++) {
                $posts[] = wprs_plt_make_post(['ID' => 90001 + $i, 'post_type' => $pt]);
            }
            $wprs_plt_state['posts_pre_query'] = $posts;
            $wprs_plt_state['query_found_posts'] = (int) ($opts['found_posts'] ?? 0);
            $wprs_plt_state['query_orderby'] = $opts['orderby'] ?? '';
            $cb = null;
            if (isset($opts['filter_per_page'])) {
                $fp = (int) $opts['filter_per_page'];
                $cb = function () use ($fp) { return $fp; };
                add_filter('edit_posts_per_page', $cb, 10, 2);
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $table->prepare_items();
            if ($cb) {
                remove_filter('edit_posts_per_page', $cb, 10);
            }
            $rp_h = new ReflectionProperty(WP_Posts_List_Table::class, 'hierarchical_display');
            $rp_h->setAccessible(true);
            $rp_t = new ReflectionProperty(WP_Posts_List_Table::class, 'is_trash');
            $rp_t->setAccessible(true);
            $res = [
                'mode' => $GLOBALS['mode'],
                'hierarchical' => (bool) $rp_h->getValue($table),
                'is_trash' => (bool) $rp_t->getValue($table),
                'total_items' => $table->get_pagination_arg('total_items'),
                'per_page' => $table->get_pagination_arg('per_page'),
            ];
        } elseif ('has_items' === $fn) {
            $cnt = (int) $op[1];
            $posts = [];
            for ($i = 0; $i < $cnt; $i++) {
                $posts[] = wprs_plt_make_post(['ID' => 90001 + $i]);
            }
            $GLOBALS['wp_query'] = new WP_Query();
            $GLOBALS['wp_query']->posts = $posts;
            $GLOBALS['wp_query']->post_count = count($posts);
            $GLOBALS['wp_query']->current_post = -1;
            $res = $table->has_items();
        } elseif ('no_items' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            if (null !== $op[2]) {
                $_REQUEST['post_status'] = $op[2];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            ob_start();
            $table->no_items();
            $res = ob_get_clean();
        } elseif ('is_base_request' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $_GET = $op[2] ?? [];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rm = new ReflectionMethod($table, 'is_base_request');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('get_edit_link' === $fn) {
            $rm = new ReflectionMethod($table, 'get_edit_link');
            $rm->setAccessible(true);
            $res = $rm->invoke($table, $op[1], $op[2], $op[3]);
        } elseif ('get_views' === $fn) {
            wprs_plt_reset_state();
            $opts = $op[1];
            $pt = $opts['post_type'] ?? 'post';
            $GLOBALS['locked_post_status'] = $opts['locked'] ?? '';
            $wprs_plt_state['post_counts'] = $opts['post_counts'] ?? [];
            $wprs_plt_state['user_posts_count'] = (int) ($opts['user_posts_count'] ?? 0);
            $sc = (int) ($opts['sticky_posts_count'] ?? 0);
            $wprs_plt_state['sticky_posts_option'] = $sc > 0 ? [1] : [];
            $wprs_plt_state['sticky_posts_count'] = $sc;
            $_GET = $opts['get'] ?? [];
            $_REQUEST = $opts['request'] ?? [];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rm = new ReflectionMethod($table, 'get_views');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('get_bulk_actions' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $caps = [];
            if (!$op[3]) {
                $caps['edit_posts'] = false;
                $caps['edit_pages'] = false;
            }
            if (!$op[4]) {
                $caps['delete_posts'] = false;
                $caps['delete_pages'] = false;
            }
            $wprs_plt_state['caps_override'] = $caps;
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'is_trash');
            $rp->setAccessible(true);
            $rp->setValue($table, (bool) $op[2]);
            $rm = new ReflectionMethod($table, 'get_bulk_actions');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('current_action' === $fn) {
            $_REQUEST = $op[1] ?? [];
            $res = $table->current_action();
        } elseif ('get_table_classes' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $GLOBALS['mode'] = $op[2];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rm = new ReflectionMethod($table, 'get_table_classes');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('get_columns' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            if (null !== $op[2]) {
                $_REQUEST['post_status'] = $op[2];
            }
            $cbs = [];
            if (!empty($op[3])) {
                $cb1 = function ($taxes) {
                    return array_filter($taxes, fn($t) => 'post_tag' !== $t);
                };
                $cb2 = function ($cols) {
                    $cols['custom_p'] = 'Custom P';
                    return $cols;
                };
                $cb3 = function ($cols) {
                    $cols['custom_pg'] = 'Custom Pg';
                    return $cols;
                };
                $cb4 = function ($cols) {
                    $cols['custom_dyn'] = 'Dyn';
                    return $cols;
                };
                add_filter("manage_taxonomies_for_{$pt}_columns", $cb1, 10, 2);
                add_filter('manage_posts_columns', $cb2, 10, 2);
                add_filter('manage_pages_columns', $cb3, 10, 1);
                add_filter("manage_{$pt}_posts_columns", $cb4, 10, 1);
                $cbs = [
                    ["manage_taxonomies_for_{$pt}_columns", $cb1],
                    ['manage_posts_columns', $cb2],
                    ['manage_pages_columns', $cb3],
                    ["manage_{$pt}_posts_columns", $cb4],
                ];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $res = $table->get_columns();
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
        } elseif ('get_sortable_columns' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            if (null !== $op[2]) {
                $_GET['orderby'] = $op[2];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rm = new ReflectionMethod($table, 'get_sortable_columns');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('get_default_primary_column_name' === $fn) {
            $rm = new ReflectionMethod($table, 'get_default_primary_column_name');
            $rm->setAccessible(true);
            $res = $rm->invoke($table);
        } elseif ('categories_dropdown' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $wprs_plt_state['categories'] = $op[2];
            $GLOBALS['cat'] = (int) $op[3];
            $cb = null;
            if (!empty($op[4])) {
                $cb = '__return_true';
                add_filter('disable_categories_dropdown', $cb, 10, 2);
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rm = new ReflectionMethod($table, 'categories_dropdown');
            $rm->setAccessible(true);
            ob_start();
            $rm->invoke($table, $pt);
            $res = ob_get_clean();
            if ($cb) {
                remove_filter('disable_categories_dropdown', $cb, 10);
            }
        } elseif ('formats_dropdown' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $wprs_plt_state['used_formats'] = $op[3];
            if (!empty($op[4])) {
                $_GET['post_format'] = $op[4];
            }
            $cb = null;
            if (!empty($op[5])) {
                $cb = '__return_true';
                add_filter('disable_formats_dropdown', $cb, 10, 2);
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'is_trash');
            $rp->setAccessible(true);
            $rp->setValue($table, (bool) $op[2]);
            $rm = new ReflectionMethod($table, 'formats_dropdown');
            $rm->setAccessible(true);
            ob_start();
            $rm->invoke($table, $pt);
            $res = ob_get_clean();
            if ($cb) {
                remove_filter('disable_formats_dropdown', $cb, 10);
            }
        } elseif ('extra_tablenav' === $fn) {
            wprs_plt_reset_state();
            $opts = $op[1];
            $pt = $opts['post_type'] ?? 'post';
            $which = $opts['which'] ?? 'top';
            $wprs_plt_state['months'] = $opts['months'] ?? [];
            $wprs_plt_state['categories'] = $opts['categories'] ?? [];
            $wprs_plt_state['used_formats'] = $opts['used_formats'] ?? [];
            if (isset($opts['can_edit_others']) && !$opts['can_edit_others']) {
                $wprs_plt_state['caps_override'] = ['edit_others_posts' => false, 'edit_others_pages' => false];
            }
            $GLOBALS['wp_query'] = new WP_Query();
            $GLOBALS['wp_query']->posts = !empty($opts['has_items']) ? [wprs_plt_make_post(['ID' => 90001, 'post_type' => $pt])] : [];
            $GLOBALS['wp_query']->post_count = count($GLOBALS['wp_query']->posts);
            $GLOBALS['wp_query']->current_post = -1;
            $cbs = [];
            if (!empty($opts['disable_months'])) {
                add_filter('disable_months_dropdown', '__return_true', 10, 2);
                $cbs[] = ['disable_months_dropdown', '__return_true'];
            }
            if (!empty($opts['disable_cats'])) {
                add_filter('disable_categories_dropdown', '__return_true', 10, 2);
                $cbs[] = ['disable_categories_dropdown', '__return_true'];
            }
            if (!empty($opts['disable_fmts'])) {
                add_filter('disable_formats_dropdown', '__return_true', 10, 2);
                $cbs[] = ['disable_formats_dropdown', '__return_true'];
            }
            if (!empty($opts['with_restrict_hook'])) {
                $cb = function ($p, $w) { echo '<span class="restrict-hook">' . $p . ':' . $w . '</span>'; };
                add_action('restrict_manage_posts', $cb, 10, 2);
                $cbs[] = ['restrict_manage_posts', $cb];
            }
            if (!empty($opts['with_extra_hook'])) {
                $cb = function ($w) { echo '<span class="extra-nav-hook">' . $w . '</span>'; };
                add_action('manage_posts_extra_tablenav', $cb, 10, 1);
                $cbs[] = ['manage_posts_extra_tablenav', $cb];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'is_trash');
            $rp->setAccessible(true);
            $rp->setValue($table, (bool) ($opts['is_trash'] ?? false));
            $rm = new ReflectionMethod($table, 'extra_tablenav');
            $rm->setAccessible(true);
            ob_start();
            $rm->invoke($table, $which);
            $res = ob_get_clean();
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
        } elseif ('display_rows_flat' === $fn) {
            wprs_plt_reset_state();
            $pt = $op[1];
            $posts = array_map('wprs_plt_make_post', $op[2]);
            $wprs_plt_state['pending_comments'] = $op[3] ?? [];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            $table->set_hierarchical_display(false);
            ob_start();
            $table->display_rows($posts, 0);
            $res = wprs_plt_norm(ob_get_clean());
            remove_filter('the_title', 'esc_html');
        } elseif ('display_rows_hierarchical' === $fn) {
            wprs_plt_reset_state();
            $pages = array_map('wprs_plt_make_post', $op[1]);
            $_REQUEST['paged'] = (int) $op[2];
            $GLOBALS['per_page'] = (int) $op[3];
            if (!empty($op[4])) {
                $_REQUEST['s'] = $op[4];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-page', 'page')]);
            $table->set_hierarchical_display(true);
            ob_start();
            $table->display_rows($pages, 0);
            $res = wprs_plt_norm(ob_get_clean());
            remove_filter('the_title', 'esc_html');
        } elseif ('get_no_title_excerpt' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['mode'] = $op[2];
            $wprs_plt_state['post_caps']['read_post:' . $post->ID] = (bool) $op[3];
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            $rm = new ReflectionMethod($table, 'get_no_title_excerpt');
            $rm->setAccessible(true);
            $res = $rm->invoke($table, $post);
        } elseif ('column_cb' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['mode'] = $op[2];
            $wprs_plt_state['post_caps']['edit_post:' . $post->ID] = (bool) $op[3];
            $wprs_plt_state['post_caps']['read_post:' . $post->ID] = (bool) $op[4];
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $cb = null;
            if (null !== $op[5]) {
                $ov = (bool) $op[5];
                $cb = function () use ($ov) { return $ov; };
                add_filter('wp_list_table_show_post_checkbox', $cb, 10, 2);
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            ob_start();
            $table->column_cb($post);
            $res = ob_get_clean();
            if ($cb) {
                remove_filter('wp_list_table_show_post_checkbox', $cb, 10);
            }
        } elseif ('get_primary_column_aria_label' === $fn) {
            $post = wprs_plt_make_post($op[1]);
            $rm = new ReflectionMethod($table, 'get_primary_column_aria_label');
            $rm->setAccessible(true);
            $res = $rm->invoke($table, $post);
        } elseif ('column_title' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $opts = $op[2];
            $GLOBALS['mode'] = $opts['mode'] ?? 'list';
            $wprs_plt_state['show_on_front'] = $opts['show_on_front'] ?? 'posts';
            $wprs_plt_state['page_on_front'] = (int) ($opts['page_on_front'] ?? 0);
            $wprs_plt_state['page_for_posts'] = (int) ($opts['page_for_posts'] ?? 0);
            $wprs_plt_state['post_caps']['edit_post:' . $post->ID] = (bool) ($opts['can_edit'] ?? true);
            $wprs_plt_state['post_caps']['read_post:' . $post->ID] = (bool) ($opts['can_read'] ?? true);
            foreach ($opts['parents'] ?? [] as $pd) {
                wprs_plt_make_post($pd);
            }
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $cb = null;
            if (array_key_exists('quick_edit_enabled', $opts) && !$opts['quick_edit_enabled']) {
                $cb = '__return_false';
                add_filter('quick_edit_enabled_for_post_type', $cb, 10, 2);
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            $table->set_hierarchical_display((bool) ($opts['hierarchical'] ?? false));
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'current_level');
            $rp->setAccessible(true);
            $rp->setValue($table, (int) ($opts['current_level'] ?? 0));
            ob_start();
            $table->column_title($post);
            $res = wprs_plt_norm(ob_get_clean());
            if ($cb) {
                remove_filter('quick_edit_enabled_for_post_type', $cb, 10);
            }
        } elseif ('_column_title' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            $rm = new ReflectionMethod($table, '_column_title');
            $rm->setAccessible(true);
            ob_start();
            $rm->invoke($table, $post, $op[2], $op[3], $op[4]);
            $res = wprs_plt_norm(ob_get_clean());
        } elseif ('column_date' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['mode'] = $op[2];
            $cbs = [];
            if (!empty($op[3])) {
                $cb1 = fn($s) => '[' . $s . ']';
                $cb2 = fn($t) => '(' . $t . ')';
                add_filter('post_date_column_status', $cb1, 10, 4);
                add_filter('post_date_column_time', $cb2, 10, 4);
                $cbs = [['post_date_column_status', $cb1], ['post_date_column_time', $cb2]];
            }
            ob_start();
            $table->column_date($post);
            $res = ob_get_clean();
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
        } elseif ('column_comments' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $wprs_plt_state['post_caps']['edit_post:' . $post->ID] = (bool) $op[3];
            $wprs_plt_state['post_caps']['read_post:' . $post->ID] = (bool) $op[4];
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            $rp = new ReflectionProperty(WP_Posts_List_Table::class, 'comment_pending_count');
            $rp->setAccessible(true);
            $rp->setValue($table, [$post->ID => (int) $op[2]]);
            ob_start();
            $table->column_comments($post);
            $res = ob_get_clean();
        } elseif ('column_author' === $fn) {
            wprs_plt_reset_state();
            if (null !== $op[2]) {
                wprs_plt_prime_users($op[2]);
            }
            $post = wprs_plt_make_post($op[1]);
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            if ((int) $post->post_author === 999) {
                $GLOBALS['authordata'] = null;
            }
            ob_start();
            $table->column_author($post);
            $res = ob_get_clean();
        } elseif ('column_default' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $col_name = $op[2];
            $with_hooks = !empty($op[3]);
            $custom_qv = $op[4] ?? false;
            register_taxonomy('wprs_genre', ['post', 'page'], [
                'label' => 'Genres',
                'labels' => ['name' => 'Genres', 'no_terms' => 'No genres'],
                'query_var' => $custom_qv ? $custom_qv : false,
                'public' => true,
            ]);
            $cbs = [];
            if ($with_hooks) {
                $cb1 = function ($links) { $links[] = '[extra-tax]'; return $links; };
                $cb2 = function ($c, $id) { echo "posts:{$c}:{$id};"; };
                $cb3 = function ($c, $id) { echo "pages:{$c}:{$id};"; };
                $pt = $post->post_type;
                $cb4 = function ($c, $id) use ($pt) { echo "dyn:{$pt}:{$c}:{$id};"; };
                add_filter('post_column_taxonomy_links', $cb1, 10, 3);
                add_action('manage_posts_custom_column', $cb2, 10, 2);
                add_action('manage_pages_custom_column', $cb3, 10, 2);
                add_action("manage_{$pt}_posts_custom_column", $cb4, 10, 2);
                $cbs = [
                    ['post_column_taxonomy_links', $cb1],
                    ['manage_posts_custom_column', $cb2],
                    ['manage_pages_custom_column', $cb3],
                    ["manage_{$pt}_posts_custom_column", $cb4],
                ];
            }
            ob_start();
            $table->column_default($post, $col_name);
            $res = ob_get_clean();
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
            unregister_taxonomy('wprs_genre');
        } elseif ('handle_row_actions' === $fn) {
            wprs_plt_reset_state();
            $post = wprs_plt_make_post($op[1]);
            $opts = $op[4];
            $wprs_plt_state['post_caps']['edit_post:' . $post->ID] = (bool) ($opts['can_edit'] ?? true);
            $wprs_plt_state['post_caps']['delete_post:' . $post->ID] = (bool) ($opts['can_delete'] ?? true);
            $GLOBALS['post'] = $post;
            setup_postdata($post);
            $cbs = [];
            if (array_key_exists('quick_edit_enabled', $opts) && !$opts['quick_edit_enabled']) {
                add_filter('quick_edit_enabled_for_post_type', '__return_false', 10, 2);
                $cbs[] = ['quick_edit_enabled_for_post_type', '__return_false'];
            }
            if (!empty($opts['with_row_hooks'])) {
                $cb1 = function ($a) { $a['custom_post'] = '<a href="#p">PostAct</a>'; return $a; };
                $cb2 = function ($a) { $a['custom_page'] = '<a href="#pg">PageAct</a>'; return $a; };
                add_filter('post_row_actions', $cb1, 10, 2);
                add_filter('page_row_actions', $cb2, 10, 2);
                $cbs[] = ['post_row_actions', $cb1];
                $cbs[] = ['page_row_actions', $cb2];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $post->post_type, $post->post_type)]);
            $rm = new ReflectionMethod($table, 'handle_row_actions');
            $rm->setAccessible(true);
            $res = wprs_plt_norm($rm->invoke($table, $post, $op[2], $op[3]));
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
        } elseif ('inline_edit' === $fn) {
            wprs_plt_reset_state();
            $opts = $op[1];
            $pt = $opts['post_type'] ?? 'post';
            $GLOBALS['mode'] = $opts['mode'] ?? 'list';
            $wprs_plt_state['dropdown_users'] = $opts['dropdown_users'] ?? [];
            $wprs_plt_state['categories'] = $opts['categories'] ?? [];
            $wprs_plt_state['pages'] = array_map('wprs_plt_make_post', $opts['pages'] ?? []);
            $wprs_plt_state['page_templates'] = $opts['page_templates'] ?? [];
            // Fix global post for deterministic touch_time()
            $fixed_post = wprs_plt_make_post([
                'ID' => 90999,
                'post_type' => $pt,
                'post_status' => 'publish',
                'post_date' => '2020-05-10 14:25:30',
            ]);
            $GLOBALS['post'] = $fixed_post;
            if (!empty($opts['theme_post_formats'])) {
                add_theme_support('post-formats', $opts['theme_post_formats']);
            } else {
                remove_theme_support('post-formats');
            }
            $cbs = [];
            if (!empty($opts['with_hooks'])) {
                $cb_tax = fn($show, $tax) => $show && 'post_format' !== $tax;
                $cb_auth = function ($a) { $a['class'] = 'authors custom-authors'; return $a; };
                $cb_pages = function ($a) { $a['show_option_none'] = 'Top Level'; return $a; };
                $cb_tpl = fn() => 'Standard Template';
                $cb_st = function ($s) { $s['custom_st'] = 'Custom Status'; return $s; };
                $cb_col = function ($c) { $c['custom_box'] = 'Custom Box'; return $c; };
                $cb_qe = function ($c, $p) { echo "<fieldset class=\"qe-box\">{$c}:{$p}</fieldset>"; };
                $cb_be = function ($c, $p) { echo "<fieldset class=\"be-box\">{$c}:{$p}</fieldset>"; };
                add_filter('quick_edit_show_taxonomy', $cb_tax, 10, 3);
                add_filter('quick_edit_dropdown_authors_args', $cb_auth, 10, 2);
                add_filter('quick_edit_dropdown_pages_args', $cb_pages, 10, 2);
                add_filter('default_page_template_title', $cb_tpl, 10, 2);
                add_filter('quick_edit_statuses', $cb_st, 10, 4);
                add_filter("manage_{$pt}_posts_columns", $cb_col, 10, 1);
                add_action('quick_edit_custom_box', $cb_qe, 10, 3);
                add_action('bulk_edit_custom_box', $cb_be, 10, 2);
                $cbs = [
                    ['quick_edit_show_taxonomy', $cb_tax],
                    ['quick_edit_dropdown_authors_args', $cb_auth],
                    ['quick_edit_dropdown_pages_args', $cb_pages],
                    ['default_page_template_title', $cb_tpl],
                    ['quick_edit_statuses', $cb_st],
                    ["manage_{$pt}_posts_columns", $cb_col],
                    ['quick_edit_custom_box', $cb_qe],
                    ['bulk_edit_custom_box', $cb_be],
                ];
            }
            $table = new WP_Posts_List_Table(['screen' => wprs_plt_make_screen('edit-' . $pt, $pt)]);
            ob_start();
            $table->inline_edit();
            $res = wprs_plt_norm(ob_get_clean());
            foreach ($cbs as [$h, $c]) {
                remove_filter($h, $c, 10);
            }
            remove_theme_support('post-formats');
        }

        $expected[] = wprs_plt_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/class-wp-posts-list-table.php::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
