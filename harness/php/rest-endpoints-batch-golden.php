<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/rest-api.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-request.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-response.php';
require_once ABSPATH . 'wp-includes/rest-api/class-wp-rest-server.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-view-config-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-url-details-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-block-patterns-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-block-pattern-categories-controller.php';
require_once ABSPATH . 'wp-includes/rest-api/endpoints/class-wp-rest-navigation-fallback-controller.php';

function wprs_reb_extra_get($obj, $field_name, $request, $object_type) {
    $id = 'none';
    if (is_array($obj)) {
        if (isset($obj['id'])) {
            $id = (string) $obj['id'];
        } elseif (isset($obj['name'])) {
            $id = (string) $obj['name'];
        } elseif (isset($obj['title'])) {
            $id = (string) $obj['title'];
        }
    }
    return 'extra:' . $object_type . ':' . $id;
}

function wprs_reb_call_protected($obj, $method, $args = []) {
    $rm = new ReflectionMethod($obj, $method);
    $rm->setAccessible(true);
    return $rm->invokeArgs($obj, $args);
}

function wprs_reb_wire($value) {
    if ($value instanceof WP_Error) {
        return wprs_reb_wire([
            '__wp_error' => [
                'code' => $value->get_error_code(),
                'message' => $value->get_error_message(),
                'data' => $value->get_error_data(),
            ],
        ]);
    }
    if ($value instanceof WP_REST_Response) {
        return wprs_reb_wire([
            '__rest_response' => [
                'data' => $value->get_data(),
                'status' => $value->get_status(),
                'headers' => $value->get_headers(),
                'links' => $value->get_links(),
            ],
        ]);
    }
    if ($value instanceof stdClass) {
        return wprs_reb_wire(['__instance' => 'stdClass']);
    }
    if (is_object($value)) {
        return wprs_reb_wire(['__instance' => get_class($value)]);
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
            $entries[] = [wprs_reb_wire($k), wprs_reb_wire($v)];
        }
        return ['array' => $entries];
    }
    return $value;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$cases = [];
