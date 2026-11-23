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
        $id = $c['id'] ?? 0;
        wp_set_current_user($c['user'] ?? 0);
        switch ($c['fn']) {
            case 'get_permalink':
            case 'get_the_permalink':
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
            case 'get_posts_nav_link':
                $args = [];
                foreach (['sep', 'prelabel', 'nxtlabel'] as $k) {
                    if (isset($c[$k])) {
                        $args[$k] = $c[$k];
                    }
                }
                $r = get_posts_nav_link($args);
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
