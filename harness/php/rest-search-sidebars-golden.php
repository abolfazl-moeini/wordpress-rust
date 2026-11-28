<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-response.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/search/class-wp-rest-search-handler.php';
require_once ABSPATH . 'wp-includes/rest-api/search/class-wp-rest-post-search-handler.php';
require_once ABSPATH . 'wp-includes/rest-api/search/class-wp-rest-term-search-handler.php';
require_once ABSPATH . 'wp-includes/rest-api/search/class-wp-rest-post-format-search-handler.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-search-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-sidebars-controller.php';

class Wprs_Custom_Search_Handler extends WP_REST_Search_Handler {
    private $result;

    public function __construct($type, array $subtypes, array $result = []) {
        $this->type = $type;
        $this->subtypes = $subtypes;
        $this->result = $result;
    }

    public function search_items(WP_REST_Request $request) {
        return $this->result;
    }

    public function prepare_item($id, array $fields) {
        $all = [
            'id' => $id,
            'title' => 'Custom ' . $id,
            'url' => 'https://example.test/custom/' . $id,
            'type' => $this->type,
            'subtype' => $this->subtypes[0] ?? '',
        ];
        return array_intersect_key($all, array_flip($fields));
    }

    public function prepare_item_links($id) {
        return [
            'self' => [
                'href' => 'https://example.test/custom/' . $id,
            ],
        ];
    }
}

function wprs_rss_extra_get($obj, $field_name, $request, $object_type) {
    return 'extra:' . $object_type . ':' . ($obj['id'] ?? 'none');
}

function wprs_rss_call_protected($obj, $method, $args = []) {
    $rm = new ReflectionMethod($obj, $method);
    $rm->setAccessible(true);
    return $rm->invokeArgs($obj, $args);
}