foreach ($entries as $entry) {
    $in = $entry['input'];
    $saved_filters = $GLOBALS['wp_filter'];
    $saved_user_id = get_current_user_id();
    $saved_additional = $GLOBALS['wp_rest_additional_fields'] ?? null;
    $saved_rest_server = $GLOBALS['wp_rest_server'] ?? null;

    // Save pattern registries via reflection.
    $pat_reg = WP_Block_Patterns_Registry::get_instance();
    $pat_rp = new ReflectionProperty($pat_reg, 'registered_patterns');
    $pat_rp->setAccessible(true);
    $pat_rp_out = new ReflectionProperty($pat_reg, 'registered_patterns_outside_init');
    $pat_rp_out->setAccessible(true);
    $saved_patterns = $pat_rp->getValue($pat_reg);
    $saved_patterns_out = $pat_rp_out->getValue($pat_reg);

    $cat_reg = WP_Block_Pattern_Categories_Registry::get_instance();
    $cat_rp = new ReflectionProperty($cat_reg, 'registered_categories');
    $cat_rp->setAccessible(true);
    $cat_rp_out = new ReflectionProperty($cat_reg, 'registered_categories_outside_init');
    $cat_rp_out->setAccessible(true);
    $saved_cats = $cat_rp->getValue($cat_reg);
    $saved_cats_out = $cat_rp_out->getValue($cat_reg);

    $created_transients = [];
    $created_nav_posts = [];

    try {
        add_filter('home_url', static function ($url, $path = '') {
            $base = 'https://example.test';
            if ($path !== '' && is_string($path)) {
                return $base . '/' . ltrim($path, '/');
            }
            return $base;
        }, 99, 2);
        add_filter('pre_option_permalink_structure', static function () {
            return '';
        }, 99);
        add_filter('should_load_remote_block_patterns', '__return_false', 99);

        $GLOBALS['wp_rest_server'] = new WP_REST_Server();
        $GLOBALS['wp_rest_additional_fields'] = [];

        $extra_fields_spec = $in['additional_fields'] ?? [];
        $out = [];

        if ($function === 'WP_REST_View_Config_Controller::get_items') {
            foreach ($in['ops'] as $op) {
                $cmd = $op[0];
                if ($cmd === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                } elseif ($cmd === 'register_routes') {
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl = new WP_REST_View_Config_Controller();
                    $ctrl->register_routes();
                    $out[] = $GLOBALS['wp_rest_server']->get_routes('wp/v2');
                } elseif ($cmd === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $ctrl = new WP_REST_View_Config_Controller();
                    $out[] = $ctrl->get_item_schema();
                } elseif ($cmd === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $ctrl = new WP_REST_View_Config_Controller();
                    $out[] = $ctrl->get_public_item_schema();
                } elseif (in_array($cmd, [
                    'get_view_base_schema',
                    'get_column_style_schema',
                    'get_table_layout_schema',
                    'get_list_layout_schema',
                    'get_combined_layout_schema',
                    'get_grid_layout_schema',
                    'get_form_layout_schema',
                    'get_form_field_schema',
                    'get_form_schema',
                ], true)) {
                    $ctrl = new WP_REST_View_Config_Controller();
                    $out[] = wprs_reb_call_protected($ctrl, $cmd);
                } elseif ($cmd === 'get_required_capability') {
                    $ctrl = new WP_REST_View_Config_Controller();
                    $out[] = wprs_reb_call_protected($ctrl, 'get_required_capability', [$op[1], $op[2]]);
                } elseif ($cmd === 'get_items_permissions_check') {
                    $ctrl = new WP_REST_View_Config_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/view-config');
                    $req->set_param('kind', $op[1]);
                    $req->set_param('name', $op[2]);
                    $out[] = $ctrl->get_items_permissions_check($req);
                } elseif ($cmd === 'cast_empty_objects') {
                    $ctrl = new WP_REST_View_Config_Controller();
                    $out[] = wprs_reb_call_protected($ctrl, 'cast_empty_objects', [$op[1], $op[2]]);
                } elseif ($cmd === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $ctrl = new WP_REST_View_Config_Controller();
                    $req = new WP_REST_Request('GET', '/wp/v2/view-config');
                    $req->set_param('kind', $op[1]);
                    $req->set_param('name', $op[2]);
                    $out[] = $ctrl->get_items($req);
                }
            }
        } elseif ($function === 'WP_REST_URL_Details_Controller::parse_url_details') {
            $remote_pages = $in['remote_pages'] ?? [];
            $GLOBALS['wprs_reb_http_log'] = [];
            $GLOBALS['wprs_reb_hook_log'] = [];

            add_filter('pre_http_request', static function ($preempt, $parsed_args, $url) use ($remote_pages) {
                $GLOBALS['wprs_reb_http_log'][] = [
                    'url' => $url,
                    'user_agent' => $parsed_args['user-agent'] ?? null,
                    'limit_response_size' => $parsed_args['limit_response_size'] ?? null,
                ];
                if (!isset($remote_pages[$url])) {
                    return new WP_Error('http_request_failed', 'Unknown fixture URL');
                }
                $p = $remote_pages[$url];
                if (isset($p['error'])) {
                    return new WP_Error('http_request_failed', $p['error']);
                }
                return [
                    'headers' => [],
                    'body' => $p['body'],
                    'response' => ['code' => (int) $p['code'], 'message' => 'OK'],
                    'cookies' => [],
                    'filename' => null,
                ];
            }, 10, 3);

            foreach ($in['ops'] as $op) {
                $cmd = $op[0];
                $ctrl = new WP_REST_URL_Details_Controller();
                if ($cmd === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                } elseif ($cmd === 'register_routes') {
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl->register_routes();
                    $out[] = $GLOBALS['wp_rest_server']->get_routes('wp-block-editor/v1');
                } elseif ($cmd === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_item_schema();
                } elseif ($cmd === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($cmd === 'permissions_check') {
                    $out[] = $ctrl->permissions_check();
                } elseif ($cmd === 'build_cache_key_for_url') {
                    $out[] = wprs_reb_call_protected($ctrl, 'build_cache_key_for_url', [$op[1]]);
                } elseif ($cmd === 'get_cache') {
                    $out[] = wprs_reb_call_protected($ctrl, 'get_cache', [$op[1]]);
                } elseif ($cmd === 'set_cache') {
                    $created_transients[] = $op[1];
                    $GLOBALS['wprs_reb_hook_log'] = [];
                    $cb = null;
                    if (!empty($op[3])) {
                        $cb = static function ($ttl) {
                            $GLOBALS['wprs_reb_hook_log'][] = ['cache_exp', $ttl];
                            return 120;
                        };
                        add_filter('rest_url_details_cache_expiration', $cb, 10, 1);
                    }
                    $ok = wprs_reb_call_protected($ctrl, 'set_cache', [$op[1], $op[2]]);
                    if ($cb !== null) {
                        remove_filter('rest_url_details_cache_expiration', $cb, 10);
                    }
                    $out[] = ['ok' => $ok, 'hook_log' => $GLOBALS['wprs_reb_hook_log']];
                } elseif ($cmd === 'get_document_head') {
                    $out[] = wprs_reb_call_protected($ctrl, 'get_document_head', [$op[1]]);
                } elseif ($cmd === 'get_meta_with_content_elements') {
                    $out[] = wprs_reb_call_protected($ctrl, 'get_meta_with_content_elements', [$op[1]]);
                } elseif ($cmd === 'get_metadata_from_meta_element') {
                    $metas = wprs_reb_call_protected($ctrl, 'get_meta_with_content_elements', [$op[1]]);
                    $out[] = wprs_reb_call_protected($ctrl, 'get_metadata_from_meta_element', [$metas, $op[2], $op[3]]);
                } elseif ($cmd === 'prepare_metadata_for_output') {
                    $out[] = wprs_reb_call_protected($ctrl, 'prepare_metadata_for_output', [$op[1]]);
                } elseif ($cmd === 'get_title') {
                    $out[] = wprs_reb_call_protected($ctrl, 'get_title', [$op[1]]);
                } elseif ($cmd === 'get_icon') {
                    $out[] = wprs_reb_call_protected($ctrl, 'get_icon', [$op[1], $op[2]]);
                } elseif ($cmd === 'get_description') {
                    $metas = wprs_reb_call_protected($ctrl, 'get_meta_with_content_elements', [$op[1]]);
                    $out[] = wprs_reb_call_protected($ctrl, 'get_description', [$metas]);
                } elseif ($cmd === 'get_image') {
                    $metas = wprs_reb_call_protected($ctrl, 'get_meta_with_content_elements', [$op[1]]);
                    $out[] = wprs_reb_call_protected($ctrl, 'get_image', [$metas, $op[2]]);
                } elseif ($cmd === 'get_remote_url') {
                    $GLOBALS['wprs_reb_http_log'] = [];
                    $GLOBALS['wprs_reb_hook_log'] = [];
                    $cb = null;
                    if (!empty($op[2])) {
                        $cb = static function ($args, $url) {
                            $GLOBALS['wprs_reb_hook_log'][] = ['http_args', $url, $args['limit_response_size'] ?? null, $args['user-agent'] ?? null];
                            $args['limit_response_size'] = 8192;
                            return $args;
                        };
                        add_filter('rest_url_details_http_request_args', $cb, 10, 2);
                    }
                    $res = wprs_reb_call_protected($ctrl, 'get_remote_url', [$op[1]]);
                    if ($cb !== null) {
                        remove_filter('rest_url_details_http_request_args', $cb, 10);
                    }
                    $out[] = ['result' => $res, 'http_log' => $GLOBALS['wprs_reb_http_log'], 'hook_log' => $GLOBALS['wprs_reb_hook_log']];
                } elseif ($cmd === 'parse_url_details') {
                    $GLOBALS['wprs_reb_http_log'] = [];
                    $GLOBALS['wprs_reb_hook_log'] = [];
                    $url = $op[1];
                    $with_hooks = !empty($op[2]);
                    $with_extra = !empty($op[3]);
                    $GLOBALS['wp_rest_additional_fields'] = $with_extra ? $extra_fields_spec : [];
                    $untrailed = untrailingslashit($url);
                    if (!empty($untrailed)) {
                        $created_transients[] = wprs_reb_call_protected($ctrl, 'build_cache_key_for_url', [$untrailed]);
                    }
                    $cb_args = null;
                    $cb_ttl = null;
                    $cb_prep = null;
                    if ($with_hooks) {
                        $cb_args = static function ($args, $u) {
                            $GLOBALS['wprs_reb_hook_log'][] = ['http_args', $u];
                            return $args;
                        };
                        $cb_ttl = static function ($ttl) {
                            $GLOBALS['wprs_reb_hook_log'][] = ['cache_exp', $ttl];
                            return $ttl;
                        };
                        $cb_prep = static function ($resp, $u, $req, $body) {
                            $GLOBALS['wprs_reb_hook_log'][] = ['prepare', $u, strlen($body)];
                            $data = $resp->get_data();
                            $data['filtered'] = true;
                            $resp->set_data($data);
                            return $resp;
                        };
                        add_filter('rest_url_details_http_request_args', $cb_args, 10, 2);
                        add_filter('rest_url_details_cache_expiration', $cb_ttl, 10, 1);
                        add_filter('rest_prepare_url_details', $cb_prep, 10, 4);
                    }
                    $req = new WP_REST_Request('GET', '/wp-block-editor/v1/url-details');
                    $req->set_param('url', $url);
                    $res = $ctrl->parse_url_details($req);
                    if ($cb_args !== null) {
                        remove_filter('rest_url_details_http_request_args', $cb_args, 10);
                    }
                    if ($cb_ttl !== null) {
                        remove_filter('rest_url_details_cache_expiration', $cb_ttl, 10);
                    }
                    if ($cb_prep !== null) {
                        remove_filter('rest_prepare_url_details', $cb_prep, 10);
                    }
                    $out[] = ['response' => $res, 'http_log' => $GLOBALS['wprs_reb_http_log'], 'hook_log' => $GLOBALS['wprs_reb_hook_log']];
                }
            }
        } elseif ($function === 'WP_REST_Block_Patterns_Controller::get_items') {
            $pat_rp->setValue($pat_reg, []);
            $pat_rp_out->setValue($pat_reg, []);
            foreach ($in['patterns'] ?? [] as $p) {
                $pat_reg->register($p[0], $p[1]);
            }

            foreach ($in['ops'] as $op) {
                $cmd = $op[0];
                $ctrl = new WP_REST_Block_Patterns_Controller();
                if ($cmd === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                } elseif ($cmd === 'register_routes') {
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl->register_routes();
                    $out[] = $GLOBALS['wp_rest_server']->get_routes('wp/v2');
                } elseif ($cmd === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_item_schema();
                } elseif ($cmd === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($cmd === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/block-patterns/patterns');
                    $out[] = $ctrl->get_items_permissions_check($req);
                } elseif ($cmd === 'migrate_pattern_categories') {
                    $out[] = wprs_reb_call_protected($ctrl, 'migrate_pattern_categories', [$op[1]]);
                } elseif ($cmd === 'prepare_item_for_response') {
                    $params = $op[2];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? $extra_fields_spec : [];
                    $item = $pat_reg->get_registered($op[1]);
                    $req = new WP_REST_Request('GET', '/wp/v2/block-patterns/patterns');
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->prepare_item_for_response($item, $req);
                } elseif ($cmd === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $req = new WP_REST_Request('GET', '/wp/v2/block-patterns/patterns');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_items($req);
                }
            }
        } elseif ($function === 'WP_REST_Block_Pattern_Categories_Controller::get_item_schema') {
            $cat_rp->setValue($cat_reg, []);
            $cat_rp_out->setValue($cat_reg, []);
            foreach ($in['categories'] ?? [] as $c) {
                $cat_reg->register($c[0], $c[1]);
            }

            foreach ($in['ops'] as $op) {
                $cmd = $op[0];
                $ctrl = new WP_REST_Block_Pattern_Categories_Controller();
                if ($cmd === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                } elseif ($cmd === 'register_routes') {
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl->register_routes();
                    $out[] = $GLOBALS['wp_rest_server']->get_routes('wp/v2');
                } elseif ($cmd === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_item_schema();
                } elseif ($cmd === 'get_public_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_public_item_schema();
                } elseif ($cmd === 'get_items_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp/v2/block-patterns/categories');
                    $out[] = $ctrl->get_items_permissions_check($req);
                } elseif ($cmd === 'get_items') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $req = new WP_REST_Request($op[1], '/wp/v2/block-patterns/categories');
                    foreach ($op[2] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_items($req);
                } elseif ($cmd === 'prepare_item_for_response') {
                    $params = $op[2];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? $extra_fields_spec : [];
                    $req = new WP_REST_Request('GET', '/wp/v2/block-patterns/categories');
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->prepare_item_for_response($op[1], $req);
                }
            }
        } elseif ($function === 'WP_REST_Navigation_Fallback_Controller::get_item') {
            global $wpdb;
            $nav_id = (int) ($in['nav_post_id'] ?? 92401);

            foreach ($in['ops'] as $op) {
                $cmd = $op[0];
                $ctrl = new WP_REST_Navigation_Fallback_Controller();
                if ($cmd === 'set_user') {
                    wp_set_current_user((int) $op[1]);
                } elseif ($cmd === 'register_routes') {
                    $GLOBALS['wp_rest_server'] = new WP_REST_Server();
                    $ctrl->register_routes();
                    $out[] = $GLOBALS['wp_rest_server']->get_routes('wp-block-editor/v1');
                } elseif ($cmd === 'get_item_schema') {
                    $GLOBALS['wp_rest_additional_fields'] = $op[1] ? $extra_fields_spec : [];
                    $out[] = $ctrl->get_item_schema();
                } elseif ($cmd === 'get_item_permissions_check') {
                    $req = new WP_REST_Request('GET', '/wp-block-editor/v1/navigation-fallback');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item_permissions_check($req);
                } elseif ($cmd === 'prepare_links') {
                    $post_id = (int) $op[1];
                    $wpdb->delete($wpdb->posts, ['ID' => $post_id]);
                    $wpdb->insert($wpdb->posts, [
                        'ID' => $post_id,
                        'post_author' => 1,
                        'post_date' => '2099-01-01 00:00:00',
                        'post_date_gmt' => '2099-01-01 00:00:00',
                        'post_content' => '<!-- wp:page-list /-->',
                        'post_title' => 'Wprs Fallback Nav',
                        'post_excerpt' => '',
                        'post_status' => 'publish',
                        'comment_status' => 'closed',
                        'ping_status' => 'closed',
                        'post_password' => '',
                        'post_name' => 'wprs-fallback-nav',
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2099-01-01 00:00:00',
                        'post_modified_gmt' => '2099-01-01 00:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => 'https://example.test/?p=' . $post_id,
                        'menu_order' => 0,
                        'post_type' => 'wp_navigation',
                        'post_mime_type' => '',
                        'comment_count' => 0,
                    ]);
                    clean_post_cache($post_id);
                    $created_nav_posts[] = $post_id;
                    $post = get_post($post_id);
                    $out[] = wprs_reb_call_protected($ctrl, 'prepare_links', [$post]);
                } elseif ($cmd === 'prepare_item_for_response') {
                    $post_id = (int) $op[1];
                    $params = $op[2];
                    $add_extra = !empty($params['add_extra']);
                    unset($params['add_extra']);
                    $GLOBALS['wp_rest_additional_fields'] = $add_extra ? $extra_fields_spec : [];
                    $post = get_post($post_id);
                    $req = new WP_REST_Request('GET', '/wp-block-editor/v1/navigation-fallback');
                    foreach ($params as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->prepare_item_for_response($post, $req);
                } elseif ($cmd === 'get_item_missing') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $cb_no_create = '__return_false';
                    $cb_empty_posts = static function ($posts, $q) {
                        if ($q->get('post_type') === 'wp_navigation') {
                            return [];
                        }
                        return $posts;
                    };
                    add_filter('wp_navigation_should_create_fallback', $cb_no_create, 99);
                    add_filter('posts_pre_query', $cb_empty_posts, 99, 2);
                    $req = new WP_REST_Request('GET', '/wp-block-editor/v1/navigation-fallback');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item($req);
                    remove_filter('wp_navigation_should_create_fallback', $cb_no_create, 99);
                    remove_filter('posts_pre_query', $cb_empty_posts, 99);
                } elseif ($cmd === 'get_item_existing') {
                    $GLOBALS['wp_rest_additional_fields'] = [];
                    $req = new WP_REST_Request('GET', '/wp-block-editor/v1/navigation-fallback');
                    foreach ($op[1] as $k => $v) {
                        $req->set_param($k, $v);
                    }
                    $out[] = $ctrl->get_item($req);
                }
            }
        }

        $result = wprs_reb_wire($out);
    } finally {
        $GLOBALS['wp_filter'] = $saved_filters;
        wp_set_current_user($saved_user_id);
        $pat_rp->setValue($pat_reg, $saved_patterns);
        $pat_rp_out->setValue($pat_reg, $saved_patterns_out);
        $cat_rp->setValue($cat_reg, $saved_cats);
        $cat_rp_out->setValue($cat_reg, $saved_cats_out);
        foreach (array_unique($created_transients) as $tkey) {
            delete_site_transient($tkey);
        }
        foreach (array_unique($created_nav_posts) as $pid) {
            global $wpdb;
            $wpdb->delete($wpdb->posts, ['ID' => $pid]);
            clean_post_cache($pid);
        }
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
    'WP_REST_View_Config_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-view-config-controller.php',
    'WP_REST_URL_Details_Controller::parse_url_details' => 'wp-includes/rest-api/endpoints/class-wp-rest-url-details-controller.php',
    'WP_REST_Block_Patterns_Controller::get_items' => 'wp-includes/rest-api/endpoints/class-wp-rest-block-patterns-controller.php',
    'WP_REST_Block_Pattern_Categories_Controller::get_item_schema' => 'wp-includes/rest-api/endpoints/class-wp-rest-block-pattern-categories-controller.php',
    'WP_REST_Navigation_Fallback_Controller::get_item' => 'wp-includes/rest-api/endpoints/class-wp-rest-navigation-fallback-controller.php',
];
$source = $source_map[$function];
wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
