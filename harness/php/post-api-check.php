<?php
// post.php table readers oracle. Loads generated rows into connection-local
// temporary tables that shadow posts and postmeta, then runs each call and
// prints its transported result. Compared with `wprs post-api-check`.
require_once __DIR__ . '/golden-output.php';
global $wpdb;
$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$wpdb->suppress_errors(true);
$GLOBALS['wprs_rewrite_top'] = $GLOBALS['wp_rewrite']->extra_rules_top;
foreach ($input['setup'] as $statement) {
    $wpdb->query(str_replace('{prefix}', $wpdb->prefix, $statement));
    if ($wpdb->last_error) {
        fwrite(STDERR, 'setup failed: ' . $wpdb->last_error . "\n");
        exit(1);
    }
}
function wprs_plain($v) {
    if (is_object($v)) {
        $o = ['__class' => get_class($v)];
        foreach (get_object_vars($v) as $k => $x) { $o[$k] = wprs_plain($x); }
        return $o;
    }
    if (is_array($v)) { return array_map('wprs_plain', $v); }
    return $v;
}
function wprs_dump($ids) {
    global $wpdb;
    $p = $wpdb->prefix;
    $list = $ids ? implode(',', array_map('intval', $ids)) : '0';
    $queries = [
        "SELECT * FROM {$p}posts WHERE ID IN ($list) OR post_parent IN ($list) ORDER BY ID",
        "SELECT * FROM {$p}postmeta WHERE post_id IN ($list) OR post_id IN (SELECT ID FROM {$p}posts WHERE post_parent IN ($list)) ORDER BY meta_id",
        "SELECT * FROM {$p}term_relationships WHERE object_id IN ($list) ORDER BY object_id, term_taxonomy_id",
        "SELECT * FROM {$p}term_taxonomy ORDER BY term_taxonomy_id",
        "SELECT * FROM {$p}terms ORDER BY term_id",
        "SELECT * FROM {$p}comments WHERE comment_post_ID IN ($list) ORDER BY comment_ID",
    ];
    $out = [];
    foreach ($queries as $i => $sql) {
        $rows = $wpdb->get_results($sql, ARRAY_N);
        if (1 === $i) {
            // wprs stores arrays and objects in meta values as JSON, not PHP serialization.
            foreach ($rows as &$row) {
                if (is_serialized($row[3])) {
                    $row[3] = json_encode(unserialize($row[3]), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
                }
            }
            unset($row);
        }
        $out[] = wprs_url_transport($rows);
    }
    return $out;
}
function wprs_dump_users($ids) {
    global $wpdb;
    $p = $wpdb->prefix;
    $list = $ids ? implode(',', array_map('intval', $ids)) : '0';
    $out = [];
    foreach (["SELECT * FROM {$p}usermeta WHERE user_id IN ($list) ORDER BY umeta_id", "SELECT ID, user_login, user_nicename, user_email, user_pass, user_activation_key FROM {$p}users WHERE ID IN ($list) ORDER BY ID"] as $i => $sql) {
        $rows = $wpdb->get_results($sql, ARRAY_N);
        if (0 === $i) {
            foreach ($rows as &$row) {
                if (is_serialized($row[3])) { $row[3] = json_encode(unserialize($row[3]), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE); }
            }
            unset($row);
        }
        $out[] = wprs_url_transport($rows);
    }
    return $out;
}
function wprs_auth_arg($a) {
    if (null === $a) { return null; }
    if (isset($a['user'])) { return new WP_User((int) $a['user']); }
    $e = new WP_Error();
    foreach ($a['error'] as [$code, $msg]) { $e->add($code, $msg); }
    return $e;
}
function wprs_auth_result($r) {
    if ($r instanceof WP_User) { return ['class' => 'WP_User', 'id' => (int) $r->ID]; }
    if ($r instanceof WP_Error) { return ['class' => 'WP_Error', 'errors' => $r->errors]; }
    return $r;
}
function wprs_cache_prep($ids, $pages) {
    foreach ($ids as $id) {
        $p = get_post($id);
        get_post_meta($id, 'x');
        if ($p) { get_userdata($p->post_author); }
        foreach (['category', 'post_tag', 'post_format'] as $t) { wp_cache_set($id, [], "{$t}_relationships"); }
    }
    if ($pages) { get_all_page_ids(); }
    wp_cache_set('last_changed', 'before', 'posts');
}
function wprs_cache_probe($ids) {
    global $wpdb;
    $out = [];
    foreach ($ids as $id) {
        $author = (int) $wpdb->get_var($wpdb->prepare("SELECT post_author FROM {$wpdb->posts} WHERE ID = %d", $id));
        $out[] = [$id, false !== wp_cache_get($id, 'posts'), false !== wp_cache_get($id, 'post_meta'),
            $author ? (false !== wp_cache_get($author, 'users')) : null,
            false !== wp_cache_get($id, 'category_relationships'), false !== wp_cache_get($id, 'post_tag_relationships'),
            false !== wp_cache_get($id, 'post_format_relationships')];
    }
    $parents = [];
    foreach ($ids as $id) { $parents[$id] = wp_cache_get("post_parent:$id", 'posts'); }
    return ['probe' => $out, 'all_page_ids' => false !== wp_cache_get('all_page_ids', 'posts'), 'parents' => $parents,
        'last_changed_updated' => wp_cache_get('last_changed', 'posts') !== 'before'];
}
function wprs_term_list($r) {
    if ($r instanceof WP_Error) { return ['__class' => 'WP_Error', 'errors' => $r->errors, 'error_data' => $r->error_data]; }
    return array_map(static fn($t) => $t instanceof WP_Term ? ['term_id' => (int) $t->term_id, 'name' => $t->name, 'slug' => $t->slug, 'taxonomy' => $t->taxonomy] : $t, $r);
}
function wprs_term_result($r) { return $r instanceof WP_Error ? ['__class' => 'WP_Error', 'errors' => $r->errors, 'error_data' => $r->error_data] : $r; }
function wprs_constant($c) {
    if (is_array($c) && isset($c['__wp_error'])) { return new WP_Error($c['__wp_error'][0], $c['__wp_error'][1]); }
    if (is_array($c) && isset($c['__wp_user'])) { return new WP_User((int) $c['__wp_user']); }
    return $c;
}
function wprs_hook_spec($spec) { $p = strrpos($spec, '@'); return false === $p ? [$spec, 10] : [substr($spec, 0, $p), (int) substr($spec, $p + 1)]; }
function wprs_insert_result($r) { return $r instanceof WP_Error ? ['error' => $r->get_error_message()] : $r; }
function wprs_post_result($r) { return $r instanceof WP_Post ? true : $r; }
function wprs_capture_mail($fn) {
    $sent = null;
    $f = static function ($pre, $atts) use (&$sent) {
        if (isset($atts['message']) && is_string($atts['message'])) {
            $atts['message'] = preg_replace('/confirm_key=[A-Za-z0-9]+/', 'confirm_key=MASKED', $atts['message']);
        }
        $sent = ['to' => $atts['to'] ?? '', 'subject' => $atts['subject'] ?? '', 'message' => $atts['message'] ?? '', 'headers' => $atts['headers'] ?? ''];
        return true;
    };
    add_filter('pre_wp_mail', $f, 99, 2);
    try { $ret = $fn(); } finally { remove_filter('pre_wp_mail', $f, 99); }
    return [wprs_term_result($ret), $sent];
}
if (isset($input['queries'])) {
    $out = [];
    foreach ($input['queries'] as $qc) {
        wp_cache_flush();
        foreach (($qc['filters'] ?? []) as $fh => $fc) { [$fn, $fp] = wprs_hook_spec($fh); add_filter($fn, static fn() => wprs_constant($fc), $fp, 9); }
        $hookCounts = [];
        foreach (($qc['counts'] ?? []) as $ch) { $hookCounts[$ch] = 0; add_action($ch, static function ($v = null) use (&$hookCounts, $ch) { $hookCounts[$ch]++; return $v; }, 10, 9); }
        if (isset($qc['user_id'])) { wp_set_current_user((int) $qc['user_id']); }
        unset($GLOBALS['comment']);
        foreach (['post', 'id', 'authordata', 'currentday', 'currentmonth', 'page', 'pages', 'multipage', 'more', 'numpages'] as $gk) { unset($GLOBALS[$gk]); }
        $GLOBALS['wp_the_query'] = new WP_Query();
        $q = new WP_Query($qc['vars']);
        if ($qc['main']) { $GLOBALS['wp_the_query'] = $q; }
        $GLOBALS['wp_query'] = $q;
        $results = [];
        foreach ($qc['calls'] as $call) {
            $a = $call['args'] ?? [];
            $wpdb->last_error = '';
            try {
                $value = match ($call['fn']) {
                    'hook_counts' => $hookCounts,
                    'is_single' => is_single($a[0] ?? ''), 'is_page' => is_page($a[0] ?? ''),
                    'is_attachment' => is_attachment($a[0] ?? ''), 'is_author' => is_author($a[0] ?? ''),
                    'is_category' => is_category($a[0] ?? ''), 'is_tag' => is_tag($a[0] ?? ''),
                    'is_tax' => is_tax($a[0] ?? '', $a[1] ?? ''), 'is_post_type_archive' => is_post_type_archive($a[0] ?? ''),
                    'is_singular' => is_singular($a[0] ?? ''), 'is_feed' => is_feed($a[0] ?? ''),
                    'is_archive' => is_archive(), 'is_date' => is_date(), 'is_day' => is_day(), 'is_embed' => is_embed(),
                    'is_favicon' => is_favicon(), 'is_home' => is_home(), 'is_month' => is_month(), 'is_paged' => is_paged(),
                    'is_preview' => is_preview(), 'is_privacy_policy' => is_privacy_policy(), 'is_robots' => is_robots(),
                    'is_search' => is_search(), 'is_sitemap' => is_sitemap(), 'is_time' => is_time(), 'is_trackback' => is_trackback(),
                    'is_year' => is_year(), 'is_404' => is_404(), 'is_comment_feed' => is_comment_feed(), 'is_main_query' => is_main_query(),
                    'get_query_var' => count($a) > 1 ? get_query_var($a[0], $a[1]) : get_query_var($a[0]),
                    'set_query_var' => (function () use ($a) { set_query_var($a[0], $a[1]); return null; })(),
                    'query_vars_serialized' => serialize($q->query_vars),
                    'get_the_ID' => get_the_ID(),
                    'has_excerpt' => has_excerpt($a[0] ?? 0),
                    'get_post_parent' => (function () use ($a) { $p = get_post_parent($a[0] ?? null); return $p ? (int) $p->ID : $p; })(),
                    'has_post_parent' => has_post_parent($a[0] ?? null),
                    'get_page_template_slug' => get_page_template_slug($a[0] ?? null),
                    'is_page_template' => is_page_template($a[0] ?? ''),
                    'post_custom' => post_custom($a[0] ?? ''),
                    'query_request' => null === $q->request ? null : trim(preg_replace('/\s+/', ' ', $GLOBALS['wpdb']->remove_placeholder_escape($q->request))),
                    'query_post_ids' => array_map(static fn($p) => is_object($p) ? (int) $p->ID : $p, (array) $q->posts),
                    'query_found_posts' => (int) $q->found_posts,
                    '__get' => $q->{$a[0]},
                    '__isset' => isset($q->{$a[0]}),
                    '__call' => (function () use ($q, $a) { return 'init_query_flags' === $a[0] ? $q->init_query_flags() : $q->{$a[0]}(); })(),
                    'parse_query_vars' => (function () use ($q) { $q->parse_query_vars(); return null; })(),
                    'is_comments_popup' => $q->is_comments_popup(),
                    'lazyload_term_meta' => $q->lazyload_term_meta($a[0], 1),
                    'lazyload_comment_meta' => $q->lazyload_comment_meta($a[0], 1),
                    'get_queried_object_id' => get_queried_object_id(),
                    'wp_old_slug_redirect' => (function () use ($qc, $q) {
                        if (!empty($qc['force_404']) && !$q->is_404) { $q->set_404(); }
                        $got = null;
                        add_filter('wp_redirect', static function ($location, $status) use (&$got) { $got = $location; throw new RuntimeException('redirect'); }, 10, 2);
                        try { wp_old_slug_redirect(); } catch (RuntimeException $e) {}
                        remove_all_filters('wp_redirect');
                        return $got;
                    })(),
                    '_find_post_by_old_slug' => _find_post_by_old_slug($a[0]),
                    '_find_post_by_old_date' => _find_post_by_old_date($a[0]),
                    'query_posts' => array_map(static fn($p) => (int) $p->ID, query_posts($a[0])),
                    'have_comments' => have_comments(),
                    'the_comment' => (function () { the_comment(); return null; })(),
                    'rewind_comments' => (function () { $GLOBALS['wp_query']->rewind_comments(); return null; })(),
                    'next_comment' => (function () use ($q) { $c = $GLOBALS['wp_query']->next_comment(); return $c ? (int) $c->comment_ID : null; })(),
                    'have_posts' => have_posts(),
                    'the_post' => (function () { the_post(); return null; })(),
                    'in_the_loop' => in_the_loop(),
                    'rewind_posts' => (function () { rewind_posts(); return null; })(),
                    'next_post' => (function () use ($q) { return wprs_identity($q->next_post()); })(),
                    'wp_reset_postdata' => (function () { wp_reset_postdata(); return null; })(),
                    'wp_reset_query' => (function () { wp_reset_query(); return null; })(),
                    'setup_postdata' => setup_postdata((int) $a[0]),
                    'generate_postdata' => (function () use ($a) {
                        $e = generate_postdata((int) $a[0]);
                        if (is_array($e) && $e['authordata'] instanceof WP_User) { $e['authordata'] = (int) $e['authordata']->ID; }
                        return $e;
                    })(),
                    'get_queried_object' => wprs_identity(get_queried_object()),
                    default => throw new RuntimeException('unknown call'),
                };
                $snapshot = null;
                if (!empty($qc['snapshot'])) {
                    $g = $GLOBALS;
                    $snapshot = wprs_url_transport([
                        'post' => isset($g['post']) ? (int) $g['post']->ID : null, 'id' => $g['id'] ?? null,
                        'authordata' => isset($g['authordata']) ? ($g['authordata'] ? (int) $g['authordata']->ID : false) : null,
                        'currentday' => $g['currentday'] ?? null, 'currentmonth' => $g['currentmonth'] ?? null,
                        'page' => $g['page'] ?? null, 'pages' => $g['pages'] ?? null, 'multipage' => $g['multipage'] ?? null,
                        'more' => $g['more'] ?? null, 'numpages' => $g['numpages'] ?? null,
                        'current_post' => $GLOBALS['wp_query']->current_post, 'current_comment' => $GLOBALS['wp_query']->current_comment, 'comment' => isset($g['comment']) ? (int) $g['comment']->comment_ID : null, 'in_the_loop' => $GLOBALS['wp_query']->in_the_loop,
                    ]);
                    $results[] = ['v' => wprs_url_transport($value), 'g' => $snapshot];
                    continue;
                }
                $results[] = $wpdb->last_error ? 'database error' : wprs_url_transport($value);
            } catch (Throwable $error) {
                $results[] = 'php: ' . get_class($error);
            }
        }
        foreach (array_keys($qc['filters'] ?? []) as $fh) { remove_all_filters(wprs_hook_spec($fh)[0]); }
        foreach (array_keys($hookCounts) as $ch) { remove_all_filters($ch); }
        if (isset($qc['user_id'])) { wp_set_current_user(0); }
        $out[] = $results;
    }
    echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE);
    return;
}
function wprs_identity($o) {
    if ($o instanceof WP_User) { return ['class' => 'WP_User', 'id' => (int) $o->ID]; }
    if ($o instanceof WP_Term) { return ['class' => 'WP_Term', 'id' => (int) $o->term_id, 'taxonomy' => $o->taxonomy, 'slug' => $o->slug, 'name' => $o->name]; }
    if ($o instanceof WP_Post) { return ['class' => 'WP_Post', 'id' => (int) $o->ID, 'title' => $o->post_title, 'name' => $o->post_name, 'type' => $o->post_type]; }
    return $o;
}
$outputs = ['OBJECT' => OBJECT, 'ARRAY_A' => ARRAY_A, 'ARRAY_N' => ARRAY_N];
$out = [];
foreach ($input['calls'] as $call) {
    wp_cache_flush();
    $a = $call['args'] ?? [];
    $notices = [];
    set_error_handler(function ($no, $str) use (&$notices) { $notices[] = $str; return true; });
    $row = [];
    $wpdb->last_error = '';
    $callFilters = [];
    foreach (($call['filters'] ?? []) as $hook => $constant) {
        $f = static fn() => wprs_constant($constant);
        [$hook, $hookPriority] = wprs_hook_spec($hook);
        add_filter($hook, $f, $hookPriority, 9);
        if (str_starts_with($hook, 'pre_option_')) { /* constant short-circuits get_option */ }
        $callFilters[] = [$hook, $f, $hookPriority];
    }
    $callCounts = [];
    foreach (($call['counts'] ?? []) as $ch) {
        [$chName, $chPriority] = wprs_hook_spec($ch);
        $callCounts[$ch] = 0;
        $cf = static function ($v = null) use (&$callCounts, $ch) { $callCounts[$ch]++; return $v; };
        add_action($chName, $cf, $chPriority, 9);
        $callFilters[] = [$chName, $cf, $chPriority];
    }
    try {
        $value = match ($call['fn']) {
            'get_posts' => get_posts($a[0] ?? null),
            'wp_get_recent_posts' => wp_get_recent_posts($a[0] ?? [], $outputs[$a[1] ?? 'ARRAY_A']),
            'get_children' => (function () use ($a, $outputs) {
                if (isset($a[2]) && $a[2] !== null) { $GLOBALS['post'] = (object) ['post_parent' => $a[2]]; }
                try { return get_children($a[0] ?? '', $outputs[$a[1] ?? 'OBJECT']); } finally { unset($GLOBALS['post']); }
            })(),
            'get_page_by_path' => get_page_by_path($a[0] ?? '', $outputs[$a[1] ?? 'OBJECT'], $a[2] ?? 'page'),
            'generate_cache_key' => (function () use ($a) {
                $q = new WP_Query();
                $q->is_attachment = (bool) ($a[2] ?? false);
                $q->is_page = (bool) ($a[3] ?? false);
                $m = new ReflectionMethod('WP_Query', 'generate_cache_key');
                $m->setAccessible(true);
                return $m->invoke($q, $a[0], $a[1]);
            })(),
            'get_all_page_ids' => get_all_page_ids(),
            'get_available_post_mime_types' => $a ? get_available_post_mime_types($a[0]) : get_available_post_mime_types(),
            'wp_count_attachments' => wp_count_attachments($a[0] ?? ''),
            '_get_last_post_time' => _get_last_post_time($a[0] ?? '', $a[1] ?? 'date', $a[2] ?? 'any'),
            'get_lastpostdate' => get_lastpostdate($a[0] ?? 'server', $a[1] ?? 'any'),
            'get_lastpostmodified' => get_lastpostmodified($a[0] ?? 'server', $a[1] ?? 'any'),
            'add_post_meta' => add_post_meta($a[0], $a[1], $a[2], $a[3] ?? false),
            'update_post_meta' => update_post_meta($a[0], $a[1], $a[2]),
            'delete_post_meta' => delete_post_meta($a[0], $a[1], $a[2] ?? ''),
            'wp_insert_post' => wprs_insert_result(wp_insert_post($a[0], true)),
            'wp_update_post' => wprs_insert_result(wp_update_post($a[0], true)),
            'wp_trash_post' => wprs_post_result(wp_trash_post($a[0])),
            'wp_untrash_post' => wprs_post_result(wp_untrash_post($a[0])),
            'wp_delete_post' => wprs_post_result(wp_delete_post($a[0], $a[1] ?? false)),
            'wp_delete_attachment' => wprs_post_result(wp_delete_attachment($a[0], $a[1] ?? true)),
            'wp_get_original_image_path' => (function () use ($a) {
                $f = static fn($u) => array_merge($u, ['basedir' => $a[2] ?? '/srv/uploads', 'error' => false]);
                add_filter('upload_dir', $f);
                try { return wp_get_original_image_path($a[0], $a[1] ?? false); } finally { remove_filter('upload_dir', $f); }
            })(),
            'count_users' => count_users($a[0] ?? 'time', $a[1] ?? null),
            'count_many_users_posts' => count_many_users_posts($a[0] ?? [], $a[1] ?? 'post', $a[2] ?? false),
            'set_post_type' => set_post_type($a[0], $a[1]),
            'add_ping' => add_ping($a[0], $a[1]),
            'update_attached_file' => (function () use ($a) {
                $f = static fn($u) => array_merge($u, ['basedir' => $a[2], 'error' => false]);
                add_filter('upload_dir', $f);
                try { return update_attached_file($a[0], $a[1]); } finally { remove_filter('upload_dir', $f); }
            })(),
            'wp_update_attachment_metadata' => wp_update_attachment_metadata($a[0], $a[1]),
            'delete_post_meta_by_key' => delete_post_meta_by_key($a[0]),
            'wp_check_post_hierarchy_for_loops' => wp_check_post_hierarchy_for_loops($a[0], $a[1]),
            'wp_get_post_terms' => wprs_term_list(wp_get_post_terms($a[0], $a[1] ?? 'post_tag', $a[2] ?? [])),
            'wp_get_post_tags' => wprs_term_list(wp_get_post_tags($a[0], $a[1] ?? [])),
            'use_block_editor_for_post_type' => use_block_editor_for_post_type($a[0]),
            'use_block_editor_for_post' => use_block_editor_for_post($a[0]),
            'is_post_embeddable' => is_post_embeddable($a[0]),
            'wp_untrash_post_set_previous_status' => wp_untrash_post_set_previous_status($a[0], $a[1], $a[2]),
            'get_private_posts_cap_sql' => get_private_posts_cap_sql($a[0]),
            'sticky_op' => (function () use ($a) { ('stick' === $a[0] ? 'stick_post' : 'unstick_post')($a[1]); return get_option('sticky_posts'); })(),
            'set_option' => (function () use ($a) { update_option($a[0], $a[1]); return null; })(),
            'reset_settings_and_read' => (function () use ($a) {
                _reset_front_page_settings_for_post($a[0]);
                _reset_privacy_policy_page_for_post((int) $a[0]);
                $out = [];
                foreach (['show_on_front', 'page_on_front', 'page_for_posts', 'wp_page_for_privacy_policy', 'sticky_posts'] as $n) { $out[$n] = get_option($n); }
                return $out;
            })(),
            'wp_delete_auto_drafts' => (function () { wp_delete_auto_drafts(); return null; })(),
            'wp_add_trashed_suffix_to_post_name_for_post' => wp_add_trashed_suffix_to_post_name_for_post($a[0]),
            'wp_add_trashed_suffix_to_post_name_for_trashed_posts' => (function () use ($a) { wp_add_trashed_suffix_to_post_name_for_trashed_posts($a[0], $a[1]); return null; })(),
            'cache_users_op' => (function () use ($a) {
                foreach (($a[2] ?? []) as $pre) { $x = get_userdata($pre); }
                cache_users($a[0]);
                $out = [];
                foreach (array_merge($a[0], $a[1] ?? []) as $id) {
                    $row = $GLOBALS['wpdb']->get_row($GLOBALS['wpdb']->prepare("SELECT user_nicename, user_email FROM {$GLOBALS['wpdb']->users} WHERE ID = %d", $id));
                    $out[] = [$id, false !== wp_cache_get($id, 'users'), false !== wp_cache_get($id, 'user_meta'),
                        $row ? false !== wp_cache_get($row->user_nicename, 'userslugs') : null, $row && $row->user_email ? false !== wp_cache_get($row->user_email, 'useremail') : null];
                }
                return $out;
            })(),
            'wp_user_get' => (function () use ($a) { $u = new WP_User($a[0]); return $u->exists() ? $u->get($a[1]) : null; })(),
            'wp_user_isset' => (function () use ($a) { $u = new WP_User($a[0]); return $u->exists() ? $u->has_prop($a[1]) : null; })(),
            'wp_user_to_array' => (function () use ($a) { $u = new WP_User($a[0]); return $u->exists() ? $u->to_array() : null; })(),
            'get_data_by' => (function () use ($a) {
                global $wpdb;
                $u = WP_User::get_data_by($a[0], $a[1]);
                return $u ? (int) $u->ID : false;
            })(),
            'get_data_by_user' => (function () use ($a) {
                global $wpdb;
                $col = ['login' => 'user_login', 'slug' => 'user_nicename', 'email' => 'user_email', 'id' => 'ID', 'ID' => 'ID'][$a[0]];
                $v = $wpdb->get_var($wpdb->prepare("SELECT $col FROM {$wpdb->users} WHERE ID = %d", $a[1]));
                $v = match ($a[2]) { 'upper' => strtoupper($v), 'pad' => "  $v \t", 'html' => "<b>$v</b>", default => $v };
                $u = WP_User::get_data_by($a[0], $v);
                return $u ? (int) $u->ID : false;
            })(),
            'user_caps_op' => (function () use ($a) {
                $u = new WP_User($a[1]);
                switch ($a[0]) {
                    case 'add_role': $u->add_role($a[2]); break;
                    case 'remove_role': $u->remove_role($a[2]); break;
                    case 'set_role': $u->set_role($a[2]); break;
                    case 'add_cap': $u->add_cap($a[2], $a[3] ?? true); break;
                    case 'remove_cap': $u->remove_cap($a[2]); break;
                    case 'remove_all_caps': $u->remove_all_caps(); break;
                }
                return null;
            })(),
            'rewrite_method' => (function () use ($a) {
                // A fresh WP_Rewrite per call (rewrite tags and permastructs are global state), then the registrations a request makes.
                $saved_rewrite = $GLOBALS['wp_rewrite'];
                $GLOBALS['wp_rewrite'] = $wp_rewrite = new WP_Rewrite();
                create_initial_post_types();
                create_initial_taxonomies();
                $x = $a[1] ?? null;
                try {
                    return match ($a[0]) {
                        'using_permalinks' => $wp_rewrite->using_permalinks(),
                        'using_index_permalinks' => (bool) $wp_rewrite->using_index_permalinks(),
                        'using_mod_rewrite_permalinks' => (bool) $wp_rewrite->using_mod_rewrite_permalinks(),
                        'get_date_permastruct' => $wp_rewrite->get_date_permastruct(),
                        'get_year_permastruct' => $wp_rewrite->get_year_permastruct(),
                        'get_month_permastruct' => $wp_rewrite->get_month_permastruct(),
                        'get_day_permastruct' => $wp_rewrite->get_day_permastruct(),
                        'get_category_permastruct' => $wp_rewrite->get_category_permastruct(),
                        'get_tag_permastruct' => $wp_rewrite->get_tag_permastruct(),
                        'get_extra_permastruct' => $wp_rewrite->get_extra_permastruct($x),
                        'get_author_permastruct' => $wp_rewrite->get_author_permastruct(),
                        'get_search_permastruct' => $wp_rewrite->get_search_permastruct(),
                        'get_page_permastruct' => $wp_rewrite->get_page_permastruct(),
                        'get_feed_permastruct' => $wp_rewrite->get_feed_permastruct(),
                        'get_comment_feed_permastruct' => $wp_rewrite->get_comment_feed_permastruct(),
                        'generate_rewrite_rule' => $wp_rewrite->generate_rewrite_rule($x, (bool) ($a[2] ?? false)),
                        'page_rewrite_rules' => $wp_rewrite->page_rewrite_rules(),
                    };
                } finally {
                    $GLOBALS['wp_rewrite'] = $saved_rewrite;
                }
            })(),
            'rewrite_rules_op' => (function () {
                global $wp_rewrite;
                // Permastructs register only while a permalink structure is set: redo that under the injected one.
                create_initial_post_types();
                create_initial_taxonomies();
                // init() keeps extra_rules_top across calls; a request flushes once, so start each op empty.
                $wp_rewrite->extra_rules_top = $GLOBALS['wprs_rewrite_top'];
                $wp_rewrite->init();
                $rules = $wp_rewrite->rewrite_rules();
                remove_all_filters('pre_option_permalink_structure');
                $wp_rewrite->init();
                return $rules;
            })(),
            'get_pages' => (function () use ($a) { $r = get_pages($a[0]); return is_array($r) ? array_map(static fn($p) => (int) $p->ID, $r) : $r; })(),
            'wp_count_posts' => (function () use ($a) { $c = wp_count_posts($a[0], $a[1]); if (!empty($a[2])) { $c = wp_count_posts($a[0], $a[1]); } return (array) $c; })(),
            'update_post_status' => (function () use ($a) { $r = wp_update_post(['ID' => $a[0], 'post_status' => $a[1]], true); return is_wp_error($r) ? false : (int) $r; })(),
            'wp_unique_post_slug' => wp_unique_post_slug($a[0], $a[1], $a[2], $a[3], $a[4]),
            'insert_draft_page' => (function () use ($a) {
                $r = wp_insert_post(['post_author' => $a[0], 'post_content' => $a[2], 'post_status' => 'draft', 'post_title' => $a[1], 'post_type' => 'page'], true);
                return is_wp_error($r) ? false : (int) $r;
            })(),
            'insert_attachment' => (function () use ($a) {
                $args = array_filter(['post_title' => $a[0], 'post_content' => $a[1], 'post_excerpt' => $a[2], 'post_mime_type' => $a[3], 'guid' => $a[4], 'post_parent' => $a[5]], static fn($v) => null !== $v);
                $r = wp_insert_attachment($args, $a[6], 0, true, false);
                return is_wp_error($r) ? false : (int) $r;
            })(),
            'wp_post_isset' => (function () use ($a) { $p = get_post($a[0]); return $p ? $p->__isset($a[1]) : null; })(),
            'wp_post_get' => (function () use ($a) { $p = get_post($a[0]); return $p ? $p->__get($a[1]) : null; })(),
            'trackback_url_list' => (function () use ($a) { trackback_url_list($a[0], $a[1]); return null; })(),
            'wp_post_filter' => (function () use ($a) { $p = get_post($a[0]); if (!$p) { return null; } $f = $p->filter($a[1]); return $f instanceof WP_Post ? $f->to_array() : $f; })(),
            'count_users' => count_users($a[0] ?? 'time', $a[1] ?? null),
            'count_many_users_posts' => count_many_users_posts($a[0], $a[1] ?? 'post', $a[2] ?? false),
            'count_user_posts' => count_user_posts($a[0], $a[1] ?? 'post', $a[2] ?? false),
            'get_posts_by_author_sql' => get_posts_by_author_sql($a[0], $a[1] ?? true, $a[2] ?? null, $a[3] ?? false),
            'wp_post_to_array' => (function () use ($a) { $p = get_post($a[0]); return $p ? $p->to_array() : null; })(),
            'wp_mime_type_icon' => count($a) > 1 ? wp_mime_type_icon($a[0], $a[1]) : wp_mime_type_icon($a[0]),
            'wp_get_attachment_thumb_url' => wp_get_attachment_thumb_url($a[0]),
            'get_page' => wprs_post_result(get_page($a[0])),
            'is_local_attachment' => is_local_attachment($a[0]),
            'wp_schedule_update_user_counts' => (function () use ($a) {
                if (!empty($a[0])) { wp_clear_scheduled_hook('wp_update_user_counts'); }
                $before = false !== wp_next_scheduled('wp_update_user_counts');
                wp_schedule_update_user_counts();
                $events = [];
                foreach (_get_cron_array() as $ts => $hooks) {
                    foreach (($hooks['wp_update_user_counts'] ?? []) as $k => $e) { $events[] = [$k, $e['schedule'], $e['interval'] ?? null, $e['args'], abs($ts - time()) < 100, abs($ts - time()) < 100 ? null : $ts]; }
                }
                return [$before, $events];
            })(),
            'cron_events' => (function () use ($a) {
                $events = [];
                foreach (_get_cron_array() as $ts => $hooks) {
                    foreach (($hooks[$a[0]] ?? []) as $k => $e) { $events[] = [$k, $e['schedule'], $e['interval'] ?? null, $e['args'], abs($ts - time()) < 100, abs($ts - time()) < 100 ? null : $ts]; }
                }
                return $events;
            })(),
            'transition_op' => (function () use ($a) {
                [$fn, $new, $old, $id] = $a;
                $seed = $a[4]['seed'] ?? [];
                foreach ($seed as [$k, $g]) { wp_cache_set($k, 'seed', $g); }
                $post = get_post($id);
                switch ($fn) {
                    case '_transition_post_status': _transition_post_status($new, $old, $post); break;
                    case '_publish_post_hook': _publish_post_hook($id); break;
                    case '_future_post_hook': _future_post_hook(null, $post); break;
                    case '_update_term_count_on_transition_post_status': _update_term_count_on_transition_post_status($new, $old, $post); break;
                }
                return array_map(static fn($s) => wp_cache_get($s[0], $s[1]), $seed);
            })(),
            'wp_trash_post_comments' => wp_trash_post_comments($a[0]),
            'wp_untrash_post_comments' => wp_untrash_post_comments($a[0]),
            'user_cache_op' => (function () use ($a) {
                global $wpdb;
                foreach ($a[2]['prep'] ?? [] as $id) { get_userdata($id); get_user_meta($id, 'x'); }
                wp_cache_set('last_changed', 'before', 'users');
                $ids = $a[1];
                switch ($a[0]) {
                    case 'clean_user_cache': foreach ($ids as $id) { clean_user_cache($id); } break;
                    case 'update_user_caches':
                        foreach ($ids as $id) { $row = $wpdb->get_row($wpdb->prepare("SELECT * FROM {$wpdb->users} WHERE ID = %d", $id)); if ($row) { update_user_caches($row); } }
                        break;
                    case 'wp_cache_set_users_last_changed': wp_cache_set_users_last_changed(); break;
                }
                $out = [];
                foreach (array_values(array_unique(array_merge($ids, $a[2]['prep'] ?? []))) as $id) {
                    $u = $wpdb->get_row($wpdb->prepare("SELECT user_login, user_nicename, user_email FROM {$wpdb->users} WHERE ID = %d", $id));
                    $out[] = [$id, false !== wp_cache_get($id, 'users'), $u ? false !== wp_cache_get($u->user_login, 'userlogins') : false,
                        $u ? false !== wp_cache_get($u->user_nicename, 'userslugs') : false,
                        $u ? false !== wp_cache_get($u->user_email, 'useremail') : false, false !== wp_cache_get($id, 'user_meta')];
                }
                return ['probe' => $out, 'last_changed_updated' => wp_cache_get('last_changed', 'users') !== 'before'];
            })(),
            'cache_op' => (function () use ($a) {
                global $wpdb;
                foreach (($a[2]['preparent'] ?? []) as $pp) { wp_cache_set("post_parent:$pp", 777, 'posts'); }
                wprs_cache_prep($a[2]['prep'] ?? [], !empty($a[2]['pages']));
                $ids = $a[1];
                $rows = $ids ? $wpdb->get_results("SELECT * FROM {$wpdb->posts} WHERE ID IN (" . implode(',', array_map('intval', $ids)) . ') ORDER BY ID') : [];
                switch ($a[0]) {
                    case 'clean_post_cache': foreach ($ids as $id) { clean_post_cache($id); } break;
                    case 'update_post_caches': update_post_caches($rows, $a[2]['type'] ?? 'post', $a[2]['term'] ?? true, $a[2]['meta'] ?? true); break;
                    case 'update_post_author_caches': update_post_author_caches($rows); break;
                    case 'update_post_parent_caches': update_post_parent_caches($rows); break;
                    case '_prime_post_caches': _prime_post_caches($ids, $a[2]['term'] ?? true, $a[2]['meta'] ?? true); break;
                    case '_prime_post_parent_id_caches': _prime_post_parent_id_caches($ids); break;
                }
                return wprs_cache_probe(array_values(array_unique(array_merge($ids, $a[2]['prep'] ?? [], $a[2]['probe'] ?? []))));
            })(),
            'wp_check_for_changed_slugs' => (function () use ($a) { wp_check_for_changed_slugs($a[0], (object) $a[1], (object) $a[2]); return null; })(),
            'wp_check_for_changed_dates' => (function () use ($a) { wp_check_for_changed_dates($a[0], (object) $a[1], (object) $a[2]); return null; })(),
            'wp_set_post_terms' => wprs_term_result(wp_set_post_terms($a[0], $a[1], $a[2], $a[3] ?? false)),
            'wp_set_post_tags' => wprs_term_result(wp_set_post_tags($a[0], $a[1], $a[2] ?? false)),
            'wp_add_post_tags' => wprs_term_result(wp_add_post_tags($a[0], $a[1])),
            'wp_set_post_categories' => wprs_term_result(wp_set_post_categories($a[0], $a[1], $a[2] ?? false)),
            '_wp_get_current_user' => (function () use ($a) {
                unset($_COOKIE[AUTH_COOKIE], $_COOKIE[LOGGED_IN_COOKIE]);
                $s = $a[0];
                switch ($s['kind'] ?? '') {
                    case 'user': $GLOBALS['current_user'] = new WP_User($s['id']); break;
                    case 'object': $GLOBALS['current_user'] = (object) ['ID' => $s['id']]; break;
                    case 'junk': $GLOBALS['current_user'] = 'junk'; break;
                    default: $GLOBALS['current_user'] = null;
                }
                foreach ([[1, AUTH_COOKIE, 'auth'], [2, LOGGED_IN_COOKIE, 'logged_in']] as [$i, $name, $scheme]) {
                    $c = $a[$i] ?? null;
                    if (is_array($c)) { $_COOKIE[$name] = wp_generate_auth_cookie($c['uid'], time() + $c['exp'], $scheme, $c['token']); }
                    elseif (null !== $c) { $_COOKIE[$name] = $c; }
                }
                try { $u = _wp_get_current_user(); return [(int) $u->ID, (int) $GLOBALS['current_user']->ID]; }
                finally { unset($_COOKIE[AUTH_COOKIE], $_COOKIE[LOGGED_IN_COOKIE]); wp_set_current_user(0); }
            })(),
            'seed_app_passwords' => (function () use ($a) {
                $a[0] = is_string($a[0]) ? get_user_by('login', $a[0])->ID : $a[0];
                $items = [];
                foreach ($a[1] as $it) {
                    $items[] = ['uuid' => $it['uuid'], 'app_id' => '', 'name' => $it['name'], 'password' => wp_fast_hash($it['raw']), 'created' => 1700000000,
                        'last_used' => null === $it['age'] ? null : time() - $it['age'], 'last_ip' => null];
                }
                update_user_meta($a[0], '_application_passwords', $items);
                return null;
            })(),
            'app_password_state' => (function () use ($a) {
                $a[0] = is_string($a[0]) ? get_user_by('login', $a[0])->ID : $a[0];
                $out = [];
                foreach ((array) get_user_meta($a[0], '_application_passwords', true) as $it) {
                    $lu = $it['last_used'];
                    $d = null === $lu ? null : time() - $lu;
                    $out[] = [$it['uuid'], null === $lu ? null : ($d < 10 ? 'now' : (abs($d - 100) < 10 ? 'age100' : (abs($d - 200000) < 10 ? 'age200000' : $lu))), $it['last_ip']];
                }
                return $out;
            })(),
            'wp_authenticate_application_password' => (function () use ($a) {
                $_SERVER['REMOTE_ADDR'] = '10.0.0.9';
                return wprs_auth_result(wp_authenticate_application_password(wprs_auth_arg($a[0]), $a[1], $a[2]));
            })(),
            'wp_validate_application_password' => (function () use ($a) {
                $_SERVER['REMOTE_ADDR'] = '10.0.0.9';
                unset($_SERVER['PHP_AUTH_USER'], $_SERVER['PHP_AUTH_PW']);
                if (null !== ($a[1] ?? null)) { $_SERVER['PHP_AUTH_USER'] = $a[1]; }
                if (null !== ($a[2] ?? null)) { $_SERVER['PHP_AUTH_PW'] = $a[2]; }
                try { return wp_validate_application_password($a[0]); } finally { unset($_SERVER['PHP_AUTH_USER'], $_SERVER['PHP_AUTH_PW']); }
            })(),
            'wp_authenticate_cookie' => (function () use ($a) {
                $c = $a[3] ?? null;
                unset($_COOKIE[AUTH_COOKIE]);
                if (is_array($c)) { $_COOKIE[AUTH_COOKIE] = wp_generate_auth_cookie($c['uid'], time() + $c['exp'], 'auth', $c['token']); }
                elseif (null !== $c) { $_COOKIE[AUTH_COOKIE] = $c; }
                try { return wprs_auth_result(wp_authenticate_cookie(wprs_auth_arg($a[0]), $a[1], $a[2])); }
                finally { unset($_COOKIE[AUTH_COOKIE]); }
            })(),
            'wp_authenticate_username_password' => wprs_auth_result(wp_authenticate_username_password(wprs_auth_arg($a[0]), $a[1], $a[2])),
            'wp_authenticate_email_password' => wprs_auth_result(wp_authenticate_email_password(wprs_auth_arg($a[0]), $a[1], $a[2])),
            'sanitize_user_field' => sanitize_user_field($a[0], $a[1], $a[2], $a[3]),
            'setup_userdata' => (function () use ($a) {
                foreach (['user_login', 'userdata', 'user_level', 'user_ID', 'user_email', 'user_url', 'user_identity'] as $g) { unset($GLOBALS[$g]); }
                setup_userdata($a[0]);
                $g = $GLOBALS;
                return ['user_ID' => $g['user_ID'], 'user_level' => $g['user_level'],
                    'userdata' => $g['userdata'] ? (int) $g['userdata']->ID : null, 'user_login' => $g['user_login'],
                    'user_email' => $g['user_email'], 'user_url' => $g['user_url'], 'user_identity' => $g['user_identity']];
            })(),
            'wp_get_all_sessions', 'wp_destroy_current_session', 'wp_destroy_other_sessions', 'wp_destroy_all_sessions' => (function () use ($call, $a) {
                wp_set_current_user((int) $a[0]);
                $_COOKIE[LOGGED_IN_COOKIE] = 'u|99|' . $a[1] . '|h';
                try {
                    $r = $call['fn']();
                    return $call['fn'] === 'wp_get_all_sessions' ? $r : null;
                } finally { unset($_COOKIE[LOGGED_IN_COOKIE]); wp_set_current_user(0); }
            })(),
            'set_activation_key' => (function () use ($a) {
                global $wpdb;
                $stored = ($a[3] ?? '') === 'raw' ? $a[1] : (time() - (int) ($a[2] ?? 0)) . ':' . wp_fast_hash($a[1]);
                $wpdb->update($wpdb->users, ['user_activation_key' => $stored], ['ID' => $a[0]]);
                clean_user_cache($a[0]);
                return null;
            })(),
            'check_password_reset_key' => wprs_auth_result(check_password_reset_key($a[0], $a[1])),
            'password_reset_roundtrip' => (function () use ($a) {
                $user = get_userdata($a[0]);
                $key = get_password_reset_key($user);
                if (is_wp_error($key)) { return wprs_auth_result($key); }
                return ['key_length' => strlen($key), 'check' => wprs_auth_result(check_password_reset_key($key, $user->user_login))];
            })(),
            'reset_password' => (function () use ($a) { reset_password(get_userdata($a[0]), $a[1]); return null; })(),
            'set_request_key' => (function () use ($a) {
                global $wpdb;
                $wpdb->update($wpdb->posts, ['post_password' => wp_fast_hash($a[1]), 'post_modified_gmt' => gmdate('Y-m-d H:i:s', time() - (int) ($a[2] ?? 0)),
                    'post_status' => $a[3] ?? 'request-pending'], ['ID' => $a[0]]);
                clean_post_cache($a[0]);
                return null;
            })(),
            'wp_validate_user_request_key' => (function () use ($a) {
                $r = wp_validate_user_request_key($a[0], $a[1]);
                return $r instanceof WP_Error ? ['class' => 'WP_Error', 'errors' => $r->errors] : $r;
            })(),
            'wp_generate_user_request_key' => (function () use ($a) {
                $key = wp_generate_user_request_key($a[0]);
                $r = wp_validate_user_request_key($a[0], $key);
                return ['key_length' => strlen($key), 'valid' => $r instanceof WP_Error ? ['class' => 'WP_Error', 'errors' => $r->errors] : $r];
            })(),
            'wp_list_users' => wp_list_users(array_merge($a[0] ?? [], ['echo' => false])),
            '_wp_privacy_account_request_confirmed_message' => _wp_privacy_account_request_confirmed_message($a[0]),
            '_wp_privacy_account_request_confirmed' => (function () use ($a) { _wp_privacy_account_request_confirmed($a[0]); return null; })(),
            'wp_authenticate_spam_check' => wprs_auth_result(wp_authenticate_spam_check(wprs_auth_arg($a[0]))),
            'wp_is_application_passwords_supported' => wp_is_application_passwords_supported(),
            'wp_is_application_passwords_available' => wp_is_application_passwords_available(),
            'validate_username' => validate_username($a[0]),
            'wp_get_password_hint' => wp_get_password_hint(),
            'wp_get_user_contact_methods' => wp_get_user_contact_methods($a[0] ?? null),
            '_wp_get_user_contactmethods' => _wp_get_user_contactmethods($a[0] ?? null),
            '_get_additional_user_keys' => _get_additional_user_keys($a[0] ?? null),
            'get_user_count' => get_user_count(),
            'wp_is_large_user_count' => wp_is_large_user_count(),
            'wp_is_password_reset_allowed_for_user' => wp_is_password_reset_allowed_for_user($a[0]),
            'get_blogs_of_user' => wprs_plain(get_blogs_of_user($a[0], $a[1] ?? false)),
            'is_user_member_of_blog' => is_user_member_of_blog($a[0]),
            'add_user_meta' => add_user_meta($a[0], $a[1], $a[2], $a[3] ?? false),
            'update_user_meta' => update_user_meta($a[0], $a[1], $a[2]),
            'delete_user_option' => delete_user_option($a[0], $a[1], $a[2] ?? false),
            'get_user' => (function () use ($a) { $u = get_user($a[0]); return $u ? (int) $u->ID : false; })(),
            'user_query_info' => (function () use ($a) {
                global $wpdb;
                $q = new WP_User_Query($a[0] ?? []);
                $ids = array_map(static fn($u) => (int) (is_object($u) ? $u->ID : $u), (array) $q->get_results());
                $m = new ReflectionMethod('WP_User_Query', 'generate_cache_key');
                return [$ids, (int) $q->get_total(), trim(preg_replace('/\s+/', ' ', $wpdb->remove_placeholder_escape($q->request))), $m->invoke($q, [], $q->request)];
            })(),
            'user_query_ops' => (function () use ($a) {
                $triggers = 0;
                add_action('wp_trigger_error_always_run', function () use (&$triggers) { $triggers++; }, 10, 9);
                $q = new WP_User_Query($a[0] ?? []);
                $out = [];
                foreach ($a[1] as $op) {
                    $before = $triggers;
                    [$name, $x, $y] = $op + [null, null, null];
                    switch ($name) {
                        case 'get': $v = $q->get($x); break;
                        case 'set': $q->set($x, $y); $v = null; break;
                        case '__get': $v = $q->{$x}; break;
                        case '__set': $q->{$x} = $y; $v = null; break;
                        case '__isset': $v = isset($q->{$x}); break;
                        case '__unset': unset($q->{$x}); $v = null; break;
                        case '__call': $v = $q->{$x}(); break;
                        case 'groups':
                            $m = new ReflectionMethod('WP_User_Query', 'get_cache_last_changed');
                            $v = count($m->invoke($q, $q->fill_query_vars($x)));
                            break;
                        case 'vars': $v = $q->query_vars; break;
                        default: throw new RuntimeException('unknown op');
                    }
                    $out[] = [$v, $triggers - $before];
                }
                return $out;
            })(),
            'wp_update_user' => (function () use ($a) {
                global $wpdb;
                $pointers = has_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users']);
                $r = wp_update_user(array_merge(['ID' => $a[0]], $a[1]));
                if (is_wp_error($r)) { return ['error:' . $r->get_error_code(), [], []]; }
                $user = $wpdb->get_row($wpdb->prepare("SELECT user_login, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name, user_pass FROM {$wpdb->users} WHERE ID = %d", $r), ARRAY_N);
                $meta = $wpdb->get_results($wpdb->prepare("SELECT meta_key, meta_value FROM {$wpdb->usermeta} WHERE user_id = %d ORDER BY umeta_id", $r), ARRAY_N);
                foreach ($meta as &$m) { if (is_serialized($m[1])) { $m[1] = json_encode(unserialize($m[1]), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE); } }
                return [(int) $r, $user, $meta];
            })(),
            'wp_insert_user' => (function () use ($a) {
                global $wpdb;
                // wp-admin's user_register pointer callback is not part of wp-includes/user.php.
                $pointers = has_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users']);
                if (false !== $pointers) { remove_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users'], $pointers); }
                try { $r = wp_insert_user($a[0]); } finally {
                    if (false !== $pointers) { add_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users'], $pointers); }
                }
                if (is_wp_error($r)) { return ['error:' . $r->get_error_code(), [], []]; }
                $user = $wpdb->get_row($wpdb->prepare("SELECT user_login, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name, user_pass FROM {$wpdb->users} WHERE ID = %d", $r), ARRAY_N);
                $meta = $wpdb->get_results($wpdb->prepare("SELECT meta_key, meta_value FROM {$wpdb->usermeta} WHERE user_id = %d ORDER BY umeta_id", $r), ARRAY_N);
                foreach ($meta as &$m) { if (is_serialized($m[1])) { $m[1] = json_encode(unserialize($m[1]), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE); } }
                return [(int) $r, $user, $meta];
            })(),
            'get_users' => array_map(static fn($u) => $u instanceof WP_User ? (int) $u->ID : $u, get_users($a[0] ?? [])),
            'new_user_email_admin_notice' => (function () use ($a) {
                $old_page = $GLOBALS['pagenow'] ?? null;
                $old_get = $_GET;
                $GLOBALS['pagenow'] = $a[0] ?? '';
                if (!empty($a[1])) { $_GET['updated'] = '1'; } else { unset($_GET['updated']); }
                wp_set_current_user((int) ($a[2] ?? 0));
                ob_start();
                try { new_user_email_admin_notice(); return ob_get_clean(); } finally {
                    $GLOBALS['pagenow'] = $old_page;
                    $_GET = $old_get;
                    wp_set_current_user(0);
                }
            })(),
            'wp_user_personal_data_exporter' => wp_user_personal_data_exporter($a[0] ?? ''),
            'wp_user_request_action_description' => wp_user_request_action_description($a[0] ?? ''),
            'reset_privacy_request' => (function () use ($a) {
                global $wpdb;
                $wpdb->update($wpdb->posts, ['post_status' => $a[1], 'post_name' => $a[2] ?? 'export_personal_data'], ['ID' => (int) $a[0]]);
                delete_post_meta((int) $a[0], '_wp_admin_notified');
                delete_post_meta((int) $a[0], '_wp_user_notified');
                clean_post_cache((int) $a[0]);
                return true;
            })(),
            'wp_send_user_request' => wprs_capture_mail(static fn() => wp_send_user_request((int) $a[0])),
            '_wp_privacy_send_request_confirmation_notification' => wprs_capture_mail(static fn() => _wp_privacy_send_request_confirmation_notification((int) $a[0])),
            '_wp_privacy_send_erasure_fulfillment_notification' => wprs_capture_mail(static fn() => _wp_privacy_send_erasure_fulfillment_notification((int) $a[0])),
            'wp_dropdown_users' => wp_dropdown_users(array_merge($a[0] ?? [], ['echo' => false])),
            'reset_password_call' => (function () use ($a) {
                $u = get_user_by('id', (int) $a[0]);
                if ($u) { reset_password($u, $a[1]); }
                return true;
            })(),
            'wp_insert_attachment' => wp_insert_attachment($a[0] ?? [], $a[1] ?? false, (int) ($a[2] ?? 0)),
            'register_new_user' => (function () use ($a) {
                $pointers = has_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users']);
                if (false !== $pointers) { remove_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users'], $pointers); }
                $skip_mail = static fn() => true;
                add_filter('pre_wp_mail', $skip_mail, 99);
                try { $r = register_new_user($a[0] ?? '', $a[1] ?? ''); } finally {
                    remove_filter('pre_wp_mail', $skip_mail, 99);
                    if (false !== $pointers) { add_action('user_register', ['WP_Internal_Pointers', 'dismiss_pointers_for_new_users'], $pointers); }
                }
                return is_wp_error($r) ? 'error:' . $r->get_error_code() : (int) $r;
            })(),
            'retrieve_password' => (function () use ($a) {
                $skip_mail = static fn() => true;
                add_filter('pre_wp_mail', $skip_mail, 99);
                try { $r = retrieve_password($a[0] ?? ''); } finally { remove_filter('pre_wp_mail', $skip_mail, 99); }
                return is_wp_error($r) ? 'error:' . $r->get_error_code() : $r;
            })(),
            'wp_signon' => (function () use ($a) {
                $no_cookie = static fn() => false;
                add_filter('send_auth_cookies', $no_cookie, 99);
                try { $r = wp_signon($a[0] ?? [], $a[1] ?? ''); } finally { remove_filter('send_auth_cookies', $no_cookie, 99); }
                return is_wp_error($r) ? 'error:' . $r->get_error_code() : (int) $r->ID;
            })(),
            'wp_user_request_new' => (function () use ($a) {
                $p = get_post((int) ($a[0] ?? 0));
                if (!$p) { return null; }
                return get_object_vars(new WP_User_Request($p));
            })(),
            'session_tokens_op' => (function () use ($a) {
                $op = $a[0] ?? '';
                $uid = (int) ($a[1] ?? 0);
                $mgr = new class($uid) extends WP_User_Meta_Session_Tokens {
                    public function __construct($uid) { parent::__construct($uid); }
                    public function p_get_sessions() { return $this->get_sessions(); }
                    public function p_prepare_session($s) { return $this->prepare_session($s); }
                    public function p_update_sessions($s) { $this->update_sessions($s); return true; }
                    public function p_destroy_other($v) { $this->destroy_other_sessions($v); return true; }
                    public function p_destroy_all() { $this->destroy_all_sessions(); return true; }
                };
                return match ($op) {
                    'prepare_session' => $mgr->p_prepare_session($a[2] ?? null),
                    'get_sessions' => $mgr->p_get_sessions(),
                    'update_sessions' => $mgr->p_update_sessions($a[2] ?? []),
                    'destroy_other_sessions' => $mgr->p_destroy_other((string) ($a[2] ?? '')),
                    'destroy_all_sessions' => $mgr->p_destroy_all(),
                    'drop_sessions' => (function () { WP_User_Meta_Session_Tokens::drop_sessions(); return true; })(),
                    'base_drop_sessions' => (function () { WP_Session_Tokens::drop_sessions(); return true; })(),
                    'get_instance' => get_class(WP_Session_Tokens::get_instance($uid)),
                    'hash_token' => (function () use ($a, $uid) {
                        $m = new ReflectionMethod(WP_Session_Tokens::class, 'hash_token');
                        $m->setAccessible(true);
                        return $m->invoke(WP_Session_Tokens::get_instance($uid), (string) ($a[2] ?? ''));
                    })(),
                    'is_still_valid' => (function () use ($a, $uid) {
                        $m = new ReflectionMethod(WP_Session_Tokens::class, 'is_still_valid');
                        $m->setAccessible(true);
                        return $m->invoke(WP_Session_Tokens::get_instance($uid), $a[2] ?? []);
                    })(),
                    'update' => (function () use ($a, $uid) {
                        WP_Session_Tokens::get_instance($uid)->update((string) ($a[2] ?? ''), $a[3] ?? []);
                        return true;
                    })(),
                    'get' => WP_Session_Tokens::get_instance($uid)->get((string) ($a[2] ?? '')),
                    'verify' => WP_Session_Tokens::get_instance($uid)->verify((string) ($a[2] ?? '')),
                    'get_all' => WP_Session_Tokens::get_instance($uid)->get_all(),
                    'destroy' => (function () use ($a, $uid) {
                        WP_Session_Tokens::get_instance($uid)->destroy((string) ($a[2] ?? ''));
                        return true;
                    })(),
                    'destroy_others' => (function () use ($a, $uid) {
                        WP_Session_Tokens::get_instance($uid)->destroy_others((string) ($a[2] ?? ''));
                        return true;
                    })(),
                    'destroy_all' => (function () use ($uid) {
                        WP_Session_Tokens::get_instance($uid)->destroy_all();
                        return true;
                    })(),
                    'destroy_all_for_all_users' => (function () {
                        WP_Session_Tokens::destroy_all_for_all_users();
                        return true;
                    })(),
                    default => null,
                };
            })(),
            'roles_op' => (function () use ($a) {
                $op = (string) ($a[0] ?? '');
                return match ($op) {
                    'wp_role_has_cap' => (function () use ($a) {
                        $r = new WP_Role((string) ($a[1] ?? ''), $a[2] ?? []);
                        return $r->has_cap((string) ($a[3] ?? ''));
                    })(),
                    'wp_roles_info' => (function () use ($a) {
                        $rs = new WP_Roles($a[1] ?? null);
                        $role = $rs->get_role((string) ($a[2] ?? ''));
                        return [
                            'site_id' => $rs->get_site_id(),
                            'names' => $rs->get_names(),
                            'role' => $role ? ['name' => $role->name, 'capabilities' => $role->capabilities] : null,
                        ];
                    })(),
                    'wp_roles_reinit' => (function () {
                        $rs = new WP_Roles();
                        $rs->reinit();
                        $call_ok = $rs->_init();
                        $call_bad = $rs->nonexistent_method();
                        return [
                            'site_id' => $rs->get_site_id(),
                            'names' => $rs->get_names(),
                            'call_init' => $call_ok,
                            'call_bad' => $call_bad,
                        ];
                    })(),
                    'get_role' => (function () use ($a) {
                        $r = get_role((string) ($a[1] ?? ''));
                        return $r ? ['name' => $r->name, 'capabilities' => $r->capabilities] : null;
                    })(),
                    'current_user_can_for_site' => (function () use ($a) {
                        $prev = get_current_user_id();
                        wp_set_current_user((int) ($a[1] ?? 0));
                        try {
                            return current_user_can_for_site((int) ($a[2] ?? 1), (string) ($a[3] ?? ''));
                        } finally {
                            wp_set_current_user($prev);
                        }
                    })(),
                    'user_can_for_site' => user_can_for_site((int) ($a[1] ?? 0), $a[2] ?? 0, (string) ($a[3] ?? '')),
                    'get_super_admins' => get_super_admins(),
                    'grant_super_admin' => grant_super_admin((int) ($a[1] ?? 0)),
                    'revoke_super_admin' => revoke_super_admin((int) ($a[1] ?? 0)),
                    default => null,
                };
            })(),
            'get_post_format_slugs' => get_post_format_slugs(),
            'get_post_format_string' => get_post_format_string($a[0] ?? ''),
            'has_post_format' => has_post_format($a[0] ?? [], (int) ($a[1] ?? 0)),
            'set_post_format' => (function () use ($a) { set_post_format((int) ($a[0] ?? 0), (string) ($a[1] ?? '')); return true; })(),
            'get_post_format_link' => get_post_format_link((string) ($a[0] ?? '')),
            '_post_format_link' => _post_format_link((string) ($a[0] ?? ''), (object) ($a[1] ?? []), (string) ($a[2] ?? '')),
            '_post_format_get_term' => (function () use ($a) {
                $t = is_array($a[0] ?? null) ? (object) $a[0] : ($a[0] ?? null);
                $r = _post_format_get_term($t);
                return is_object($r) ? get_object_vars($r) : $r;
            })(),
            '_post_format_get_terms' => (function () use ($a) {
                $terms = array_map(static fn($x) => is_array($x) ? (object) $x : $x, $a[0] ?? []);
                $res = _post_format_get_terms($terms, $a[1] ?? [], $a[2] ?? []);
                return array_map(static fn($x) => is_object($x) ? get_object_vars($x) : $x, $res);
            })(),
            '_post_format_wp_get_object_terms' => (function () use ($a) {
                $terms = array_map(static fn($x) => is_array($x) ? (object) $x : $x, $a[0] ?? []);
                $res = _post_format_wp_get_object_terms($terms);
                return array_map(static fn($x) => is_object($x) ? get_object_vars($x) : $x, $res);
            })(),
            'wp_is_post_revision' => wp_is_post_revision((int) ($a[0] ?? 0)),
            '_wp_get_post_revision_version' => _wp_get_post_revision_version($a[0] ?? null),
            'wp_get_post_revisions_url' => wp_get_post_revisions_url((int) ($a[0] ?? 0)),
            '_wp_copy_post_meta' => (function () use ($a) { _wp_copy_post_meta((int) $a[0], (int) $a[1], (string) $a[2]); return true; })(),
            'wp_save_revisioned_meta_fields' => (function () use ($a) { wp_save_revisioned_meta_fields((int) $a[0], (int) $a[1]); return true; })(),
            'wp_restore_post_revision_meta' => (function () use ($a) { wp_restore_post_revision_meta((int) $a[0], (int) $a[1]); return true; })(),
            'wp_restore_post_revision' => wp_restore_post_revision((int) ($a[0] ?? 0), $a[1] ?? null),
            'wp_check_revisioned_meta_fields_have_changed' => (function () use ($a) {
                $rev = get_post((int) $a[1]);
                $post = get_post((int) $a[2]);
                return ($rev && $post) ? wp_check_revisioned_meta_fields_have_changed((bool) $a[0], $rev, $post) : (bool) $a[0];
            })(),
            '_wp_upgrade_revisions_of_post' => (function () use ($a) {
                $post = get_post((int) $a[0]);
                $revs = array_values(array_filter(array_map('get_post', $a[1] ?? [])));
                return $post ? _wp_upgrade_revisions_of_post($post, $revs) : false;
            })(),
            '_wp_preview_post_thumbnail_filter' => (function () use ($a) {
                $prev_post = $GLOBALS['post'] ?? null;
                $prev_req = $_REQUEST;
                $GLOBALS['post'] = ($a[3] ?? 0) ? get_post((int) $a[3]) : null;
                if (($a[4] ?? null) !== null) { $_REQUEST['_thumbnail_id'] = $a[4]; } else { unset($_REQUEST['_thumbnail_id']); }
                if (($a[5] ?? null) !== null) { $_REQUEST['preview_id'] = $a[5]; } else { unset($_REQUEST['preview_id']); }
                try { return _wp_preview_post_thumbnail_filter($a[0] ?? null, (int) ($a[1] ?? 0), (string) ($a[2] ?? '')); }
                finally { $GLOBALS['post'] = $prev_post; $_REQUEST = $prev_req; }
            })(),
            '_wp_preview_meta_filter' => (function () use ($a) {
                $prev_post = $GLOBALS['post'] ?? null;
                $GLOBALS['post'] = ($a[4] ?? 0) ? get_post((int) $a[4]) : null;
                try { return _wp_preview_meta_filter($a[0] ?? null, (int) ($a[1] ?? 0), (string) ($a[2] ?? ''), (bool) ($a[3] ?? false)); }
                finally { $GLOBALS['post'] = $prev_post; }
            })(),
            '_wp_preview_terms_filter' => (function () use ($a) {
                $prev_post = $GLOBALS['post'] ?? null;
                $prev_req = $_REQUEST;
                $GLOBALS['post'] = ($a[3] ?? 0) ? get_post((int) $a[3]) : null;
                if (($a[4] ?? null) !== null) { $_REQUEST['post_format'] = $a[4]; } else { unset($_REQUEST['post_format']); }
                try {
                    $res = _wp_preview_terms_filter($a[0] ?? [], (int) ($a[1] ?? 0), (string) ($a[2] ?? ''));
                    if (is_array($res)) {
                        return array_map(static fn($t) => $t instanceof WP_Term ? ['term_id' => (int) $t->term_id, 'slug' => $t->slug, 'taxonomy' => $t->taxonomy] : $t, $res);
                    }
                    return $res;
                } finally { $GLOBALS['post'] = $prev_post; $_REQUEST = $prev_req; }
            })(),
            '_set_preview' => (function () use ($a) {
                $p = get_post((int) ($a[0] ?? 0));
                if (!$p) { return false; }
                $r = _set_preview(clone $p);
                remove_filter('get_the_terms', '_wp_preview_terms_filter', 10);
                remove_filter('get_post_metadata', '_wp_preview_post_thumbnail_filter', 10);
                remove_filter('get_post_metadata', '_wp_preview_meta_filter', 10);
                return $r ? ['ID' => (int) $r->ID, 'post_title' => $r->post_title, 'post_content' => $r->post_content, 'post_excerpt' => $r->post_excerpt] : false;
            })(),
            'meta_query_op' => (function () use ($a, $wpdb) {
                $op = (string) ($a[0] ?? '');
                $mq = new class($a[1] ?? []) extends WP_Meta_Query {
                    public function p_get_sql_clauses() { return $this->get_sql_clauses(); }
                };
                if ($op === 'has_or_relation') { return $mq->has_or_relation(); }
                if ($op === 'get_sql_clauses') {
                    $mq->meta_table = $wpdb->postmeta;
                    $mq->meta_id_column = 'post_id';
                    $mq->primary_table = $wpdb->posts;
                    $mq->primary_id_column = 'ID';
                    return $mq->p_get_sql_clauses();
                }
                $sql = $mq->get_sql('post', $wpdb->posts, 'ID');
                return match ($op) {
                    'get_clauses' => $mq->get_clauses(),
                    'get_sql' => $sql,
                    default => null,
                };
            })(),
            'date_query_op' => (function () use ($a) {
                $op = (string) ($a[0] ?? '');
                $dq = new class($a[1] ?? []) extends WP_Date_Query {
                    public function p_get_sql_clauses() { return $this->get_sql_clauses(); }
                    public function p_get_sql_for_subquery($q) { return $this->get_sql_for_subquery($q); }
                };
                return match ($op) {
                    'get_sql_clauses' => $dq->p_get_sql_clauses(),
                    'get_sql_for_subquery' => $dq->p_get_sql_for_subquery($a[2] ?? []),
                    default => null,
                };
            })(),
            'post_thumbnail_op' => (function () use ($a) {
                $op = (string) ($a[0] ?? '');
                return match ($op) {
                    'get_the_post_thumbnail' => get_the_post_thumbnail((int) ($a[1] ?? 0), (string) ($a[2] ?? 'post-thumbnail')),
                    'get_the_post_thumbnail_url' => get_the_post_thumbnail_url((int) ($a[1] ?? 0), (string) ($a[2] ?? 'post-thumbnail')),
                    'the_post_thumbnail_url' => (function () use ($a) {
                        $prev = $GLOBALS['post'] ?? null;
                        $GLOBALS['post'] = get_post((int) ($a[1] ?? 0));
                        ob_start();
                        try { the_post_thumbnail_url((string) ($a[2] ?? 'post-thumbnail')); return ob_get_clean(); }
                        finally { $GLOBALS['post'] = $prev; }
                    })(),
                    'get_the_post_thumbnail_caption' => get_the_post_thumbnail_caption((int) ($a[1] ?? 0)),
                    'the_post_thumbnail_caption' => (function () use ($a) {
                        ob_start();
                        the_post_thumbnail_caption((int) ($a[1] ?? 0));
                        return ob_get_clean();
                    })(),
                    'update_post_thumbnail_cache' => (function () use ($a) {
                        $q = new WP_Query();
                        $q->posts = array_values(array_filter(array_map('get_post', $a[1] ?? [])));
                        update_post_thumbnail_cache($q);
                        return (bool) $q->thumbnails_cached;
                    })(),
                    default => null,
                };
            })(),
            'network_query_op' => (function () use ($a, $wpdb) {
                require_once ABSPATH . WPINC . '/class-wp-network.php';
                require_once ABSPATH . WPINC . '/class-wp-network-query.php';
                require_once ABSPATH . WPINC . '/ms-network.php';
                $op = (string) ($a[0] ?? '');
                $prev_site = $wpdb->site;
                $wpdb->site = $wpdb->prefix . 'site';
                try {
                    if ($op === 'query') {
                        wp_cache_flush();
                        $q = new WP_Network_Query();
                        $ret = $q->query($a[1] ?? []);
                        $fmt = static function ($v) {
                            if (is_array($v)) {
                                return array_map(static fn($x) => $x instanceof WP_Network ? ['id' => (int) $x->id, 'domain' => $x->domain, 'path' => $x->path] : $x, $v);
                            }
                            return $v;
                        };
                        return [
                            'return' => $fmt($ret),
                            'networks' => $fmt($q->networks),
                            'found_networks' => (int) $q->found_networks,
                            'max_num_pages' => (int) $q->max_num_pages,
                        ];
                    }
                    $sub = new class() extends WP_Network_Query {
                        public function p_parse_order($o) { return $this->parse_order($o); }
                        public function p_parse_orderby($o) { return $this->parse_orderby($o); }
                        public function p_get_search_sql($s, $cols) { return $this->get_search_sql($s, $cols); }
                    };
                    return match ($op) {
                        'parse_order' => array_map(static fn($o) => $sub->p_parse_order($o), $a[1] ?? []),
                        'parse_orderby' => array_map(static fn($o) => $sub->p_parse_orderby($o), $a[1] ?? []),
                        'get_search_sql' => $wpdb->remove_placeholder_escape($sub->p_get_search_sql((string) ($a[1] ?? ''), array_map(static fn($c) => $wpdb->site . '.' . $c, $a[2] ?? []))),
                        default => null,
                    };
                } finally {
                    $wpdb->site = $prev_site;
                }
            })(),
            'site_query_op' => (function () use ($a, $wpdb) {
                require_once ABSPATH . WPINC . '/class-wp-site.php';
                require_once ABSPATH . WPINC . '/class-wp-site-query.php';
                require_once ABSPATH . WPINC . '/ms-site.php';
                $op = (string) ($a[0] ?? '');
                $prev_blogs = $wpdb->blogs;
                $prev_blogmeta = $wpdb->blogmeta;
                $wpdb->blogs = $wpdb->prefix . 'blogs';
                $wpdb->blogmeta = $wpdb->prefix . 'blogmeta';
                try {
                    if ($op === 'query') {
                        wp_cache_flush();
                        $q = new WP_Site_Query();
                        $ret = $q->query($a[1] ?? []);
                        $fmt = static function ($v) {
                            if (is_array($v)) {
                                return array_map(static fn($x) => $x instanceof WP_Site ? $x->to_array() : $x, $v);
                            }
                            return $v;
                        };
                        return [
                            'return' => $fmt($ret),
                            'sites' => $fmt($q->sites),
                            'found_sites' => (int) $q->found_sites,
                            'max_num_pages' => (int) $q->max_num_pages,
                        ];
                    }
                    $sub = new class() extends WP_Site_Query {
                        public function p_parse_order($o) { return $this->parse_order($o); }
                        public function p_parse_orderby($o) { return $this->parse_orderby($o); }
                        public function p_get_search_sql($s, $cols) { return $this->get_search_sql($s, $cols); }
                    };
                    return match ($op) {
                        'parse_order' => array_map(static fn($o) => $sub->p_parse_order($o), $a[1] ?? []),
                        'parse_orderby' => array_map(static fn($o) => $sub->p_parse_orderby($o), $a[1] ?? []),
                        'get_search_sql' => $wpdb->remove_placeholder_escape($sub->p_get_search_sql((string) ($a[1] ?? ''), $a[2] ?? [])),
                        default => null,
                    };
                } finally {
                    $wpdb->blogs = $prev_blogs;
                    $wpdb->blogmeta = $prev_blogmeta;
                }
            })(),
            'wp_site_op' => (function () use ($a, $wpdb) {
                require_once ABSPATH . WPINC . '/class-wp-site.php';
                require_once ABSPATH . WPINC . '/ms-blogs.php';
                $op = (string) ($a[0] ?? '');
                $prev_blogs = $wpdb->blogs;
                $wpdb->blogs = $wpdb->prefix . 'blogs';
                try {
                    wp_cache_flush();
                    if ($op === 'get_instance') {
                        $s = WP_Site::get_instance((int) ($a[1] ?? 0));
                        return $s ? $s->to_array() : false;
                    }
                    if ($op === 'props') {
                        $s = new WP_Site((object) ($a[1] ?? []));
                        $s->id = '7';
                        $s->network_id = '2';
                        $s->custom_field = 'hello';
                        return [
                            'id' => $s->id,
                            'network_id' => $s->network_id,
                            'blogname' => $s->blogname,
                            'isset_id' => isset($s->id),
                            'isset_network_id' => isset($s->network_id),
                            'isset_blogname' => isset($s->blogname),
                            'isset_custom' => isset($s->custom_field),
                            'isset_missing' => isset($s->missing_prop),
                            'array' => $s->to_array(),
                        ];
                    }
                    if ($op === 'get_details') {
                        $s = WP_Site::get_instance((int) ($a[1] ?? 1));
                        if (!$s) { return false; }
                        $m = new ReflectionMethod(WP_Site::class, 'get_details');
                        $m->setAccessible(true);
                        $d = $m->invoke($s);
                        return is_object($d) ? get_object_vars($d) : $d;
                    }
                    return null;
                } finally {
                    $wpdb->blogs = $prev_blogs;
                }
            })(),
            'wp_network_op' => (function () use ($a, $wpdb) {
                require_once ABSPATH . WPINC . '/class-wp-network.php';
                require_once ABSPATH . WPINC . '/class-wp-network-query.php';
                require_once ABSPATH . WPINC . '/ms-network.php';
                require_once ABSPATH . WPINC . '/class-wp-site.php';
                require_once ABSPATH . WPINC . '/class-wp-site-query.php';
                require_once ABSPATH . WPINC . '/ms-site.php';
                $op = (string) ($a[0] ?? '');
                $prev_site = $wpdb->site;
                $prev_blogs = $wpdb->blogs;
                $wpdb->site = $wpdb->prefix . 'site';
                $wpdb->blogs = $wpdb->prefix . 'blogs';
                try {
                    wp_cache_flush();
                    if ($op === 'get_instance') {
                        $n = WP_Network::get_instance((int) ($a[1] ?? 0));
                        if (!$n) { return false; }
                        return [
                            'id' => $n->id,
                            'domain' => $n->domain,
                            'path' => $n->path,
                            'cookie_domain' => $n->cookie_domain,
                            'site_name' => $n->site_name,
                        ];
                    }
                    if ($op === 'props') {
                        $n = new WP_Network((object) ($a[1] ?? []));
                        $n->id = 5;
                        $n->site_id = 42;
                        return [
                            'id' => $n->id,
                            'blog_id' => $n->blog_id,
                            'site_id' => $n->site_id,
                            'domain' => $n->domain,
                            'path' => $n->path,
                            'cookie_domain' => $n->cookie_domain,
                            'site_name' => $n->site_name,
                            'isset_id' => isset($n->id),
                            'isset_blog_id' => isset($n->blog_id),
                            'isset_site_id' => isset($n->site_id),
                            'isset_missing' => isset($n->nope),
                        ];
                    }
                    if ($op === 'get_main_site_id') {
                        $n = new WP_Network((object) ($a[1] ?? []));
                        return $n->site_id;
                    }
                    if ($op === 'get_by_path') {
                        $r = WP_Network::get_by_path((string) ($a[1] ?? ''), (string) ($a[2] ?? ''), $a[3] ?? null);
                        if ($r instanceof WP_Network) {
                            return [
                                'id' => $r->id,
                                'domain' => $r->domain,
                                'path' => $r->path,
                                'cookie_domain' => $r->cookie_domain,
                                'site_name' => $r->site_name,
                            ];
                        }
                        return $r;
                    }
                    return null;
                } finally {
                    $wpdb->site = $prev_site;
                    $wpdb->blogs = $prev_blogs;
                }
            })(),
            'post_type_rest_op' => (function () use ($a) {
                $pt = get_post_type_object((string) ($a[0] ?? ''));
                if (!$pt) { return null; }
                $c1 = $pt->get_rest_controller();
                $c2 = $pt->get_revisions_rest_controller();
                $c3 = $pt->get_autosave_rest_controller();
                return [
                    'rest' => $c1 ? get_class($c1) : null,
                    'revisions' => $c2 ? get_class($c2) : null,
                    'autosave' => $c3 ? get_class($c3) : null,
                ];
            })(),
            'revision_extra_op' => (function () use ($a) {
                $op = (string) ($a[0] ?? '');
                if ($op === '_show_post_preview') {
                    $prev_get = $_GET;
                    $prev_uid = get_current_user_id();
                    wp_set_current_user((int) ($a[1] ?? 0));
                    $_GET = [];
                    $pid = (int) ($a[2] ?? 0);
                    $mode = (string) ($a[3] ?? 'missing');
                    if ($mode === 'valid') {
                        $_GET['preview_id'] = (string) $pid;
                        $_GET['preview_nonce'] = wp_create_nonce('post_preview_' . $pid);
                    } elseif ($mode === 'bad') {
                        $_GET['preview_id'] = (string) $pid;
                        $_GET['preview_nonce'] = 'badnonce';
                    }
                    remove_filter('the_preview', '_set_preview');
                    $died = false;
                    $die_handler = static function () use (&$died) { $died = true; throw new RuntimeException('wp_die'); };
                    add_filter('wp_die_handler', static fn() => $die_handler);
                    try {
                        _show_post_preview();
                        $has = (bool) has_filter('the_preview', '_set_preview');
                        return ['ok' => true, 'has_filter' => $has];
                    } catch (RuntimeException $e) {
                        return ['ok' => false, 'died' => $died];
                    } finally {
                        remove_all_filters('wp_die_handler');
                        remove_filter('the_preview', '_set_preview');
                        $_GET = $prev_get;
                        wp_set_current_user($prev_uid);
                    }
                }
                if ($op === 'prune') {
                    $pid = (int) ($a[1] ?? 0);
                    $keep = (int) ($a[2] ?? 1);
                    $keep_cb = static fn() => $keep;
                    $no_chk = static fn() => false;
                    add_filter('wp_revisions_to_keep', $keep_cb, 10);
                    add_filter('wp_save_post_revision_check_for_changes', $no_chk, 10);
                    try {
                        wp_save_post_revision($pid);
                    } finally {
                        remove_filter('wp_revisions_to_keep', $keep_cb, 10);
                        remove_filter('wp_save_post_revision_check_for_changes', $no_chk, 10);
                    }
                    $revs = wp_get_post_revisions($pid);
                    return count($revs);
                }
                return null;
            })(),
            default => throw new RuntimeException('unknown call'),
        };
        $row['value'] = wprs_url_transport(wprs_plain($value));
        if ($wpdb->last_error) { $row = ['error' => 'database error']; }
    } catch (Throwable $error) {
        $row['error'] = 'php: ' . get_class($error);
    }
    restore_error_handler();
    foreach ($callFilters as [$hook, $f, $hookPriority]) { remove_filter($hook, $f, $hookPriority); }
    if ($callCounts) { $row['counts'] = $callCounts; }
    if (isset($call['uids'])) { $row['dump'] = wprs_dump_users($call['uids']); }
    if (isset($call['ids'])) { $row['dump'] = wprs_dump($call['ids']); }
    if (!empty($call['dump_result']) && isset($row['value']) && is_int($row['value'])) { $row['dump'] = wprs_dump([$row['value']]); }
    if ($notices) { $row['notices'] = $notices; }
    $out[] = $row;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE);