function wprs_rss_wire($value) {
    if ($value instanceof WP_Error) {
        return wprs_rss_wire([
            '__wp_error' => [
                'code' => $value->get_error_code(),
                'message' => $value->get_error_message(),
                'data' => $value->get_error_data(),
            ],
        ]);
    }
    if ($value instanceof WP_REST_Response) {
        return wprs_rss_wire([
            '__rest_response' => [
                'data' => $value->get_data(),
                'status' => $value->get_status(),
                'headers' => $value->get_headers(),
                'links' => $value->get_links(),
            ],
        ]);
    }
    if (is_object($value)) {
        return wprs_rss_wire(['__instance' => get_class($value)]);
    }
    if (is_string($value)) {
        return ['bytes' => bin2hex($value)];
    }
    if (is_float($value)) {
        return ['float' => $value];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $k => $v) {
            $entries[] = [wprs_rss_wire($k), wprs_rss_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_rss_insert_fixture_posts(array $posts) {
    global $wpdb;
    $inserted = [];
    foreach ($posts as $p) {
        $id = (int) $p['id'];
        $wpdb->delete($wpdb->posts, ['ID' => $id]);
        clean_post_cache($id);
        $date = $p['post_date'] ?? '2026-01-01 00:00:00';
        $wpdb->insert($wpdb->posts, [
            'ID' => $id,
            'post_author' => 1,
            'post_date' => $date,
            'post_date_gmt' => $date,
            'post_content' => $p['post_content'] ?? $p['post_title'],
            'post_title' => $p['post_title'],
            'post_excerpt' => '',
            'post_status' => 'publish',
            'comment_status' => 'closed',
            'ping_status' => 'closed',
            'post_password' => $p['post_password'] ?? '',
            'post_name' => $p['post_name'],
            'to_ping' => '',
            'pinged' => '',
            'post_modified' => $date,
            'post_modified_gmt' => $date,
            'post_content_filtered' => '',
            'post_parent' => 0,
            'guid' => 'https://example.test/?p=' . $id,
            'menu_order' => 0,
            'post_type' => $p['post_type'],
            'post_mime_type' => '',
            'comment_count' => 0,
        ]);
        clean_post_cache($id);
        $inserted[] = $id;
    }
    return $inserted;
}

function wprs_rss_insert_fixture_terms(array $terms) {
    global $wpdb;
    $inserted = [];
    foreach ($terms as $t) {
        $tid = (int) $t['term_id'];
        $wpdb->delete($wpdb->term_taxonomy, ['term_id' => $tid]);
        $wpdb->delete($wpdb->terms, ['term_id' => $tid]);
        $wpdb->insert($wpdb->terms, [
            'term_id' => $tid,
            'name' => $t['name'],
            'slug' => $t['slug'],
            'term_group' => 0,
        ]);
        $wpdb->insert($wpdb->term_taxonomy, [
            'term_taxonomy_id' => $tid,
            'term_id' => $tid,
            'taxonomy' => $t['taxonomy'],
            'description' => '',
            'parent' => 0,
            'count' => 0,
        ]);
        clean_term_cache($tid, $t['taxonomy']);
        $inserted[] = [$tid, $t['taxonomy']];
    }
    return $inserted;
}

function wprs_rss_insert_post_formats(array $slugs) {
    global $wpdb;
    $inserted = [];
    $base_id = 91301;
    foreach ($slugs as $slug) {
        $existing = get_term_by('slug', 'post-format-' . $slug, 'post_format');
        if ($existing) {
            continue;
        }
        $tid = $base_id++;
        $wpdb->delete($wpdb->term_taxonomy, ['term_id' => $tid]);
        $wpdb->delete($wpdb->terms, ['term_id' => $tid]);
        $wpdb->insert($wpdb->terms, [
            'term_id' => $tid,
            'name' => 'post-format-' . $slug,
            'slug' => 'post-format-' . $slug,
            'term_group' => 0,
        ]);
        $wpdb->insert($wpdb->term_taxonomy, [
            'term_taxonomy_id' => $tid,
            'term_id' => $tid,
            'taxonomy' => 'post_format',
            'description' => '',
            'parent' => 0,
            'count' => 0,
        ]);
        clean_term_cache($tid, 'post_format');
        $inserted[] = [$tid, 'post_format'];
    }
    return $inserted;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$cases = [];

foreach ($spec['cases'] as $entry) {
    global $wpdb;
    $in = $entry['input'];

    $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
    $saved_additional = $GLOBALS['wp_rest_additional_fields'] ?? null;
    $saved_user_id = get_current_user_id();
    $saved_rest_server = $GLOBALS['wp_rest_server'] ?? null;
    $saved_sidebars = $GLOBALS['wp_registered_sidebars'] ?? [];
    $saved_widgets = $GLOBALS['wp_registered_widgets'] ?? [];
    $saved_sidebars_widgets_global = $GLOBALS['sidebars_widgets'] ?? null;
    $saved_sidebars_widgets_cache = $GLOBALS['_wp_sidebars_widgets'] ?? null;
    $saved_sidebars_widgets_opt = get_option('sidebars_widgets');
    $saved_post_types = $GLOBALS['wp_post_types'];
    $saved_taxonomies = $GLOBALS['wp_taxonomies'];

    $created_posts = [];
    $created_terms = [];
    $GLOBALS['wprs_rss_dep_log'] = [];
    $GLOBALS['wprs_rss_diw_log'] = [];
    $GLOBALS['wprs_rss_hook_log'] = [];

    // Canonicalize site URLs & plain permalinks so no instance port/host leaks into goldens.
    remove_all_filters('home_url');
    remove_all_filters('site_url');
    add_filter('home_url', static function ($url, $path = '') {
        $p = ltrim((string) $path, '/');
        return $p === '' ? 'https://example.test' : 'https://example.test/' . $p;
    }, 10, 2);
    add_filter('pre_option_permalink_structure', static fn() => '', 999);
    add_filter('deprecated_function_trigger_error', '__return_false', 9999);
    add_action('deprecated_function_run', static function ($fn, $repl, $ver) {
        $GLOBALS['wprs_rss_dep_log'][] = [$fn, $repl, $ver];
    }, 10, 3);
    add_filter('doing_it_wrong_trigger_error', '__return_false', 9999);
    add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
        $GLOBALS['wprs_rss_diw_log'][] = [$fn, $msg, $ver];
    }, 10, 3);

    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();

    try {
        foreach ($in['extra_post_types'] ?? [] as $pt) {
            register_post_type($pt[0], $pt[1]);
        }
        foreach ($in['extra_taxonomies'] ?? [] as $tx) {
            register_taxonomy($tx[0], 'post', $tx[1]);
        }
        if (!empty($in['posts'])) {
            $created_posts = wprs_rss_insert_fixture_posts($in['posts']);
        }
        if (!empty($in['terms'])) {
            $created_terms = array_merge($created_terms, wprs_rss_insert_fixture_terms($in['terms']));
        }
        if (!empty($in['post_formats'])) {
            $created_terms = array_merge($created_terms, wprs_rss_insert_post_formats($in['post_formats']));
        }

        $out = [];

        if ($function === 'WP_REST_Search_Handler::search_items') {
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'custom_handler_info') {
                    $h = new Wprs_Custom_Search_Handler($op[1], $op[2], ['ids' => [7], 'total' => 1]);
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    $out[] = [
                        'type' => $h->get_type(),
                        'subtypes' => $h->get_subtypes(),
                        'search' => $h->search_items($req),
                        'item' => $h->prepare_item(7, ['id', 'title', 'type']),
                        'links' => $h->prepare_item_links(7),
                    ];
                } elseif ($m === 'post_handler_info') {
                    $h = new WP_REST_Post_Search_Handler();
                    $out[] = ['type' => $h->get_type(), 'subtypes' => $h->get_subtypes()];
                } elseif ($m === 'post_protected_title_format') {
                    $h = new WP_REST_Post_Search_Handler();
                    $out[] = $h->protected_title_format();
                } elseif ($m === 'post_search_items') {
                    $h = new WP_REST_Post_Search_Handler();
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $GLOBALS['wprs_rss_hook_log'] = [];
                    $cb = null;
                    if (!empty($op[2])) {
                        $cb = static function ($args, $r) {
                            $GLOBALS['wprs_rss_hook_log'][] = $args;
                            $args['post__not_in'] = [91002];
                            return $args;
                        };
                        add_filter('rest_post_search_query', $cb, 10, 2);
                    }
                    $res = $h->search_items($req);
                    if ($cb !== null) {
                        remove_filter('rest_post_search_query', $cb, 10);
                    }
                    $out[] = ['result' => $res, 'hook_log' => $GLOBALS['wprs_rss_hook_log']];
                } elseif ($m === 'post_prepare_item') {
                    $h = new WP_REST_Post_Search_Handler();
                    $out[] = $h->prepare_item($op[1], $op[2]);
                } elseif ($m === 'post_prepare_item_links') {
                    $h = new WP_REST_Post_Search_Handler();
                    $out[] = $h->prepare_item_links($op[1]);
                } elseif ($m === 'post_detect_rest_item_route') {
                    $GLOBALS['wprs_rss_dep_log'] = [];
                    $h = new WP_REST_Post_Search_Handler();
                    $post = get_post($op[1]);
                    $route = wprs_rss_call_protected($h, 'detect_rest_item_route', [$post]);
                    $out[] = ['route' => $route, 'deprecated' => $GLOBALS['wprs_rss_dep_log']];
                } elseif ($m === 'term_handler_info') {
                    $h = new WP_REST_Term_Search_Handler();
                    $out[] = ['type' => $h->get_type(), 'subtypes' => $h->get_subtypes()];
                } elseif ($m === 'term_search_items') {
                    $h = new WP_REST_Term_Search_Handler();
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $GLOBALS['wprs_rss_hook_log'] = [];
                    $cb = null;
                    if (!empty($op[2])) {
                        $cb = static function ($args, $r) {
                            $GLOBALS['wprs_rss_hook_log'][] = $args;
                            $args['exclude'] = [91202];
                            return $args;
                        };
                        add_filter('rest_term_search_query', $cb, 10, 2);
                    }
                    $res = $h->search_items($req);
                    if ($cb !== null) {
                        remove_filter('rest_term_search_query', $cb, 10);
                    }
                    $out[] = ['result' => $res, 'hook_log' => $GLOBALS['wprs_rss_hook_log']];
                } elseif ($m === 'term_prepare_item') {
                    $h = new WP_REST_Term_Search_Handler();
                    $out[] = $h->prepare_item($op[1], $op[2]);
                } elseif ($m === 'term_prepare_item_links') {
                    $h = new WP_REST_Term_Search_Handler();
                    $out[] = $h->prepare_item_links($op[1]);
                } elseif ($m === 'format_handler_info') {
                    $h = new WP_REST_Post_Format_Search_Handler();
                    $out[] = ['type' => $h->get_type(), 'subtypes' => $h->get_subtypes()];
                } elseif ($m === 'format_search_items') {
                    $h = new WP_REST_Post_Format_Search_Handler();
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $GLOBALS['wprs_rss_hook_log'] = [];
                    $cb = null;
                    if (!empty($op[2])) {
                        $cb = static function ($args, $r) {
                            $GLOBALS['wprs_rss_hook_log'][] = $args;
                            $args['search'] = 'aside';
                            return $args;
                        };
                        add_filter('rest_post_format_search_query', $cb, 10, 2);
                    }
                    $res = $h->search_items($req);
                    if ($cb !== null) {
                        remove_filter('rest_post_format_search_query', $cb, 10);
                    }
                    $out[] = ['result' => $res, 'hook_log' => $GLOBALS['wprs_rss_hook_log']];
                } elseif ($m === 'format_prepare_item') {
                    $h = new WP_REST_Post_Format_Search_Handler();
                    $out[] = $h->prepare_item($op[1], $op[2]);
                } elseif ($m === 'format_prepare_item_links') {
                    $h = new WP_REST_Post_Format_Search_Handler();
                    $out[] = $h->prepare_item_links($op[1]);
                }
            }
        } elseif ($function === 'WP_REST_Search_Controller::get_item_schema') {
            $make_ctrl = static function () {
                return new WP_REST_Search_Controller([
                    new WP_REST_Post_Search_Handler(),
                    new WP_REST_Term_Search_Handler(),
                    new WP_REST_Post_Format_Search_Handler(),
                ]);
            };
            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'construct_with_invalid') {
                    $GLOBALS['wprs_rss_diw_log'] = [];
                    $ctrl = new WP_REST_Search_Controller([
                        new WP_REST_Post_Search_Handler(),
                        new stdClass(),
                        'not-a-handler',
                    ]);
                    $out[] = [
                        'schema_types' => $ctrl->get_item_schema()['properties']['type']['enum'],
                        'doing_it_wrong' => $GLOBALS['wprs_rss_diw_log'],
                    ];
                } elseif ($m === 'register_routes') {
                    $srv = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $srv;
                    $ctrl = $make_ctrl();
                    $ctrl->register_routes();
                    $out[] = $srv->get_routes('wp/v2');
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($m === 'get_items_permission_check') {
                    $ctrl = $make_ctrl();
                    $out[] = $ctrl->get_items_permission_check(new WP_REST_Request('GET', '/wp/v2/search'));
                } elseif ($m === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = $make_ctrl();
                    $out[] = $ctrl->get_item_schema();
                } elseif ($m === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = $make_ctrl();
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($m === 'get_collection_params') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = $make_ctrl();
                    $out[] = $ctrl->get_collection_params();
                } elseif ($m === 'get_search_handler') {
                    $ctrl = $make_ctrl();
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    if ($op[1] !== null) {
                        $req->set_param('type', $op[1]);
                    }
                    $out[] = wprs_rss_call_protected($ctrl, 'get_search_handler', [$req]);
                } elseif ($m === 'sanitize_subtypes') {
                    $ctrl = $make_ctrl();
                    $req = new WP_REST_Request('GET', '/wp/v2/search', ['args' => $ctrl->get_collection_params()]);
                    $req->set_param('type', $op[2]);
                    $out[] = $ctrl->sanitize_subtypes($op[1], $req, 'subtype');
                } elseif ($m === 'prepare_item_for_response') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[3]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = $make_ctrl();
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    foreach ($op[2] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->prepare_item_for_response($op[1], $req);
                } elseif ($m === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = $make_ctrl();
                    $req = new WP_REST_Request($op[1], '/wp/v2/search');
                    $req->set_query_params($op[2]);
                    $out[] = $ctrl->get_items($req);
                } elseif ($m === 'get_items_bad_handler') {
                    $bad = new Wprs_Custom_Search_Handler('broken', ['b'], ['ids' => 'not-an-array']);
                    $ctrl = new WP_REST_Search_Controller([$bad]);
                    $req = new WP_REST_Request('GET', '/wp/v2/search');
                    $req->set_param('type', 'broken');
                    $req->set_param('page', 1);
                    $req->set_param('per_page', 10);
                    $out[] = $ctrl->get_items($req);
                }
            }
        } elseif ($function === 'WP_REST_Sidebars_Controller::get_items') {
            $reset_sidebars = static function () use ($in) {
                $GLOBALS['wp_registered_sidebars'] = [];
                foreach ($in['sidebars'] as $sb) {
                    $GLOBALS['wp_registered_sidebars'][$sb['id']] = $sb;
                }
                $GLOBALS['wp_registered_widgets'] = [];
                foreach ($in['registered_widgets'] as $wid) {
                    $GLOBALS['wp_registered_widgets'][$wid] = ['id' => $wid, 'name' => $wid];
                }
                $GLOBALS['sidebars_widgets'] = $in['sidebars_widgets'];
                $GLOBALS['_wp_sidebars_widgets'] = $in['sidebars_widgets'];
                update_option('sidebars_widgets', $in['sidebars_widgets']);
            };
            $set_block_theme = static function (bool $is_block) {
                remove_all_filters('stylesheet');
                remove_all_filters('template');
                if (!$is_block) {
                    add_filter('stylesheet', static fn() => 'wprs_nonexistent_classic_theme', 999);
                    add_filter('template', static fn() => 'wprs_nonexistent_classic_theme', 999);
                }
            };

            $reset_sidebars();
            $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();

            foreach ($in['ops'] as $op) {
                $m = $op[0];
                if ($m === 'controller_meta') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $rm = new ReflectionProperty($ctrl, 'widgets_retrieved');
                    $rm->setAccessible(true);
                    $out[] = [
                        'class' => get_class($ctrl),
                        'widgets_retrieved' => $rm->getValue($ctrl),
                    ];
                } elseif ($m === 'register_routes') {
                    $srv = new WP_REST_Server();
                    $GLOBALS['wp_rest_server'] = $srv;
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $ctrl->register_routes();
                    $out[] = $srv->get_routes('wp/v2');
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                } elseif ($m === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = !empty($op[1]) ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = $ctrl->get_item_schema();
                } elseif ($m === 'check_read_permission') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = wprs_rss_call_protected($ctrl, 'check_read_permission', [$op[1]]);
                } elseif ($m === 'get_sidebar') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = wprs_rss_call_protected($ctrl, 'get_sidebar', [$op[1]]);
                } elseif ($m === 'retrieve_widgets_once') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $rm = new ReflectionProperty($ctrl, 'widgets_retrieved');
                    $rm->setAccessible(true);
                    $before = $rm->getValue($ctrl);
                    wprs_rss_call_protected($ctrl, 'retrieve_widgets');
                    $after1 = $rm->getValue($ctrl);
                    wprs_rss_call_protected($ctrl, 'retrieve_widgets');
                    $after2 = $rm->getValue($ctrl);
                    $out[] = [$before, $after1, $after2];
                } elseif ($m === 'set_user') {
                    wp_set_current_user($op[1]);
                    $out[] = ['user_id' => get_current_user_id(), 'logged_in' => is_user_logged_in()];
                } elseif ($m === 'do_permissions_check') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = wprs_rss_call_protected($ctrl, 'do_permissions_check');
                } elseif ($m === 'update_item_permissions_check') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = $ctrl->update_item_permissions_check(new WP_REST_Request('PUT', '/wp/v2/sidebars/sidebar-1'));
                } elseif ($m === 'get_item_permissions_check') {
                    $reset_sidebars();
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/sidebars/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    $out[] = $ctrl->get_item_permissions_check($req);
                } elseif ($m === 'get_items_permissions_check') {
                    $reset_sidebars();
                    if (empty($op[1])) {
                        $GLOBALS['wp_registered_sidebars']['sidebar-pub']['show_in_rest'] = false;
                    }
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = $ctrl->get_items_permissions_check(new WP_REST_Request('GET', '/wp/v2/sidebars'));
                } elseif ($m === 'get_items') {
                    $reset_sidebars();
                    $set_block_theme((bool) $op[2]);
                    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/sidebars');
                    foreach ($op[3] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_items($req);
                } elseif ($m === 'get_item') {
                    $reset_sidebars();
                    $set_block_theme((bool) $op[2]);
                    $params = $op[4];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? ($in['additional_fields'] ?? []) : [];
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/sidebars/' . $op[3]);
                    $req->set_param('id', $op[3]);
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item($req);
                } elseif ($m === 'prepare_links') {
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $out[] = wprs_rss_call_protected($ctrl, 'prepare_links', [$op[1]]);
                } elseif ($m === 'prepare_item_with_filter') {
                    $reset_sidebars();
                    $set_block_theme(true);
                    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rss_hook_log'] = [];
                    $cb = static function ($response, $raw, $req) {
                        $GLOBALS['wprs_rss_hook_log'][] = $raw['id'] ?? null;
                        $response->header('X-Wprs-Sidebar', 'filtered');
                        return $response;
                    };
                    add_filter('rest_prepare_sidebar', $cb, 10, 3);
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $req = new WP_REST_Request($op[1], '/wp/v2/sidebars/' . $op[2]);
                    $raw = wprs_rss_call_protected($ctrl, 'get_sidebar', [$op[2]]);
                    $resp = $ctrl->prepare_item_for_response($raw, $req);
                    remove_filter('rest_prepare_sidebar', $cb, 10);
                    $out[] = ['response' => $resp, 'hook_log' => $GLOBALS['wprs_rss_hook_log']];
                } elseif ($m === 'update_item') {
                    $set_block_theme((bool) $op[3]);
                    $GLOBALS['wp_rest_additional_fields'] = [];
    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $GLOBALS['wprs_rss_hook_log'] = [];
                    $cb = static function ($sidebar, $req) {
                        $GLOBALS['wprs_rss_hook_log'][] = [
                            'id' => $sidebar['id'] ?? null,
                            'context' => $req['context'] ?? null,
                        ];
                    };
                    add_action('rest_save_sidebar', $cb, 10, 2);
                    $ctrl = new WP_REST_Sidebars_Controller();
                    $req = new WP_REST_Request('PUT', '/wp/v2/sidebars/' . $op[1]);
                    $req->set_param('id', $op[1]);
                    if ($op[2] !== null) {
                        $req->set_param('widgets', $op[2]);
                    }
                    $resp = $ctrl->update_item($req);
                    remove_action('rest_save_sidebar', $cb, 10);
                    $out[] = [
                        'response' => $resp,
                        'saved_sidebars_widgets' => wp_get_sidebars_widgets(),
                        'hook_log' => $GLOBALS['wprs_rss_hook_log'],
                    ];
                }
            }
        }

        $result = wprs_rss_wire($out);
    } finally {
        $GLOBALS['wp_filter'] = $saved_filters;
        foreach ($created_posts as $pid) {
            $wpdb->delete($wpdb->posts, ['ID' => $pid]);
            clean_post_cache($pid);
        }
        foreach ($created_terms as [$tid, $tax]) {
            $wpdb->delete($wpdb->term_taxonomy, ['term_id' => $tid]);
            $wpdb->delete($wpdb->terms, ['term_id' => $tid]);
            clean_term_cache($tid, $tax);
        }
        $GLOBALS['wp_post_types'] = $saved_post_types;
        $GLOBALS['wp_taxonomies'] = $saved_taxonomies;
        $GLOBALS['wp_registered_sidebars'] = $saved_sidebars;
        $GLOBALS['wp_registered_widgets'] = $saved_widgets;
        if ($saved_sidebars_widgets_global === null) {
            unset($GLOBALS['sidebars_widgets']);
        } else {
            $GLOBALS['sidebars_widgets'] = $saved_sidebars_widgets_global;
        }
        if ($saved_sidebars_widgets_cache === null) {
            unset($GLOBALS['_wp_sidebars_widgets']);
        } else {
            $GLOBALS['_wp_sidebars_widgets'] = $saved_sidebars_widgets_cache;
        }
        if ($saved_sidebars_widgets_opt !== false) {
            update_option('sidebars_widgets', $saved_sidebars_widgets_opt);
        }
        wp_set_current_user($saved_user_id);
        if ($saved_additional === null) {
            unset($GLOBALS['wp_rest_additional_fields']);
        } else {
            $GLOBALS['wp_rest_additional_fields'] = $saved_additional;
        }
        if ($saved_rest_server === null) {
            unset($GLOBALS['wp_rest_server']);
        } else {
            $GLOBALS['wp_rest_server'] = $saved_rest_server;
        }
    }

    $cases[] = ['id' => $entry['id'], 'input' => $in, 'expected' => $result];
}

$source_map = [
    'WP_REST_Search_Handler::search_items' => 'wp-includes/rest-api/search/class-wp-rest-search-handler.php',
    'WP_REST_Search_Controller::get_item_schema' => 'wp-includes/rest-api/endpoints/class-wp-rest-search-controller.php',
    'WP_REST_Sidebars_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-sidebars-controller.php',
];
$source = $source_map[$function];
wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
