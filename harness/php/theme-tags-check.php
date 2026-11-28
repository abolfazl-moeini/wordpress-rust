<?php
// Template-tag oracle: sets up the main query for each anonymous GET request
// (as theme-blocks-check.php does), then calls each general-template.php
// function with the given arguments. Output echoed by the function is captured
// next to its return value. Compared with `wprs query-check --tags`.
$items = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
/** A value with every array as ['__pairs' => [[key, value], ...]] (keeps key order and types). */
function wprs_pairs($v) {
    if (!is_array($v)) { return $v; }
    $out = [];
    foreach ($v as $k => $x) { $out[] = [$k, wprs_pairs($x)]; }
    return ['__pairs' => $out];
}
/** the_widget( $class, $instance ) output. */
function wprs_the_widget($class, $instance) {
    ob_start();
    the_widget($class, $instance);
    return ob_get_clean();
}
/** The registered widget object's form( $instance ) output and return value for number $number. */
function wprs_widget_form($id_base, $number, $instance) {
    $w = $GLOBALS['wp_widget_factory']->get_widget_object($id_base);
    $w->_set($number);
    ob_start();
    $r = $w->form($instance);
    return [ob_get_clean(), $r];
}
/** The registered widget object's update( $new, $old ). */
function wprs_widget_update($id_base, $new, $old) {
    return wprs_pairs($GLOBALS['wp_widget_factory']->get_widget_object($id_base)->update($new, $old));
}
/** Seeded post's to_ping / pinged columns put where a ping scenario wants them. */
function wprs_ping_reset($sc) {
    global $wpdb;
    $wpdb->update($wpdb->posts, ['to_ping' => $sc['to_ping'] ?? '', 'pinged' => $sc['pinged'] ?? ''], ['ID' => $sc['post']]);
    clean_post_cache($sc['post']);
}
function wprs_ping_state($id) {
    global $wpdb;
    return $wpdb->get_row($wpdb->prepare("SELECT to_ping, pinged FROM {$wpdb->posts} WHERE ID = %d", $id), ARRAY_A);
}
function wprs_ping_setup($port) {
    add_filter('http_request_host_is_external', '__return_true');
    add_filter('http_allowed_safe_ports', static fn($ports) => array_merge($ports, [$port]));
    return null;
}
function wprs_discover_pingback($url) { return discover_pingback_server_uri($url); }
function wprs_trackback($sc) {
    wprs_ping_reset($sc);
    return ['ret' => trackback($sc['url'], $sc['title'], $sc['excerpt'], $sc['post']), 'state' => wprs_ping_state($sc['post'])];
}
/** One weblog_ping() / generic_ping() scenario (see comment_pings.rs). */
function wprs_weblog_ping($sc) {
    // The scenario's blogname and ping_sites are restored afterwards: the reference database keeps
    // them otherwise and every later case on the instance (the Customizer templates print the
    // blog name) then differs from the wprs binary.
    $saved = [];
    foreach (['blogname' => 'blogname', 'ping_sites' => 'sites'] as $option => $key) {
        if (isset($sc[$key])) { $saved[$option] = get_option($option); update_option($option, $sc[$key]); }
    }
    try {
        if (!empty($sc['generic'])) { return ['ret' => generic_ping($sc['post'] ?? 0)]; }
        weblog_ping($sc['server'] ?? '', $sc['path'] ?? '');
        return ['ret' => null];
    } finally {
        foreach ($saved as $option => $value) { update_option($option, $value); }
    }
}
function wprs_wp_comment_magic($id, $names) {
    $c = WP_Comment::get_instance($id);
    if (!$c) { return ['instance' => false]; }
    $props = [];
    foreach ($names as $name) { $props[$name] = ['isset' => isset($c->$name), 'get' => $c->$name]; }
    return ['instance' => ['comment_ID' => $c->comment_ID, 'comment_post_ID' => $c->comment_post_ID], 'props' => $props];
}
function wprs_do_all_trackbacks($sc) {
    global $wpdb;
    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id BETWEEN 9201 AND 9203 AND meta_key = '_trackbackme'");
    for ($post = 9201; $post <= 9203; $post++) {
        wprs_ping_reset(['post' => $post, 'to_ping' => $sc['to_ping'][(string) $post] ?? '', 'pinged' => $sc['pinged'][(string) $post] ?? '']);
        if (in_array($post, $sc['flagged'] ?? [], true)) { add_post_meta($post, '_trackbackme', '1'); }
    }
    do_all_trackbacks();
    $states = [];
    for ($post = 9201; $post <= 9203; $post++) {
        $states[] = ['state' => wprs_ping_state($post), 'flag' => (string) $wpdb->get_var("SELECT COUNT(*) FROM {$wpdb->postmeta} WHERE post_id = $post AND meta_key = '_trackbackme'")];
    }
    return $states;
}
function wprs_do_trackbacks($sc) {
    wprs_ping_reset($sc);
    $r = do_trackbacks(!empty($sc['missing']) ? 99999999 : $sc['post']);
    return ['ret' => is_bool($r) ? $r : null, 'state' => wprs_ping_state($sc['post'])];
}
function wprs_ixr_val_in($v) {
    if (is_array($v)) {
        if (array_key_exists('__ixr_date', $v)) { return new IXR_Date($v['ts'] ?? 0); }
        $out = [];
        foreach ($v as $k => $item) { $out[$k] = wprs_ixr_val_in($item); }
        return $out;
    }
    return $v;
}
function wprs_ixr_val_out($v) {
    if (is_object($v)) {
        $out = ['__class' => get_class($v)];
        foreach (get_object_vars($v) as $k => $val) { $out[$k] = wprs_ixr_val_out($val); }
        return $out;
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $val) { $out[$k] = wprs_ixr_val_out($val); }
        return $out;
    }
    return $v;
}
function wprs_pingback($sc) {
    wprs_ping_reset($sc);
    $post = !empty($sc['missing']) ? 99999999 : $sc['post'];
    $ua_cb = null;
    if (isset($sc['ua_suffix'])) {
        $suffix = $sc['ua_suffix'];
        $ua_cb = static fn($ua) => $ua . $suffix;
        add_filter('pingback_useragent', $ua_cb, 10, 5);
    }
    $pre_ping_fired = 0;
    $pre_cb = static function () use (&$pre_ping_fired) { $pre_ping_fired++; };
    add_action('pre_ping', $pre_cb, 10, 3);
    try {
        $ret = pingback($sc['content'] ?? '', $post);
    } finally {
        if ($ua_cb) { remove_filter('pingback_useragent', $ua_cb, 10); }
        remove_action('pre_ping', $pre_cb, 10);
    }
    return ['ret' => $ret, 'state' => wprs_ping_state($sc['post']), 'pre_ping_fired' => $pre_ping_fired];
}
function wprs_ixr_client($sc) {
    require_once ABSPATH . WPINC . '/class-IXR.php';
    require_once ABSPATH . WPINC . '/class-wp-http-ixr-client.php';
    $kind = $sc['kind'] ?? 'http';
    $server = $sc['server'] ?? '';
    $path = $sc['path'] ?? false;
    $port = array_key_exists('port', $sc) ? $sc['port'] : ($kind === 'http' ? false : 80);
    $timeout = $sc['timeout'] ?? 15;
    $php4 = !empty($sc['php4']);
    $debug = !empty($sc['debug']);
    $hdr_cb = null;
    if (isset($sc['filter_header'])) {
        $fh = $sc['filter_header'];
        $hdr_cb = static function ($h) use ($fh) { $h['X-Ixr-Custom'] = $fh; return $h; };
        add_filter('wp_http_ixr_client_headers', $hdr_cb, 10, 1);
    }
    try {
        if ($kind === 'client') {
            $c = new IXR_Client($server, $path, $port, $timeout);
            if ($php4) { $c->IXR_Client($server, $path, $port, $timeout); }
            if (isset($sc['header'])) { $c->headers['X-Ixr-Custom'] = $sc['header']; }
            $c->debug = $debug;
            ob_start();
            $q = isset($sc['query']) ? $c->query(...array_map('wprs_ixr_val_in', $sc['query'])) : null;
            $debug_out = ob_get_clean();
            return [
                'server' => $c->server, 'port' => $c->port, 'path' => $c->path,
                'useragent' => $c->useragent, 'timeout' => $c->timeout, 'query' => $q,
                'is_error' => $c->isError(),
                'error_code' => $c->isError() ? $c->getErrorCode() : null,
                'error_msg' => $c->isError() ? $c->getErrorMessage() : null,
                'response' => $q === true ? wprs_ixr_val_out($c->getResponse()) : null,
                'debug_out' => $debug_out,
            ];
        }
        if ($kind === 'multicall') {
            $c = new IXR_ClientMulticall($server, $path, $port);
            if ($php4) { $c->IXR_ClientMulticall($server, $path, $port); }
            foreach ($sc['calls'] ?? [] as $call) {
                $c->addCall(...array_map('wprs_ixr_val_in', $call));
            }
            if (isset($sc['header'])) { $c->headers['X-Ixr-Custom'] = $sc['header']; }
            $q = !empty($sc['run_query']) ? $c->query() : null;
            return [
                'server' => $c->server, 'port' => $c->port, 'path' => $c->path,
                'useragent' => $c->useragent, 'calls' => $c->calls, 'query' => $q,
                'is_error' => $c->isError(),
                'error_code' => $c->isError() ? $c->getErrorCode() : null,
                'error_msg' => $c->isError() ? $c->getErrorMessage() : null,
                'response' => $q === true ? wprs_ixr_val_out($c->getResponse()) : null,
            ];
        }
        $c = new WP_HTTP_IXR_Client($server, $path, $port, $timeout);
        if (isset($sc['header'])) { $c->headers['X-Ixr-Custom'] = $sc['header']; }
        $c->debug = $debug;
        ob_start();
        $q = isset($sc['query']) ? $c->query(...array_map('wprs_ixr_val_in', $sc['query'])) : null;
        $debug_out = ob_get_clean();
        $err_msg = $c->isError() ? $c->getErrorMessage() : null;
        if (!empty($sc['normalize_transport']) && is_string($err_msg) && str_starts_with($err_msg, 'transport error: http_request_failed ')) {
            $err_msg = 'transport error: http_request_failed <detail>';
        }
        return [
            'scheme' => $c->scheme, 'server' => $c->server, 'port' => $c->port,
            'path' => $c->path, 'useragent' => $c->useragent, 'timeout' => $c->timeout,
            'query' => $q, 'is_error' => $c->isError(),
            'error_code' => $c->isError() ? $c->getErrorCode() : null,
            'error_msg' => $err_msg,
            'response' => $q === true ? wprs_ixr_val_out($c->getResponse()) : null,
            'debug_out' => $debug_out,
        ];
    } finally {
        if ($hdr_cb) { remove_filter('wp_http_ixr_client_headers', $hdr_cb, 10); }
    }
}
function wprs_ixr_cb_add($args) { return (int) ($args[0] ?? 0) + (int) ($args[1] ?? 0); }
function wprs_ixr_cb_echo($args) { return $args; }
function wprs_ixr_introspection($sc) {
    require_once ABSPATH . WPINC . '/class-IXR.php';
    $s = new IXR_IntrospectionServer();
    if (!empty($sc['php4'])) { $s->IXR_IntrospectionServer(); }
    foreach ($sc['add'] ?? [] as $item) {
        $s->addCallback($item['method'], $item['callback'], $item['sig'], $item['help']);
    }
    $op = $sc['op'] ?? 'info';
    if ($op === 'info') {
        return [
            'callbacks' => $s->callbacks, 'capabilities' => $s->capabilities,
            'signatures' => $s->signatures, 'help' => $s->help,
            'listMethods' => $s->listMethods([]),
        ];
    }
    if ($op === 'methodHelp') { return $s->methodHelp($sc['method']); }
    if ($op === 'methodSignature') {
        $sig = $s->methodSignature($sc['method']);
        if (is_array($sig)) {
            foreach ($sig as $i => $item) {
                if ($item instanceof IXR_Date) { $sig[$i] = '<IXR_Date>'; }
            }
        }
        return wprs_ixr_val_out($sig);
    }
    if ($op === 'call') {
        $m = $sc['method'] ?? '';
        $s->message = new stdClass();
        $s->message->methodName = $sc['msg_method'] ?? $m;
        return wprs_ixr_val_out($s->call($m, wprs_ixr_val_in($sc['args'] ?? [])));
    }
    throw new RuntimeException('unknown introspection op: ' . $op);
}
function wprs_xmlrpc_hooks($sc) {
    require_once ABSPATH . WPINC . '/class-IXR.php';
    require_once ABSPATH . WPINC . '/class-wp-xmlrpc-server.php';
    $op = $sc['op'] ?? '';
    if ($op === 'ixr_message_hooks') {
        $seen_limit = null;
        $seen_chunk = null;
        $lim = $sc['limit'] ?? 30000;
        $chk = $sc['chunk'] ?? 262144;
        $cb1 = static function ($v) use (&$seen_limit, $lim) { $seen_limit = $v; return $lim; };
        $cb2 = static function ($v) use (&$seen_chunk, $chk) { $seen_chunk = $v; return $chk; };
        add_filter('xmlrpc_element_limit', $cb1, 10, 1);
        add_filter('xmlrpc_chunk_parsing_size', $cb2, 10, 1);
        try {
            $m = new IXR_Message($sc['xml'] ?? '');
            $ok = $m->parse();
        } finally {
            remove_filter('xmlrpc_element_limit', $cb1, 10);
            remove_filter('xmlrpc_chunk_parsing_size', $cb2, 10);
        }
        return ['ok' => $ok, 'method' => $m->methodName, 'seen_limit' => $seen_limit, 'seen_chunk' => $seen_chunk];
    }
    if ($op === 'xmlrpc_methods') {
        $cb = static function ($methods) {
            unset($methods['demo.sayHello']);
            $methods['custom.ping'] = 'this:custom_ping';
            return $methods;
        };
        add_filter('xmlrpc_methods', $cb, 10, 1);
        try { $srv = new wp_xmlrpc_server(); } finally { remove_filter('xmlrpc_methods', $cb, 10); }
        $srv->callbacks = $srv->methods;
        $res = $srv->call('demo.sayHello', []);
        return [
            'has_say' => $srv->hasMethod('demo.sayHello'),
            'has_custom' => $srv->hasMethod('custom.ping'),
            'call_say_code' => ($res instanceof IXR_Error) ? $res->code : null,
        ];
    }
    if ($op === 'xmlrpc_login_error') {
        $cb = static fn() => new IXR_Error(499, 'Custom login fail');
        add_filter('xmlrpc_login_error', $cb, 10, 2);
        try {
            $srv = new wp_xmlrpc_server();
            $srv->login('no_such_user_xyz', 'wrong_pass');
        } finally {
            remove_filter('xmlrpc_login_error', $cb, 10);
        }
        return ['code' => $srv->error->code, 'message' => $srv->error->message];
    }
    if ($op === 'xmlrpc_blog_options') {
        $cb = static function ($opts) {
            $opts['custom_opt'] = ['desc' => 'Custom Opt', 'readonly' => true, 'value' => 'hello-opt'];
            return $opts;
        };
        add_filter('xmlrpc_blog_options', $cb, 10, 1);
        try { $srv = new wp_xmlrpc_server(); } finally { remove_filter('xmlrpc_blog_options', $cb, 10); }
        $got = $srv->_getOptions(['custom_opt', 'software_name']);
        return ['custom_opt' => $got['custom_opt'] ?? null, 'software_name' => $got['software_name'] ?? null];
    }
    if ($op === 'xmlrpc_pingback_error') {
        $cb = static fn($err) => ($err->code === 48) ? $err : new IXR_Error(50, 'Custom pb');
        add_filter('xmlrpc_pingback_error', $cb, 10, 1);
        try {
            $srv = new wp_xmlrpc_server();
            $rm = new ReflectionMethod($srv, 'pingback_error');
            $rm->setAccessible(true);
            $e33 = $rm->invoke($srv, 33, 'Target invalid.');
            $e48 = $rm->invoke($srv, 48, 'Already registered.');
        } finally {
            remove_filter('xmlrpc_pingback_error', $cb, 10);
        }
        return [
            'e33' => ['code' => $e33->code, 'message' => $e33->message],
            'e48' => ['code' => $e48->code, 'message' => $e48->message],
        ];
    }
    if ($op === 'xmlrpc_prepare_all') {
        $cbs = [];
        foreach ([
            'xmlrpc_prepare_post' => 'post',
            'xmlrpc_prepare_page' => 'page',
            'xmlrpc_prepare_media_item' => 'media',
            'xmlrpc_prepare_post_type' => 'post_type',
            'xmlrpc_prepare_taxonomy' => 'taxonomy',
            'xmlrpc_prepare_term' => 'term',
            'xmlrpc_prepare_user' => 'user',
            'xmlrpc_prepare_comment' => 'comment',
        ] as $hook => $tag) {
            $cbs[$hook] = static function ($arr) use ($tag) { $arr['x_hook'] = $tag; return $arr; };
            add_filter($hook, $cbs[$hook], 10, 3);
        }
        try {
            $srv = new wp_xmlrpc_server();
            $m = static function ($name, ...$a) use ($srv) {
                $rm = new ReflectionMethod($srv, $name);
                $rm->setAccessible(true);
                return $rm->invoke($srv, ...$a);
            };
            $post = get_post(9201, ARRAY_A);
            $post_obj = get_post(9201);
            $fake_comment = new WP_Comment((object) [
                'comment_ID' => '1', 'comment_post_ID' => '9201', 'comment_author' => 'Tester',
                'comment_author_email' => 't@example.com', 'comment_author_url' => '',
                'comment_author_IP' => '127.0.0.1', 'comment_date' => '2024-04-01 00:00:00',
                'comment_date_gmt' => '2024-04-01 00:00:00', 'comment_content' => 'hi',
                'comment_approved' => '1', 'comment_parent' => '0', 'user_id' => '0',
                'comment_type' => 'comment',
            ]);
            $r = [
                'post' => ($m('_prepare_post', $post, ['post'])['x_hook'] ?? null),
                'page' => ($m('_prepare_page', $post_obj)['x_hook'] ?? null),
                'media' => ($m('_prepare_media_item', null, 'thumbnail')['x_hook'] ?? null),
                'post_type' => ($m('_prepare_post_type', get_post_type_object('post'), [])['x_hook'] ?? null),
                'taxonomy' => ($m('_prepare_taxonomy', get_taxonomy('category'), [])['x_hook'] ?? null),
                'term' => ($m('_prepare_term', ['term_id' => 1, 'term_group' => 0, 'term_taxonomy_id' => 1, 'parent' => 0, 'count' => 1])['x_hook'] ?? null),
                'user' => ($m('_prepare_user', get_userdata(1), [])['x_hook'] ?? null),
                'comment' => ($m('_prepare_comment', $fake_comment)['x_hook'] ?? null),
            ];
        } finally {
            foreach ($cbs as $hook => $cb) { remove_filter($hook, $cb, 10); }
        }
        return $r;
    }
    if ($op === 'xmlrpc_insert_and_publish') {
        if (!defined('XMLRPC_REQUEST')) { define('XMLRPC_REQUEST', true); }
        $published_ids = [];
        $cb_ipd = static function ($pd) { $pd['post_title'] = 'Filtered XMLRPC Title'; return $pd; };
        $cb_pp = static function ($id) use (&$published_ids) { $published_ids[] = (int) $id; };
        add_filter('xmlrpc_wp_insert_post_data', $cb_ipd, 10, 2);
        add_action('xmlrpc_publish_post', $cb_pp, 10, 1);
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        try {
            $srv = new wp_xmlrpc_server();
            $rm = new ReflectionMethod($srv, '_insert_post');
            $rm->setAccessible(true);
            $pd = ['post_type' => 'post', 'post_status' => 'publish', 'post_title' => 'Original Title', 'post_content' => 'Body', 'post_author' => 1];
            $saved_id = (int) $rm->invoke($srv, get_userdata(1), $pd);
            $title = get_post_field('post_title', $saved_id);
            wp_delete_post($saved_id, true);
        } finally {
            wp_set_current_user($prev_user);
            remove_filter('xmlrpc_wp_insert_post_data', $cb_ipd, 10);
            remove_action('xmlrpc_publish_post', $cb_pp, 10);
        }
        return ['title' => $title, 'publish_hook_fired' => in_array($saved_id, $published_ids, true)];
    }
    if ($op === 'magic_call') {
        $srv = new wp_xmlrpc_server();
        $name = $sc['name'] ?? 'unknown';
        return $srv->$name();
    }
    if ($op === 'log_io') {
        $dep = [];
        $cb = static function ($fn, $rep, $ver) use (&$dep) { $dep[] = [$fn, $rep, $ver]; };
        add_action('deprecated_function_run', $cb, 10, 3);
        try {
            // logIO lives at the bottom of xmlrpc.php; invoke the same deprecation sequence.
            _deprecated_function('logIO', '3.4.0', 'error_log()');
        } finally {
            remove_action('deprecated_function_run', $cb, 10);
        }
        return ['logged' => false, 'deprecated' => $dep];
    }
    if ($op === 'entry_hooks') {
        $rsd_fired = 0;
        $cb_rsd = static function () use (&$rsd_fired) { $rsd_fired++; };
        add_action('xmlrpc_rsd_apis', $cb_rsd, 10, 0);
        ob_start();
        do_action('xmlrpc_rsd_apis');
        ob_end_clean();
        remove_action('xmlrpc_rsd_apis', $cb_rsd, 10);

        $seen_class = '';
        $cb_cls = static function ($c) use (&$seen_class) { $seen_class = $c; return $c; };
        add_filter('wp_xmlrpc_server_class', $cb_cls, 10, 1);
        apply_filters('wp_xmlrpc_server_class', 'wp_xmlrpc_server');
        remove_filter('wp_xmlrpc_server_class', $cb_cls, 10);

        $cb_die = static fn($h) => $h . ':custom';
        add_filter('wp_die_xmlrpc_handler', $cb_die, 10, 1);
        $die_h = apply_filters('wp_die_xmlrpc_handler', '_xmlrpc_wp_die_handler');
        remove_filter('wp_die_xmlrpc_handler', $cb_die, 10);

        return ['rsd_status' => 200, 'rsd_fired' => $rsd_fired, 'seen_class' => $seen_class, 'die_handler' => $die_h];
    }
    throw new RuntimeException('unknown xmlrpc_hooks op: ' . $op);
}
function wprs_custom_partial_cb($partial) {
    return 'rendered:' . $partial->id;
}
function wprs_customize_api($sc) {
    require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
    require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
    require_once ABSPATH . WPINC . '/customize/class-wp-customize-filter-setting.php';
    $op = $sc['op'] ?? '';
    if ($op === 'partial_basic') {
        $mgr = new WP_Customize_Manager();
        $sr = $mgr->selective_refresh;
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $mgr->add_setting('blogname');
        $mgr->add_setting('nav_menu_instance');
        $mgr->add_setting('forbidden_setting', ['capability' => 'nonexistent_cap_xyz']);
        try {
            $p = new WP_Customize_Partial($sr, $sc['id'], $sc['args'] ?? []);
            $ret = [
                'id_data' => $p->id_data(),
                'json' => $p->json(),
                'render' => $p->render(),
                'cap_ok' => $p->check_capabilities(),
            ];
        } finally {
            wp_set_current_user($prev_user);
        }
        return $ret;
    }
    if ($op === 'partial_render_filters') {
        $mgr = new WP_Customize_Manager();
        $sr = $mgr->selective_refresh;
        $cb1 = static fn($r) => $r . '|global';
        $cb2 = static fn($r) => $r . '|specific';
        add_filter('customize_partial_render', $cb1, 10, 3);
        add_filter('customize_partial_render_blogname', $cb2, 10, 3);
        try {
            $p = new WP_Customize_Partial($sr, 'blogname', ['render_callback' => static fn($partial) => 'base:' . $partial->id]);
            $out = $p->render();
        } finally {
            remove_filter('customize_partial_render', $cb1, 10);
            remove_filter('customize_partial_render_blogname', $cb2, 10);
        }
        return $out;
    }
    if ($op === 'selective_refresh') {
        $mgr = new WP_Customize_Manager();
        $sr = new WP_Customize_Selective_Refresh($mgr);
        $sr->add_partial('blogname', ['selector' => '.site-title']);
        $class_seen = [];
        $cb_args = static fn($args, $id) => str_starts_with($id, 'dyn_') ? ['selector' => '.' . $id] : $args;
        $cb_cls = static function ($cls, $id) use (&$class_seen) { $class_seen[] = $id; return $cls; };
        add_filter('customize_dynamic_partial_args', $cb_args, 10, 2);
        add_filter('customize_dynamic_partial_class', $cb_cls, 10, 3);
        try {
            $added = $sr->add_dynamic_partials(['blogname', 'dyn_one', 'skip_me']);
        } finally {
            remove_filter('customize_dynamic_partial_args', $cb_args, 10);
            remove_filter('customize_dynamic_partial_class', $cb_cls, 10);
        }
        $has_dyn = null !== $sr->get_partial('dyn_one');
        $has_skip = null !== $sr->get_partial('skip_me');
        $before_count = count($sr->partials());
        $sr->remove_partial('dyn_one');
        $after_count = count($sr->partials());
        $sr->init_preview();
        $sr->enqueue_preview_scripts();
        $rp = new ReflectionProperty($sr, 'current_partial_id');
        $rp->setAccessible(true);
        $rp->setValue($sr, 'blogname');
        $err_ret = $sr->handle_error(2, 'Sample warning', 'file.php', 42);
        $re = new ReflectionProperty($sr, 'triggered_errors');
        $re->setAccessible(true);
        return [
            'added_ids' => array_map(static fn($p) => $p->id, $added),
            'class_seen' => $class_seen,
            'has_dyn' => $has_dyn,
            'has_skip' => $has_skip,
            'before_count' => $before_count,
            'after_count' => $after_count,
            'err_ret' => $err_ret,
            'err_count' => count($re->getValue($sr)),
            'script_enqueued' => wp_script_is('customize-selective-refresh', 'enqueued'),
        ];
    }
    if ($op === 'filter_setting_update') {
        $mgr = new WP_Customize_Manager();
        $s = new WP_Customize_Filter_Setting($mgr, 'fs_test');
        return $s->update('ignored');
    }
    if ($op === 'manager_registries') {
        $mgr = new WP_Customize_Manager();
        $mgr->add_setting('my_setting', ['default' => 'hello']);
        $cb = static fn($args, $id) => str_starts_with($id, 'dyn_set_') ? ['type' => 'option'] : $args;
        add_filter('customize_dynamic_setting_args', $cb, 10, 2);
        try {
            $dyn_added = $mgr->add_dynamic_settings(['my_setting', 'dyn_set_1', 'ignored_set']);
        } finally {
            remove_filter('customize_dynamic_setting_args', $cb, 10);
        }
        $mgr->add_panel('p1');
        $mgr->register_panel_type('WP_Customize_Panel');
        $mgr->add_section('s1');
        $mgr->register_section_type('WP_Customize_Section');
        $mgr->add_control('c1');
        $mgr->register_control_type('WP_Customize_Control');
        $before = [
            'settings' => array_values(array_map(static fn($s) => $s->id, $mgr->settings())),
            'panels' => array_values(array_map(static fn($p) => $p->id, $mgr->panels())),
            'sections' => array_values(array_map(static fn($s) => $s->id, $mgr->sections())),
            'controls' => array_values(array_map(static fn($c) => $c->id, $mgr->controls())),
            'containers' => count($mgr->containers()),
            'dyn_added' => array_values(array_map(static fn($s) => $s->id, $dyn_added)),
            'has_s' => null !== $mgr->get_setting('my_setting'),
            'has_p' => null !== $mgr->get_panel('p1'),
            'has_sec' => null !== $mgr->get_section('s1'),
            'has_c' => null !== $mgr->get_control('c1'),
        ];
        $mgr->remove_setting('dyn_set_1');
        $mgr->remove_panel('p1');
        $mgr->remove_section('s1');
        $mgr->remove_control('c1');
        return [
            'before' => $before,
            'after_removed' => [
                'has_dyn_s' => null !== $mgr->get_setting('dyn_set_1'),
                'has_p' => null !== $mgr->get_panel('p1'),
                'has_sec' => null !== $mgr->get_section('s1'),
                'has_c' => null !== $mgr->get_control('c1'),
            ],
        ];
    }
    if ($op === 'manager_post_values') {
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $mgr = new WP_Customize_Manager();
        $fired = [];
        $cb1 = static function () use (&$fired) { $fired[] = 'specific'; };
        $cb2 = static function ($id) use (&$fired) { $fired[] = 'generic:' . $id; };
        add_action('customize_post_value_set_blogname', $cb1, 10, 2);
        add_action('customize_post_value_set', $cb2, 10, 3);
        try {
            $mgr->set_post_value('blogname', 'New Site Title');
            $unsanitized = $mgr->unsanitized_post_values();
            $s_hit = new WP_Customize_Setting($mgr, 'blogname');
            $s_miss = new WP_Customize_Setting($mgr, 'missing_key');
            $pv_hit = $mgr->post_value($s_hit, 'fallback');
            $pv_miss = $mgr->post_value($s_miss, 'fallback');
        } finally {
            remove_action('customize_post_value_set_blogname', $cb1, 10);
            remove_action('customize_post_value_set', $cb2, 10);
            wp_set_current_user($prev_user);
        }
        return [
            'fired' => $fired,
            'unsanitized_blogname' => $unsanitized['blogname'] ?? null,
            'pv_hit' => $pv_hit,
            'pv_miss' => $pv_miss,
        ];
    }
    if ($op === 'manager_validity_and_urls') {
        $mgr = new WP_Customize_Manager([
            'changeset_uuid' => '11111111-2222-3333-4444-555555555555',
            'messenger_channel' => 'preview-0',
        ]);
        $valid_true = $mgr->prepare_setting_validity_for_js(true);
        $err = new WP_Error('invalid', 'Bad value.', 'extra');
        $err->add('invalid', 'Try again.');
        $valid_err = $mgr->prepare_setting_validity_for_js($err);

        $home = home_url('/');
        $state_ok = $mgr->add_state_query_params($home . 'sample/');
        $state_ext = $mgr->add_state_query_params('https://evil.example/x');

        $mgr->set_preview_url($home . 'about/');
        $prev_ok = $mgr->get_preview_url();
        $mgr->set_preview_url('https://evil.example/x');
        $prev_bad = $mgr->get_preview_url();

        $mgr->set_return_url($home . 'wp-admin/');
        $ret_ok = $mgr->get_return_url();

        $old_ua = $_SERVER['HTTP_USER_AGENT'] ?? null;
        $_SERVER['HTTP_USER_AGENT'] = 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile/15E148';
        $ios_iphone = $mgr->is_ios();
        $_SERVER['HTTP_USER_AGENT'] = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)';
        $ios_desktop = $mgr->is_ios();
        if ($old_ua === null) { unset($_SERVER['HTTP_USER_AGENT']); } else { $_SERVER['HTTP_USER_AGENT'] = $old_ua; }

        $old_pagenow = $GLOBALS['pagenow'] ?? null;
        $GLOBALS['pagenow'] = 'customize.php';
        $hb_on = $mgr->add_customize_screen_to_heartbeat_settings([]);
        $GLOBALS['pagenow'] = 'index.php';
        $hb_off = $mgr->add_customize_screen_to_heartbeat_settings([]);
        if ($old_pagenow === null) { unset($GLOBALS['pagenow']); } else { $GLOBALS['pagenow'] = $old_pagenow; }

        $rp_rev = new ReflectionProperty($mgr, 'store_changeset_revision');
        $rp_rev->setAccessible(true);
        $cs_post = (object) ['post_type' => 'customize_changeset'];
        $reg_post = (object) ['post_type' => 'post'];
        $rp_rev->setValue($mgr, true);
        $rev_cs_true = $mgr->_filter_revision_post_has_changed(false, null, $cs_post);
        $rp_rev->setValue($mgr, false);
        $rev_cs_false = $mgr->_filter_revision_post_has_changed(true, null, $cs_post);
        $rev_post = $mgr->_filter_revision_post_has_changed(true, null, $reg_post);

        $dep404 = [];
        $cb_dep = static function ($fn, $rep, $ver) use (&$dep404) { $dep404[] = [$fn, $rep, $ver]; };
        add_action('deprecated_function_run', $cb_dep, 10, 3);
        try { $mgr->customize_preview_override_404_status(); } finally { remove_action('deprecated_function_run', $cb_dep, 10); }

        $cs_id = wp_insert_post(['post_type' => 'customize_changeset', 'post_status' => 'auto-draft', 'post_content' => '{}']);
        $caps_cs = $mgr->grant_edit_post_capability_for_changeset(['edit_posts'], 'edit_post', 1, [$cs_id]);
        $caps_other = $mgr->grant_edit_post_capability_for_changeset(['edit_posts'], 'edit_post', 1, [1]);
        wp_delete_post($cs_id, true);

        return [
            'valid_true' => $valid_true,
            'valid_err' => $valid_err,
            'state_ok' => $state_ok,
            'state_ext' => $state_ext,
            'prev_ok' => $prev_ok,
            'prev_bad' => $prev_bad,
            'ret_ok' => $ret_ok,
            'ios_iphone' => $ios_iphone,
            'ios_desktop' => $ios_desktop,
            'hb_on' => $hb_on,
            'hb_off' => $hb_off,
            'rev' => [$rev_cs_true, $rev_cs_false, $rev_post],
            'dep404' => $dep404,
            'theme_name' => $mgr->theme()->display('Name'),
            'current_theme' => $mgr->current_theme('ignored'),
            'template_root' => $mgr->get_template_root(),
            'stylesheet_root' => $mgr->get_stylesheet_root(),
            'caps_cs' => $caps_cs,
            'caps_other' => $caps_other,
        ];
    }
    if ($op === 'date_time_control') {
        require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-date-time-control.php';
        $mgr = new WP_Customize_Manager();
        $ctrl = new WP_Customize_Date_Time_Control($mgr, 'dt_ctrl', [
            'min_year' => 2000, 'max_year' => 2050, 'allow_past_date' => false,
            'include_time' => true, 'twelve_hour_format' => false,
        ]);
        $full = $ctrl->json();
        $j = [
            'type' => $full['type'], 'maxYear' => $full['maxYear'], 'minYear' => $full['minYear'],
            'allowPastDate' => $full['allowPastDate'], 'twelveHourFormat' => $full['twelveHourFormat'],
            'includeTime' => $full['includeTime'],
        ];
        $months = $ctrl->get_month_choices();
        $offsets = array_map([$ctrl, 'format_gmt_offset'], [-5.5, -5.0, 0.0, 5.75, 9.25]);
        $saved_tz = get_option('timezone_string');
        $saved_off = get_option('gmt_offset');
        try {
            update_option('timezone_string', '');
            update_option('gmt_offset', 0);
            $tz_utc = $ctrl->get_timezone_info();
            update_option('gmt_offset', -5);
            $tz_off = $ctrl->get_timezone_info();
            $bad_tz_cb = static fn() => 'Not/A_Zone';
            add_filter('pre_option_timezone_string', $bad_tz_cb, 10, 1);
            $tz_bad = $ctrl->get_timezone_info();
            remove_filter('pre_option_timezone_string', $bad_tz_cb, 10);
            update_option('timezone_string', 'UTC');
            $tz_named = $ctrl->get_timezone_info();
        } finally {
            update_option('timezone_string', $saved_tz);
            update_option('gmt_offset', $saved_off);
        }
        return [
            'json' => $j, 'months' => $months, 'offsets' => $offsets,
            'tz_utc' => $tz_utc, 'tz_off' => $tz_off, 'tz_bad' => $tz_bad, 'tz_named' => $tz_named,
        ];
    }
    if ($op === 'controls_and_sections') {
        require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
        require_once ABSPATH . WPINC . '/class-wp-customize-section.php';
        require_once ABSPATH . WPINC . '/class-wp-customize-panel.php';
        require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-sidebar-section.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-location-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-sidebar-block-editor-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-widget-area-customize-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-widget-form-customize-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-item-control.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menus-panel.php';

        $mgr = new WP_Customize_Manager();
        if (empty($mgr->widgets)) { $mgr->widgets = new WP_Customize_Widgets($mgr); }
        $sec = new WP_Customize_Sidebar_Section($mgr, 'sidebar-widgets-sidebar-1', ['sidebar_id' => 'sidebar-1']);
        $sec_full = $sec->json();
        $sec_json = ['type' => $sec_full['type'], 'sidebarId' => $sec_full['sidebarId']];
        $sec_active_no = $sec->active_callback();
        $rp_sb = new ReflectionProperty($mgr->widgets, 'rendered_sidebars');
        $rp_sb->setAccessible(true);
        $rp_sb->setValue($mgr->widgets, ['sidebar-1' => true]);
        $sec_active_yes = $sec->active_callback();

        $mgr->add_setting('nav_menu_locations[primary]', ['default' => '42']);
        $loc = new WP_Customize_Nav_Menu_Location_Control($mgr, 'nav_menu_locations[primary]', [
            'location_id' => 'primary',
            'label' => 'Primary Menu',
            'description' => 'Choose a menu.',
            'choices' => ['0' => '— Select —', '42' => 'Main Nav'],
            'settings' => 'nav_menu_locations[primary]',
        ]);
        $loc->to_json();
        $loc_json = ['type' => $loc->json['type'], 'locationId' => $loc->json['locationId']];
        // Clear settings on $loc? Keep value via setting default by re-building without link attr:
        $loc->settings = [];
        // Render with selected value '42' via anonymous setting stub:
        $stub_val = '42';
        $stub_setting = new class($stub_val) {
            public $id = '';
            private $v;
            public function __construct(&$v) { $this->v = &$v; }
            public function value() { return $this->v; }
        };
        $loc->settings = ['default' => $stub_setting];
        ob_start(); $loc->render_content(); $loc_html_selected = trim(ob_get_clean());
        $stub_val = '0';
        ob_start(); $loc->render_content(); $loc_html_empty_val = trim(ob_get_clean());
        $loc->choices = [];
        ob_start(); $loc->render_content(); $loc_html_no_choices = ob_get_clean();

        $dep_calls = [];
        $cb_dep = static function ($fn, $rep, $ver) use (&$dep_calls) { $dep_calls[] = [$fn, $rep, $ver]; };
        add_filter('deprecated_file_trigger_error', '__return_false');
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-new-menu-control.php';
        add_action('deprecated_function_run', $cb_dep, 10, 3);
        try {
            $nmc = new WP_Customize_New_Menu_Control($mgr, 'new_menu_ctrl');
            ob_start(); $nmc->render_content(); $nmc_html = trim(ob_get_clean());
            $panel = new WP_Customize_Nav_Menus_Panel($mgr, 'nav_menus');
            $cols = $panel->wp_nav_menu_manage_columns();
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 10);
        }

        $sbec = new WP_Sidebar_Block_Editor_Control($mgr, 'sidebars_widgets[sidebar-1]');
        ob_start(); $sbec->render_content(); $sbec_html = ob_get_clean();

        $wac = new WP_Widget_Area_Customize_Control($mgr, 'sidebars_widgets[sidebar-1]', ['sidebar_id' => 'sidebar-1']);
        $wac->to_json();
        $wac_json = ['type' => $wac->json['type'], 'sidebar_id' => $wac->json['sidebar_id']];
        ob_start(); $wac->render_content(); $wac_html = trim(ob_get_clean());

        $wfc = new WP_Widget_Form_Customize_Control($mgr, 'widget_search[2]', [
            'widget_id' => 'search-2', 'widget_id_base' => 'search', 'sidebar_id' => 'sidebar-1',
            'width' => 250, 'height' => 200, 'is_wide' => false,
        ]);
        $wfc_json = [
            'type' => $wfc->type, 'widget_id' => $wfc->widget_id, 'widget_id_base' => $wfc->widget_id_base,
            'sidebar_id' => $wfc->sidebar_id, 'width' => $wfc->width, 'height' => $wfc->height, 'is_wide' => $wfc->is_wide,
        ];
        ob_start(); $wfc->render_content(); $wfc_html = ob_get_clean();
        $rp_rw = new ReflectionProperty($mgr->widgets, 'rendered_widgets');
        $rp_rw->setAccessible(true);
        $rp_rw->setValue($mgr->widgets, ['search-2' => true]);
        $wfc_active = $wfc->active_callback();

        $nm_ctl = new WP_Customize_Nav_Menu_Control($mgr, 'nav_menu[77]');
        $nm_ctl->setting = (object) ['term_id' => 77];
        $nm_full = $nm_ctl->json();
        $nav_menu_json = ['type' => $nm_full['type'], 'menu_id' => $nm_full['menu_id']];

        $nmi_ctl = new WP_Customize_Nav_Menu_Item_Control($mgr, 'nav_menu_item[99]');
        $nmi_ctl->setting = (object) ['post_id' => 99];
        $nmi_full = $nmi_ctl->json();
        $item_json = ['type' => $nmi_full['type'], 'menu_item_id' => $nmi_full['menu_item_id']];
        $cf_fired = 0;
        $cb_cf = static function () use (&$cf_fired) { $cf_fired++; };
        add_action('wp_nav_menu_item_custom_fields_customize_template', $cb_cf, 10, 0);
        ob_start(); $nmi_ctl->content_template(); ob_end_clean();
        remove_action('wp_nav_menu_item_custom_fields_customize_template', $cb_cf, 10);

        return [
            'sec_json' => $sec_json,
            'sec_active' => [$sec_active_yes, $sec_active_no],
            'loc_json' => $loc_json,
            'loc_html_selected' => $loc_html_selected,
            'loc_html_empty_val' => $loc_html_empty_val,
            'loc_html_no_choices' => $loc_html_no_choices,
            'nmc_type' => $nmc->type,
            'nmc_html' => $nmc_html,
            'cols' => $cols,
            'dep_calls' => $dep_calls,
            'sbec_type' => $sbec->type,
            'sbec_html' => $sbec_html,
            'wac_json' => $wac_json,
            'wac_html' => $wac_html,
            'wfc_json' => $wfc_json,
            'wfc_html' => $wfc_html,
            'wfc_active' => $wfc_active,
            'nav_menu_json' => $nav_menu_json,
            'item_json' => $item_json,
            'custom_fields_fired' => $cf_fired,
        ];
    }
    throw new RuntimeException('unknown customize_api op: ' . $op);
}
/** One _wp_batch_update_comment_type() / _wp_check_for_scheduled_update_comment_type() scenario (see comment_maintenance.rs). */
function wprs_comment_type_batch($sc) {
    global $wpdb;
    $lock = 'update_comment_type.lock';
    $hook = 'wp_update_comment_type_batch';
    $ids = [9101, 9102, 9103];
    $list = implode(',', $ids);
    $now = time();
    $saved_cron = get_option('cron');
    update_option('cron', ['version' => 2], true);
    $wpdb->query("UPDATE {$wpdb->comments} SET comment_type = 'comment' WHERE comment_ID IN ($list)");
    $empty = (int) ($sc['empty'] ?? 0);
    if ($empty > 0) {
        $some = implode(',', array_slice($ids, 0, min(3, $empty)));
        $wpdb->query("UPDATE {$wpdb->comments} SET comment_type = '' WHERE comment_ID IN ($some)");
    }
    clean_comment_cache($ids);
    delete_option($lock);
    delete_option('finished_updating_comment_type');
    if (isset($sc['lock'])) { update_option($lock, $sc['lock_value'] ?? $now - $sc['lock']); }
    if (!empty($sc['finished'])) { update_option('finished_updating_comment_type', true); }
    if (isset($sc['scheduled'])) { wp_schedule_single_event($now + $sc['scheduled'], $hook); }
    $size = $sc['size'] ?? null;
    if (null !== $size) { add_filter('wp_update_comment_type_batch_size', static fn() => $size, 10, 1); }
    if (($sc['fn'] ?? '') === 'check') { _wp_check_for_scheduled_update_comment_type(); } else { _wp_batch_update_comment_type(); }
    $out = [
        'lock' => false !== get_option($lock),
        'finished' => (bool) get_option('finished_updating_comment_type'),
        'types' => array_map(static fn($r) => $r->comment_type, $wpdb->get_results("SELECT comment_type FROM {$wpdb->comments} WHERE comment_ID IN ($list) ORDER BY comment_ID")),
    ];
    $next = wp_next_scheduled($hook);
    $out['next'] = $next ? intdiv(($next - time() + 3), 10) * 10 : null;
    $events = 0;
    foreach (_get_cron_array() as $cron) { if (isset($cron[$hook])) { $events++; } }
    $out['events'] = $events;
    if (null !== $size) { remove_all_filters('wp_update_comment_type_batch_size'); }
    delete_option($lock);
    delete_option('finished_updating_comment_type');
    update_option('cron', $saved_cron, true);
    return $out;
}
/** wp_list_comments( $args ) over a post's approved comments. */
function wprs_list_comments($list_args, $post_id) {
    return wp_list_comments($list_args, get_approved_comments($post_id));
}
$booted = $GLOBALS['wp'];
$site_parts = parse_url((string) get_option('siteurl'));
$site_host = ($site_parts['host'] ?? '') . (isset($site_parts['port']) ? ':' . $site_parts['port'] : '');
// WP-CLI installs priority-0 closures on site_url and home_url that force the
// scheme of its --url; pinned WordPress has none, so remove them.
remove_all_filters('site_url');
remove_all_filters('home_url');
add_filter('deprecated_argument_trigger_error', '__return_false');
add_filter('doing_it_wrong_trigger_error', '__return_false');
$out = [];
foreach ($items as $item) {
    $path = $item['path'];
    $parts = parse_url($path);
    $_GET = [];
    parse_str($parts['query'] ?? '', $_GET);
    $_POST = [];
    $_SERVER['REQUEST_METHOD'] = 'GET';
    $_SERVER['HTTP_HOST'] = $site_host;
    $_SERVER['REQUEST_URI'] = $path;
    $_SERVER['PHP_SELF'] = '/index.php';
    wp_cache_flush();
    wp_set_current_user(0);
    foreach (['comment_alt', 'comment_thread_alt', 'comment_depth', 'comment', 'post', 'authordata', 'page', 'pages', 'multipage', 'more', 'numpages', 'id', 'currentday', 'previousday', 'previousweekday', 'monthnum', 'year', 'm'] as $global) {
        unset($GLOBALS[$global]);
    }
    $GLOBALS['wp_the_query'] = new WP_Query();
    $GLOBALS['wp_query'] = $GLOBALS['wp_the_query'];
    $wp = new WP();
    $wp->public_query_vars = $booted->public_query_vars;
    $wp->private_query_vars = $booted->private_query_vars;
    $GLOBALS['wp'] = $wp;
    $wp->parse_request();
    $wp->query_posts();
    $wp->handle_404();
    $wp->register_globals();
    if (!empty($item['the_post']) && have_posts()) { the_post(); }
    if (!empty($item['comment'])) { $GLOBALS['comment'] = get_comment($item['comment']); }
    $rows = [];
    foreach ($item['ops'] as $op) {
        $fn = $op['fn'];
        if ('force_theme_support' === $fn) { $GLOBALS['_wp_theme_features'][$op['args'][0]] = true; $rows[] = ['ret' => null, 'out' => '']; continue; }
        $args_ = $op['args'] ?? [];
        mt_srand(7);
        ob_start();
        try {
            $ret = $fn(...$args_);
            if ($ret instanceof DateTimeInterface) { $ret = $ret->format('Y-m-d H:i:s P'); }
            $row = ['ret' => $ret];
        } catch (Throwable $e) {
            $row = ['error' => get_class($e)];
        }
        $row['out'] = ob_get_clean();
        $rows[] = $row;
    }
    $out[] = ['path' => $path, 'rows' => $rows];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PRESERVE_ZERO_FRACTION);
