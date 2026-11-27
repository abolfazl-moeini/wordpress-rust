<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/post.php';
require_once ABSPATH . 'wp-admin/includes/misc.php';
require_once ABSPATH . 'wp-admin/includes/file.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';

function wprs_sp_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_sp_wire($key), wprs_sp_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

wp_set_current_user(1);

$wprs_sp_admin_url = 'http://127.0.0.1:8889/wp-admin/';
$wprs_sp_hidden_cols = [];
$wprs_sp_user_options = [];
$wprs_sp_closed_boxes = false;
$wprs_sp_admin_bar = false;
$wprs_sp_post_states_override = null;
$wprs_sp_site_icon = 0;
$wprs_sp_custom_logo = 0;

add_filter('admin_url', function ($url, $path) use (&$wprs_sp_admin_url) {
    return rtrim($wprs_sp_admin_url, '/') . '/' . ltrim((string) $path, '/');
}, 9999, 2);
add_filter('hidden_columns', function () use (&$wprs_sp_hidden_cols) {
    return $wprs_sp_hidden_cols;
}, 9999);
add_filter('get_user_option_widgets_per_page', function () use (&$wprs_sp_user_options) {
    return $wprs_sp_user_options['widgets_per_page'] ?? false;
}, 9999);
add_filter('get_user_option_closedpostboxes_post', function () use (&$wprs_sp_closed_boxes) {
    return $wprs_sp_closed_boxes;
}, 9999);
add_filter('show_admin_bar', function () use (&$wprs_sp_admin_bar) {
    return $wprs_sp_admin_bar;
}, 9999);
add_filter('display_post_states', function ($states) use (&$wprs_sp_post_states_override) {
    return null !== $wprs_sp_post_states_override ? $wprs_sp_post_states_override : $states;
}, 9999);
add_filter('pre_option_site_icon', function () use (&$wprs_sp_site_icon) {
    return $wprs_sp_site_icon;
}, 9999);
add_filter('theme_mod_custom_logo', function () use (&$wprs_sp_custom_logo) {
    return $wprs_sp_custom_logo;
}, 9999);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $wprs_sp_admin_url = $spec['admin_url'] ?? 'http://127.0.0.1:8889/wp-admin/';
    $wprs_sp_hidden_cols = [];
    $wprs_sp_user_options = [];
    $wprs_sp_closed_boxes = false;
    $wprs_sp_admin_bar = false;
    $wprs_sp_post_states_override = null;
    $GLOBALS['wp_meta_boxes'] = [];
    $GLOBALS['mode'] = 'list';
    $GLOBALS['relative_file'] = '';
    $GLOBALS['stylesheet'] = '';

    $screen = WP_Screen::get('widgets');
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;
        if ('set_screen' === $fn) {
            $s = $op[1];
            $screen = WP_Screen::get($s['id'] ?? 'widgets');
            if (array_key_exists('base', $s)) {
                $screen->base = $s['base'];
            }
            if (array_key_exists('post_type', $s)) {
                $screen->post_type = $s['post_type'];
            }
            if (array_key_exists('taxonomy', $s)) {
                $screen->taxonomy = $s['taxonomy'];
            }
            if (array_key_exists('columns', $s)) {
                $ref = new ReflectionProperty(WP_Screen::class, 'columns');
                $ref->setAccessible(true);
                $ref->setValue($screen, (int) $s['columns']);
            }
            if (array_key_exists('options', $s)) {
                $screen->remove_options();
                foreach ($s['options'] as $ok => $ov) {
                    $screen->add_option($ok, $ov);
                }
            }
            if (array_key_exists('column_headers', $s)) {
                $cols = $s['column_headers'];
                remove_all_filters("manage_{$screen->id}_columns");
                add_filter("manage_{$screen->id}_columns", function () use ($cols) {
                    return $cols;
                });
            }
            if (array_key_exists('hidden_columns', $s)) {
                $wprs_sp_hidden_cols = $s['hidden_columns'];
            }
            if (array_key_exists('has_meta_boxes', $s)) {
                if ($s['has_meta_boxes']) {
                    $GLOBALS['wp_meta_boxes'][$screen->id] = [];
                } else {
                    unset($GLOBALS['wp_meta_boxes'][$screen->id]);
                }
            }
            if (array_key_exists('user_options', $s)) {
                $wprs_sp_user_options = $s['user_options'];
            }
            if (array_key_exists('posts_list_mode', $s)) {
                $GLOBALS['mode'] = $s['posts_list_mode'];
            }
            // reset cached _show_screen_options
            $ref = new ReflectionProperty(WP_Screen::class, '_show_screen_options');
            $ref->setAccessible(true);
            $ref->setValue($screen, null);
        } elseif ('set_current_screen' === $fn) {
            $screen->set_current_screen();
            $res = ['typenow' => $GLOBALS['typenow'], 'taxnow' => $GLOBALS['taxnow']];
        } elseif ('add_old_compat_help' === $fn) {
            WP_Screen::add_old_compat_help($screen, $op[1]);
        } elseif ('get_columns' === $fn) {
            $res = $screen->get_columns();
        } elseif ('show_screen_options' === $fn) {
            $res = $screen->show_screen_options();
        } elseif (in_array($fn, [
            'render_meta_boxes_preferences',
            'render_list_table_columns_preferences',
            'render_screen_layout',
            'render_per_page_options',
            'render_view_mode',
        ], true)) {
            ob_start();
            $screen->$fn();
            $res = ob_get_clean();
        } elseif ('render_screen_options' === $fn) {
            remove_all_filters('screen_options_show_submit');
            ob_start();
            $screen->render_screen_options(['wrap' => (bool) ($op[1] ?? true)]);
            $res = ob_get_clean();
        } elseif ('_wp_get_allowed_postdata' === $fn) {
            $res = _wp_get_allowed_postdata($op[1]);
        } elseif ('postbox_classes' === $fn) {
            if (null === $op[3]) {
                unset($_GET['edit']);
            } else {
                $_GET['edit'] = $op[3];
            }
            $wprs_sp_closed_boxes = $op[4] ?? false;
            $res = postbox_classes($op[1], $op[2]);
        } elseif ('taxonomy_meta_box_sanitize_cb_checkboxes' === $fn) {
            $res = taxonomy_meta_box_sanitize_cb_checkboxes($op[1], $op[2]);
        } elseif ('taxonomy_meta_box_sanitize_cb_input' === $fn) {
            $res = taxonomy_meta_box_sanitize_cb_input($op[1], $op[2]);
        } elseif ('_disable_block_editor_for_navigation_post_type' === $fn) {
            $res = _disable_block_editor_for_navigation_post_type($op[1], $op[2]);
        } elseif ('_disable_content_editor_for_navigation_post_type' === $fn) {
            $p = (object) ['post_type' => $op[1]];
            _disable_content_editor_for_navigation_post_type($p);
            $res = post_type_supports('wp_navigation', 'editor');
        } elseif ('_enable_content_editor_for_navigation_post_type' === $fn) {
            $p = (object) ['post_type' => $op[1]];
            _enable_content_editor_for_navigation_post_type($p);
            $res = post_type_supports('wp_navigation', 'editor');
        } elseif ('wp_edit_attachments_query_vars' === $fn) {
            $res = wp_edit_attachments_query_vars($op[1]);
        } elseif ('_wp_admin_html_begin' === $fn) {
            $wprs_sp_admin_bar = (bool) $op[1];
            ob_start();
            _wp_admin_html_begin();
            $res = ob_get_clean();
        } elseif ('_wp_block_editor_posts_page_notice' === $fn) {
            wp_scripts()->registered['wp-notices']->extra['after'] = [];
            _wp_block_editor_posts_page_notice();
            $after = wp_scripts()->get_data('wp-notices', 'after');
            $res = is_array($after) ? end($after) : '';
        } elseif ('do_block_editor_incompatible_meta_box' === $fn) {
            // Run as user 0 so no install_plugins/activate_plugins nonce link
            $prev = get_current_user_id();
            wp_set_current_user(0);
            ob_start();
            do_block_editor_incompatible_meta_box(null, ['old_callback' => 'nonexistent_cb_xyz']);
            $res = ob_get_clean();
            wp_set_current_user($prev);
        } elseif ('_post_states' === $fn) {
            $wprs_sp_post_states_override = $op[1];
            $p = new WP_Post((object) ['ID' => 0, 'post_status' => 'publish', 'post_password' => '']);
            $res = _post_states($p, false);
            $wprs_sp_post_states_override = null;
        } elseif ('get_media_states' === $fn) {
            $wprs_sp_site_icon = (int) $op[2];
            $wprs_sp_custom_logo = (int) $op[3];
            $p = new WP_Post((object) ['ID' => (int) $op[1]]);
            $res = get_media_states($p);
        } elseif ('_media_states' === $fn) {
            $wprs_sp_site_icon = (int) $op[2];
            $wprs_sp_custom_logo = (int) $op[3];
            $p = new WP_Post((object) ['ID' => (int) $op[1]]);
            $res = _media_states($p, false);
        } elseif ('wp_admin_canonical_url' === $fn) {
            $_SERVER['HTTP_HOST'] = $op[1];
            $_SERVER['REQUEST_URI'] = $op[2];
            ob_start();
            wp_admin_canonical_url();
            $res = ob_get_clean();
        } elseif ('set_theme_ctx' === $fn) {
            $GLOBALS['relative_file'] = $op[1];
            $GLOBALS['stylesheet'] = $op[2];
        } elseif ('wp_print_theme_file_tree' === $fn) {
            ob_start();
            wp_print_theme_file_tree($op[1]);
            $res = ob_get_clean();
        }
        $expected[] = wprs_sp_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

$src_map = [
    'WP_Screen::render_screen_options' => 'wp-admin/includes/class-wp-screen.php',
    '_wp_get_allowed_postdata' => 'wp-admin/includes/post.php',
    '_wp_admin_html_begin' => 'wp-admin/includes/template.php',
];

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src_map[$input['function']] . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
