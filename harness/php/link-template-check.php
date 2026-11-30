<?php
// link-template.php URL builder oracle, compared with `wprs link-template-check`.
// The harness stores the permalink structure before each run so that the
// rewrite and taxonomy registrations see it at boot. Missing posts and terms give false.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
// WP-CLI installs priority-0 closures on site_url and home_url that force the
// scheme of its --url; pinned WordPress has none, so remove them.
remove_all_filters('site_url');
remove_all_filters('home_url');
$out = [];
$privacy_original = get_option('wp_page_for_privacy_policy');
foreach ($programs as $program) {
    $results = [];
    foreach ($program['calls'] as $c) {
        if (isset($c['uri'])) {
            $_SERVER['REQUEST_URI'] = $c['uri'];
            $q = new WP_Query();
            $q->max_num_pages = $c['max'];
            $q->query_vars['paged'] = $c['paged'];
            $q->is_single = $c['single'];
            $q->is_singular = $c['singular'];
            $GLOBALS['wp_query'] = $q;
            $GLOBALS['wp_the_query'] = $q;
            $GLOBALS['paged'] = $c['paged'];
        }
        if (isset($c['post'])) {
            $post_obj = get_post($c['post']);
            $GLOBALS['post'] = $post_obj ?: null;
            $q = new WP_Query();
            $q->is_single = true;
            $q->is_singular = true;
            $q->is_attachment = $post_obj && 'attachment' === $post_obj->post_type;
            $GLOBALS['wp_query'] = $q;
            $GLOBALS['wp_the_query'] = $q;
        }
        if (isset($c['echo'])) {
            $post_obj = get_post($c['post']);
            $GLOBALS['post'] = $post_obj ?: null;
            $GLOBALS['wp_query'] = new WP_Query();
            $GLOBALS['wp_the_query'] = $GLOBALS['wp_query'];
        }
        $id = $c['id'] ?? 0;
        wp_set_current_user($c['user'] ?? 0);
        switch ($c['fn']) {
            case 'get_permalink':
            case 'get_the_permalink':
            case 'get_post_permalink':
            case 'get_page_link':
            case '_get_page_link':
            case 'get_attachment_link':
            case 'get_post_comments_feed_link':
                $fn = $c['fn'];
                // The Rust side models an absent post as false (get_post() null).
                $r = get_post($id) ? $fn($id) : false;
                break;
            case 'get_year_link':
                $r = get_year_link($c['year']);
                break;
            case 'get_month_link':
                $r = get_month_link($c['year'], $c['month']);
                break;
            case 'get_day_link':
                $r = get_day_link($c['year'], $c['month'], $c['day']);
                break;
            case 'get_feed_link':
                $r = get_feed_link($c['feed']);
                break;
            case 'get_search_link':
                $r = get_search_link($c['query']);
                break;
            case 'get_search_feed_link':
                $r = get_search_feed_link($c['query'], $c['feed'] ?? '');
                break;
            case 'get_search_comments_feed_link':
                $r = get_search_comments_feed_link($c['query'], $c['feed'] ?? '');
                break;
            case 'get_category_feed_link':
            case 'get_tag_feed_link':
                $r = ($c['fn'])($id);
                break;
            case 'get_post_type_archive_link':
                $r = get_post_type_archive_link($c['post_type']);
                break;
            case 'get_post_type_archive_feed_link':
                $r = get_post_type_archive_feed_link($c['post_type'], $c['feed']);
                break;
            case 'get_preview_post_link':
                $r = get_post($id) ? get_preview_post_link($id) : false;
                break;
            case 'get_preview_post_link_with':
                $r = get_preview_post_link($id, $c['query_args'], $c['preview_link']);
                break;
            case 'get_author_feed_link':
                $r = get_author_feed_link($id);
                break;
            case 'get_term_feed_link':
                $r = get_term_feed_link($id, $c['taxonomy']);
                break;
            case 'user_trailingslashit':
                $r = user_trailingslashit($c['url'], $c['type']);
                break;
            case 'set_url_scheme':
                $r = set_url_scheme($c['url'], $c['scheme'] ?? null);
                break;
            case 'site_url':
            case 'network_site_url':
            case 'home_url':
            case 'network_home_url':
            case 'includes_url':
                $r = ($c['fn'])($c['path'], $c['scheme'] ?? null);
                break;
            case 'get_site_url':
            case 'get_home_url':
                $r = ($c['fn'])(null, $c['path'], $c['scheme'] ?? null);
                break;
            case 'admin_url':
            case 'network_admin_url':
            case 'user_admin_url':
            case 'self_admin_url':
                $r = array_key_exists('scheme', $c) && null !== $c['scheme'] ? ($c['fn'])($c['path'], $c['scheme']) : ($c['fn'])($c['path']);
                break;
            case 'get_admin_url':
                $r = array_key_exists('scheme', $c) && null !== $c['scheme'] ? get_admin_url(null, $c['path'], $c['scheme']) : get_admin_url(null, $c['path']);
                break;
            case 'get_theme_file_uri':
            case 'get_parent_theme_file_uri':
                $r = ($c['fn'])($c['path']);
                break;
            case 'content_url':
                $r = content_url($c['path']);
                break;
            case 'wp_force_plain_post_permalink':
                $r = wp_force_plain_post_permalink($id);
                break;
            case 'get_privacy_policy_url':
            case 'get_the_privacy_policy_link':
            case 'the_privacy_policy_link':
                update_option('wp_page_for_privacy_policy', $c['page']);
                $fn = $c['fn'];
                if ('get_privacy_policy_url' === $fn) {
                    $r = get_privacy_policy_url();
                } elseif ('get_the_privacy_policy_link' === $fn) {
                    $r = get_the_privacy_policy_link($c['before'], $c['after']);
                } else {
                    ob_start();
                    the_privacy_policy_link($c['before'], $c['after']);
                    $r = ob_get_clean();
                }
                break;
            case 'get_dashboard_url':
                $r = get_dashboard_url($id, $c['path']);
                break;
            case 'get_edit_profile_url':
            case 'get_edit_user_link':
                $r = ($c['fn'])($id);
                break;
            case 'get_edit_comment_link':
                $r = get_edit_comment_link($id, $c['context']);
                break;
            case 'get_edit_term_link':
                $r = get_edit_term_link($id, $c['taxonomy']);
                break;
            case 'get_edit_tag_link':
                $r = get_edit_tag_link($id, $c['taxonomy']);
                break;
            case 'get_next_posts_page_link':
                $r = get_next_posts_page_link($c['max_page']);
                break;
            case 'get_previous_posts_page_link':
                $r = get_previous_posts_page_link();
                break;
            case 'next_posts':
                $r = next_posts($c['max_page'], false);
                break;
            case 'previous_posts':
                $r = previous_posts(false);
                break;
            case 'get_next_posts_link':
                $r = get_next_posts_link($c['label'], $c['max_page']);
                break;
            case 'get_previous_posts_link':
                $r = get_previous_posts_link($c['label']);
                break;
            case 'next_posts_link':
            case 'previous_posts_link':
            case 'posts_nav_link':
                ob_start();
                if ('next_posts_link' === $c['fn']) {
                    next_posts_link($c['label'], $c['max_page']);
                } elseif ('previous_posts_link' === $c['fn']) {
                    previous_posts_link($c['label']);
                } else {
                    posts_nav_link($c['sep'] ?? '', $c['prelabel'] ?? '', $c['nxtlabel'] ?? '');
                }
                $r = ob_get_clean();
                break;
            case 'get_the_posts_navigation':
            case 'get_the_posts_pagination':
            case 'the_posts_navigation':
            case 'the_posts_pagination':
                $args = [];
                foreach (['prev_text', 'next_text', 'class', 'mid_size'] as $k) {
                    if (isset($c[$k])) {
                        $args[$k] = $c[$k];
                    }
                }
                foreach (['screen' => 'screen_reader_text', 'aria' => 'aria_label', 'before' => 'before_page_number', 'after' => 'after_page_number'] as $from => $to) {
                    if (isset($c[$from])) {
                        $args[$to] = $c[$from];
                    }
                }
                if (str_starts_with($c['fn'], 'get_')) {
                    $r = ($c['fn'])($args);
                } else {
                    ob_start();
                    ($c['fn'])($args);
                    $r = ob_get_clean();
                }
                break;
            case 'get_posts_nav_link':
                $args = [];
                foreach (['sep', 'prelabel', 'nxtlabel'] as $k) {
                    if (isset($c[$k])) {
                        $args[$k] = $c[$k];
                    }
                }
                $r = get_posts_nav_link($args);
                break;
            case 'get_next_post':
            case 'get_previous_post':
                $res = ($c['fn'])($c['same'], $c['excluded'] ?? '', $c['taxonomy'] ?? 'category');
                $r = $res ? $res->ID : null;
                break;
            case 'get_next_post_link':
            case 'get_previous_post_link':
            case 'next_post_link':
            case 'previous_post_link':
                $args = [];
                foreach (['format', 'link'] as $k) {
                    if (isset($c[$k])) {
                        $args[] = $c[$k];
                    }
                }
                $f = str_replace('_link', '', $c['fn']);
                $defaults = [
                    'next' => ['%link &raquo;', '%title'],
                    'previous' => ['&laquo; %link', '%title'],
                ][str_contains($c['fn'], 'next') ? 'next' : 'previous'];
                $format = $c['format'] ?? $defaults[0];
                $link = $c['link'] ?? $defaults[1];
                if (str_starts_with($c['fn'], 'get_')) {
                    $r = ($c['fn'])($format, $link, $c['same'], $c['excluded'] ?? '', $c['taxonomy'] ?? 'category');
                } else {
                    ob_start();
                    ($c['fn'])($format, $link, $c['same'], $c['excluded'] ?? '', $c['taxonomy'] ?? 'category');
                    $r = ob_get_clean();
                }
                break;
            case 'get_adjacent_post_link':
            case 'adjacent_post_link':
                if ('get_adjacent_post_link' === $c['fn']) {
                    $r = get_adjacent_post_link($c['format'], $c['link'], $c['same'], $c['excluded'] ?? '', $c['previous'], $c['taxonomy'] ?? 'category');
                } else {
                    ob_start();
                    adjacent_post_link($c['format'], $c['link'], $c['same'], $c['excluded'] ?? '', $c['previous'], $c['taxonomy'] ?? 'category');
                    $r = ob_get_clean();
                }
                break;
            case 'get_adjacent_post_rel_link':
                $r = get_adjacent_post_rel_link($c['title'] ?? '%title', $c['same'], $c['excluded'] ?? '', $c['previous'], $c['taxonomy'] ?? 'category');
                break;
            case 'next_post_rel_link':
            case 'prev_post_rel_link':
            case 'adjacent_posts_rel_link':
                ob_start();
                ($c['fn'])($c['title'] ?? '%title', $c['same'], $c['excluded'] ?? '', $c['taxonomy'] ?? 'category');
                $r = ob_get_clean();
                break;
            case 'adjacent_posts_rel_link_wp_head':
                ob_start();
                adjacent_posts_rel_link_wp_head();
                $r = ob_get_clean();
                break;
            case '_navigation_markup':
                $r = _navigation_markup($c['links'], $c['class'] ?? 'posts-navigation', $c['screen'] ?? '', $c['aria'] ?? '');
                break;
            case 'get_the_post_navigation':
            case 'the_post_navigation':
                $args = [];
                foreach (['prev_text', 'next_text', 'taxonomy', 'class'] as $k) {
                    if (isset($c[$k])) {
                        $args[$k] = $c[$k];
                    }
                }
                foreach (['screen' => 'screen_reader_text', 'aria' => 'aria_label', 'excluded' => 'excluded_terms'] as $from => $to) {
                    if (isset($c[$from])) {
                        $args[$to] = $c[$from];
                    }
                }
                $args['in_same_term'] = $c['same'];
                if ('get_the_post_navigation' === $c['fn']) {
                    $r = get_the_post_navigation($args);
                } else {
                    ob_start();
                    the_post_navigation($args);
                    $r = ob_get_clean();
                }
                break;
            case 'get_delete_post_link':
                try {
                    $r = get_post($c['post']) ? get_delete_post_link($c['post'], '', $c['force']) : null;
                } catch (ArgumentCountError $e) {
                    // Upstream sprintf() fatal for post types whose _edit_link has extra placeholders.
                    $r = '__skip__';
                }
                break;
            case 'the_permalink':
            case 'permalink_anchor':
            case 'the_shortlink':
                if (!get_post($c['post'])) {
                    // PHP only warns on a missing global post; not a defined behaviour.
                    $r = '__skip__';
                    break;
                }
                // no break
            case 'post_comments_feed_link':
            case 'the_feed_link':
            case 'edit_term_link':
            case 'edit_tag_link':
            case 'edit_post_link':
                ob_start();
                switch ($c['fn']) {
                    case 'the_permalink':
                        the_permalink();
                        break;
                    case 'permalink_anchor':
                        permalink_anchor($c['mode']);
                        break;
                    case 'the_shortlink':
                        the_shortlink($c['text'], '', $c['before'], $c['after']);
                        break;
                    case 'post_comments_feed_link':
                        post_comments_feed_link($c['text'], $id, $c['feed']);
                        break;
                    case 'the_feed_link':
                        the_feed_link($c['text'], $c['feed']);
                        break;
                    case 'edit_term_link':
                        edit_term_link($c['text'], $c['before'], $c['after'], $id);
                        break;
                    case 'edit_tag_link':
                        edit_tag_link($c['text'], $c['before'], $c['after'], $id);
                        break;
                    default:
                        edit_post_link($c['text'] ?: null, $c['before'], $c['after']);
                }
                $r = ob_get_clean();
                break;
            case 'wp_get_canonical_url':
                $post_obj = get_post($c['post']);
                if (!$post_obj) {
                    $r = null;
                    break;
                }
                $GLOBALS['post'] = $post_obj;
                $q = new WP_Query();
                $q->query_vars['page'] = $c['page'];
                $q->query_vars['cpage'] = $c['cpage'];
                if ($c['queried']) {
                    $q->queried_object = $post_obj;
                    $q->queried_object_id = $post_obj->ID;
                }
                $GLOBALS['wp_query'] = $q;
                $GLOBALS['wp_the_query'] = $q;
                $r = wp_get_canonical_url($post_obj);
                break;
            case 'get_boundary_post':
                $res = get_boundary_post($c['same'], $c['excluded'] ?? '', $c['start'], $c['taxonomy'] ?? 'category');
                $r = array_map(static fn($p) => $p->ID, $res ?: []);
                break;
            case 'get_delete_post_link':
                try {
                    $r = get_post($c['post']) ? get_delete_post_link($c['post'], '', $c['force']) : null;
                } catch (ArgumentCountError $e) {
                    // Upstream sprintf() fatal for post types whose _edit_link has extra placeholders.
                    $r = '__skip__';
                }
                break;
            case 'edit_comment_link':
                $comment_obj = get_comment($id);
                if (!$comment_obj) {
                    $r = null;
                    break;
                }
                $GLOBALS['comment'] = $comment_obj;
                ob_start();
                edit_comment_link($c['text'] ?: null, $c['before'], $c['after']);
                $r = ob_get_clean();
                break;
            default:
                $r = ['error' => 'unknown fn'];
        }
        $results[] = $r;
    }
    $out[] = $results;
}
update_option('wp_page_for_privacy_policy', $privacy_original);
echo wp_json_encode($out);
