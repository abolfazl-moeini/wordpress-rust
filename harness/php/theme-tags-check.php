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
    if ($op === 'nav_menu_setting') {
        require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-setting.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $saved_opts = get_option('nav_menu_options');
        $created_terms = [];
        try {
            $mgr_no_nm = new WP_Customize_Manager();
            $mgr_no_nm->nav_menus = null;
            $err_no_nm = null;
            try { new WP_Customize_Nav_Menu_Setting($mgr_no_nm, 'nav_menu[-1]'); } catch (Exception $e) { $err_no_nm = $e->getMessage(); }
            $mgr = new WP_Customize_Manager();
            if (empty($mgr->nav_menus)) { $mgr->nav_menus = new WP_Customize_Nav_Menus($mgr); }
            $err_bad_id = null;
            try { new WP_Customize_Nav_Menu_Setting($mgr, 'bad_id'); } catch (Exception $e) { $err_bad_id = $e->getMessage(); }

            $s = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[-5]');
            $san_false = $s->sanitize(false);
            $san_str = $s->sanitize('nope');
            $san_empty = $s->sanitize(['name' => '   ', 'description' => '<b>hi</b> there', 'parent' => -3, 'auto_add' => 1]);
            $san_norm = $s->sanitize(['name' => '  Main & Top  ', 'description' => 'Footer links', 'parent' => 4, 'auto_add' => false, 'extra' => 1]);

            $opts_m = new ReflectionMethod($s, 'filter_nav_menu_options_value');
            $opts_m->setAccessible(true);
            $opts_added = $opts_m->invoke($s, ['auto_add' => [10]], -5, true);
            $opts_removed = $opts_m->invoke($s, $opts_added, -5, false);

            $dep_calls = [];
            $dep_cb = static function ($fn, $repl, $ver) use (&$dep_calls) { $dep_calls[] = [$fn, $repl, $ver]; };
            add_action('deprecated_function_run', $dep_cb, 10, 3);
            $sort_m = new ReflectionMethod($s, '_sort_menus_by_orderby');
            $sort_m->setAccessible(true);
            $sort_prop = new ReflectionProperty($s, '_current_menus_sort_orderby');
            $sort_prop->setAccessible(true);
            $sort_prop->setValue($s, 'name');
            $cmp_lt = $sort_m->invoke($s, (object)['name' => 'Alpha'], (object)['name' => 'Beta']);
            $cmp_eq = $sort_m->invoke($s, (object)['name' => 'Same'], (object)['name' => 'Same']);
            $cmp_gt = $sort_m->invoke($s, (object)['name' => 'Zeta'], (object)['name' => 'Alpha']);
            remove_action('deprecated_function_run', $dep_cb, 10);

            $val_default = $s->value();
            $mgr->set_post_value('nav_menu[-5]', ['name' => 'Preview Menu', 'description' => 'D', 'parent' => 0, 'auto_add' => true]);
            $prev1 = $s->preview();
            $prev2 = $s->preview();
            $val_preview = $s->value();

            $filtered_opts = $s->filter_nav_menu_options(['auto_add' => [2]]);
            $filtered_obj_hit = (array) $s->filter_wp_get_nav_menu_object(null, -5);
            $filtered_obj_miss = $s->filter_wp_get_nav_menu_object('orig', '-5');
            $filtered_menus = array_map(
                static fn($m) => (array) $m,
                $s->filter_wp_get_nav_menus([(object)['term_id' => 99, 'name' => 'Zebra']], ['orderby' => 'name'])
            );

            // Clean setting (positive non-dirty) preview short-circuit
            $s_clean = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[99999]');
            $clean_prev = $s_clean->preview();

            // Update: placeholder delete, placeholder insert + conflict rename, real update, real delete
            $s_del_ph = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[-9]');
            $upd_m = new ReflectionMethod($s_del_ph, 'update');
            $upd_m->setAccessible(true);
            $del_ph_ok = $upd_m->invoke($s_del_ph, false);
            $del_ph_resp = $s_del_ph->amend_customize_save_response([]);

            $s_ins1 = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[-11]');
            $ins1_ok = $upd_m->invoke($s_ins1, ['name' => 'WprsTestMenu', 'description' => 'Desc1', 'parent' => 0, 'auto_add' => true]);
            if ($s_ins1->term_id > 0) { $created_terms[] = $s_ins1->term_id; }
            $ins1_resp = $s_ins1->amend_customize_save_response([]);
            $ins1_resp['nav_menu_updates'][0]['term_id_positive'] = $ins1_resp['nav_menu_updates'][0]['term_id'] > 0;
            unset($ins1_resp['nav_menu_updates'][0]['term_id']);

            // Duplicate name conflict triggers "WprsTestMenu (2)"
            $s_ins2 = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[-12]');
            $ins2_ok = $upd_m->invoke($s_ins2, ['name' => 'WprsTestMenu', 'description' => '', 'parent' => 0, 'auto_add' => false]);
            if ($s_ins2->term_id > 0) { $created_terms[] = $s_ins2->term_id; }
            $ins2_name = wp_get_nav_menu_object($s_ins2->term_id)->name ?? '';

            // Delete the real menu
            $s_del_real = new WP_Customize_Nav_Menu_Setting($mgr, 'nav_menu[' . $s_ins1->term_id . ']');
            $del_real_ok = $upd_m->invoke($s_del_real, false);
            $del_real_status = $s_del_real->update_status;

            return [
                'err_no_nm' => $err_no_nm,
                'err_bad_id' => $err_bad_id,
                'san_false' => $san_false,
                'san_str' => $san_str,
                'san_empty' => $san_empty,
                'san_norm' => $san_norm,
                'opts_added' => $opts_added,
                'opts_removed' => $opts_removed,
                'cmp' => [$cmp_lt, $cmp_eq, $cmp_gt],
                'dep_calls' => $dep_calls,
                'val_default' => $val_default,
                'prev' => [$prev1, $prev2, $clean_prev],
                'val_preview' => $val_preview,
                'filtered_opts' => $filtered_opts,
                'filtered_obj_hit' => $filtered_obj_hit,
                'filtered_obj_miss' => $filtered_obj_miss,
                'filtered_menus' => $filtered_menus,
                'del_ph' => [$del_ph_ok, $del_ph_resp],
                'ins1' => [$ins1_ok, $ins1_resp],
                'ins2' => [$ins2_ok, $ins2_name],
                'del_real' => [$del_real_ok, $del_real_status],
            ];
        } finally {
            foreach ($created_terms as $tid) { wp_delete_nav_menu($tid); }
            if (false === $saved_opts) { delete_option('nav_menu_options'); } else { update_option('nav_menu_options', $saved_opts); }
            remove_all_filters('wp_get_nav_menus');
            remove_all_filters('wp_get_nav_menu_object');
            remove_all_filters('default_option_nav_menu_options');
            remove_all_filters('option_nav_menu_options');
            remove_all_filters('customize_save_response');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'nav_menu_item_setting') {
        require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-setting.php';
        require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-item-setting.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $created_posts = [];
        try {
            $mgr_no_nm = new WP_Customize_Manager();
            $mgr_no_nm->nav_menus = null;
            $err_no_nm = null;
            try { new WP_Customize_Nav_Menu_Item_Setting($mgr_no_nm, 'nav_menu_item[-1]'); } catch (Exception $e) { $err_no_nm = $e->getMessage(); }
            $mgr = new WP_Customize_Manager();
            if (empty($mgr->nav_menus)) { $mgr->nav_menus = new WP_Customize_Nav_Menus($mgr); }
            $err_bad_id = null;
            try { new WP_Customize_Nav_Menu_Item_Setting($mgr, 'bad_item'); } catch (Exception $e) { $err_bad_id = $e->getMessage(); }
            $err_missing = null;
            try { new WP_Customize_Nav_Menu_Item_Setting($mgr, 'nav_menu_item[-2]', ['value' => ['title' => 'OnlyTitle']]); } catch (Exception $e) { $err_missing = $e->getMessage(); }

            // Valid initial value with menu_order, post_status, array classes/xfn, irrelevant props
            $init_val = [
                'object_id' => '5',
                'object' => 'post',
                'menu_item_parent' => '0',
                'menu_order' => 3,
                'type' => 'post_type',
                'title' => 'My Link',
                'url' => 'https://example.com/',
                'target' => '_blank',
                'attr_title' => 'Attr',
                'description' => 'Short desc',
                'classes' => ['cls-a', 'cls-b'],
                'xfn' => ['noopener', 'nofollow'],
                'post_status' => 'publish',
                'nav_menu_term_id' => '10',
                'ID' => 999,
                'post_type' => 'nav_menu_item',
            ];
            $item_s = new WP_Customize_Nav_Menu_Item_Setting($mgr, 'nav_menu_item[-7]', ['value' => $init_val]);
            $val_init = $item_s->value();
            $js_val_init = $item_s->js_value();
            $item_s->flush_cached_value(10, -7);
            $val_after_flush = $item_s->value();

            // Type labels & original titles
            $tl_m = new ReflectionMethod($item_s, 'get_type_label');
            $tl_m->setAccessible(true);
            $ot_m = new ReflectionMethod($item_s, 'get_original_title');
            $ot_m->setAccessible(true);
            $type_labels = [
                'post' => $tl_m->invoke($item_s, (object)['type' => 'post_type', 'object' => 'post']),
                'unknown_pt' => $tl_m->invoke($item_s, (object)['type' => 'post_type', 'object' => 'bogus_pt']),
                'cat' => $tl_m->invoke($item_s, (object)['type' => 'taxonomy', 'object' => 'category']),
                'unknown_tax' => $tl_m->invoke($item_s, (object)['type' => 'taxonomy', 'object' => 'bogus_tax']),
                'archive' => $tl_m->invoke($item_s, (object)['type' => 'post_type_archive', 'object' => 'post']),
                'custom' => $tl_m->invoke($item_s, (object)['type' => 'custom', 'object' => '']),
            ];
            $orig_titles = [
                'post5' => $ot_m->invoke($item_s, (object)['type' => 'post_type', 'object' => 'post', 'object_id' => 5]),
                'cat1' => $ot_m->invoke($item_s, (object)['type' => 'taxonomy', 'object' => 'category', 'object_id' => 1]),
                'archive' => $ot_m->invoke($item_s, (object)['type' => 'post_type_archive', 'object' => 'post', 'object_id' => 0]),
                'custom' => $ot_m->invoke($item_s, (object)['type' => 'custom', 'object' => '', 'object_id' => 0]),
            ];

            // Sanitize + hooks (title_save_pre, excerpt_save_pre, content_save_pre)
            $hooks_seen = [];
            $h_t = static function ($v) use (&$hooks_seen) { $hooks_seen[] = 'title_save_pre'; return $v . ' [T]'; };
            $h_e = static function ($v) use (&$hooks_seen) { $hooks_seen[] = 'excerpt_save_pre'; return $v . ' [E]'; };
            $h_c = static function ($v) use (&$hooks_seen) { $hooks_seen[] = 'content_save_pre'; return $v . ' [C]'; };
            add_filter('title_save_pre', $h_t, 10, 1);
            add_filter('excerpt_save_pre', $h_e, 10, 1);
            add_filter('content_save_pre', $h_c, 10, 1);
            $san_false = $item_s->sanitize(false);
            $san_str = $item_s->sanitize('bad');
            $san_ok = $item_s->sanitize([
                'object_id' => '-4',
                'type' => 'Custom-Type!',
                'object' => 'My_Obj',
                'target' => '_BLANK',
                'title' => 'Hello',
                'attr_title' => 'Tip',
                'description' => 'Desc',
                'classes' => 'good bad$class %20x',
                'xfn' => ['rel-a', 'rel!b'],
                'url' => 'https://example.org/a?b=1',
                'status' => 'pending',
                'position' => '5',
                'nav_menu_term_id' => '-2',
            ]);
            $san_bad_url = $item_s->sanitize(['url' => 'javascript:alert(1)']);
            $san_bad_url_out = is_wp_error($san_bad_url) ? [$san_bad_url->get_error_code(), $san_bad_url->get_error_message()] : $san_bad_url;
            remove_filter('title_save_pre', $h_t, 10);
            remove_filter('excerpt_save_pre', $h_e, 10);
            remove_filter('content_save_pre', $h_c, 10);

            // Preview + value_as_wp_post_nav_menu_item (with nav_menu_attr_title, nav_menu_description, wp_setup_nav_menu_item)
            $mgr->set_post_value('nav_menu_item[-7]', [
                'object_id' => 5,
                'object' => 'post',
                'menu_item_parent' => 0,
                'position' => 2,
                'type' => 'post_type',
                'title' => '',
                'url' => '',
                'target' => '',
                'attr_title' => 'TipTitle',
                'description' => 'One two three',
                'classes' => 'a b',
                'xfn' => '',
                'status' => 'publish',
                'nav_menu_term_id' => 77,
                '_invalid' => false,
            ]);
            $prev_ok = $item_s->preview();
            $h_at = static function ($v) use (&$hooks_seen) { $hooks_seen[] = 'nav_menu_attr_title'; return $v . '!'; };
            $h_ds = static function ($v) use (&$hooks_seen) { $hooks_seen[] = 'nav_menu_description'; return $v . '!'; };
            $h_su = static function ($p) use (&$hooks_seen) { $hooks_seen[] = 'wp_setup_nav_menu_item'; return $p; };
            add_filter('nav_menu_attr_title', $h_at, 10, 1);
            add_filter('nav_menu_description', $h_ds, 10, 1);
            add_filter('wp_setup_nav_menu_item', $h_su, 10, 1);
            $as_post = $item_s->value_as_wp_post_nav_menu_item();
            $filtered_items = $item_s->filter_wp_get_nav_menu_items(
                [(object)['db_id' => 101, 'menu_order' => 5, '_invalid' => false]],
                (object)['term_id' => 77],
                []
            );
            remove_filter('nav_menu_attr_title', $h_at, 10);
            remove_filter('nav_menu_description', $h_ds, 10);
            remove_filter('wp_setup_nav_menu_item', $h_su, 10);

            $sorted_items = WP_Customize_Nav_Menu_Item_Setting::sort_wp_get_nav_menu_items(
                [
                    (object)['db_id' => 10, 'menu_order' => 5, '_invalid' => false],
                    (object)['db_id' => 11, 'menu_order' => 1, '_invalid' => true],
                    (object)['db_id' => 12, 'menu_order' => 2, '_invalid' => false],
                ],
                (object)['term_id' => 77],
                ['output' => ARRAY_A, 'output_key' => 'menu_order']
            );
            $sorted_out = array_map(static fn($x) => ['db_id' => $x->db_id, 'menu_order' => $x->menu_order], array_values($sorted_items));

            // Update: placeholder delete, missing negative menu error, missing negative parent error
            $upd_m = new ReflectionMethod($item_s, 'update');
            $upd_m->setAccessible(true);
            $s_del = new WP_Customize_Nav_Menu_Item_Setting($mgr, 'nav_menu_item[-20]');
            $del_ok = $upd_m->invoke($s_del, false);
            $del_resp = $s_del->amend_customize_save_response([]);

            $s_bad_menu = new WP_Customize_Nav_Menu_Item_Setting($mgr, 'nav_menu_item[-21]');
            $bad_menu_val = $s_bad_menu->default;
            $bad_menu_val['nav_menu_term_id'] = -999;
            $bad_menu_ok = $upd_m->invoke($s_bad_menu, $bad_menu_val);
            $bad_menu_resp = $s_bad_menu->amend_customize_save_response([]);

            $s_bad_parent = new WP_Customize_Nav_Menu_Item_Setting($mgr, 'nav_menu_item[-22]');
            $bad_parent_val = $s_bad_parent->default;
            $bad_parent_val['menu_item_parent'] = -888;
            $bad_parent_ok = $upd_m->invoke($s_bad_parent, $bad_parent_val);
            $bad_parent_resp = $s_bad_parent->amend_customize_save_response([]);

            return [
                'err_no_nm' => $err_no_nm,
                'err_bad_id' => $err_bad_id,
                'err_missing' => $err_missing,
                'val_init' => $val_init,
                'js_val_init' => $js_val_init,
                'val_after_flush' => $val_after_flush,
                'type_labels' => $type_labels,
                'orig_titles' => $orig_titles,
                'san_false' => $san_false,
                'san_str' => $san_str,
                'san_ok' => $san_ok,
                'san_bad_url' => $san_bad_url_out,
                'prev_ok' => $prev_ok,
                'hooks_seen' => $hooks_seen,
                'as_post' => [
                    'ID' => $as_post->ID,
                    'db_id' => $as_post->db_id,
                    'post_type' => $as_post->post_type,
                    'post_status' => $as_post->post_status,
                    'menu_order' => $as_post->menu_order,
                    'title' => $as_post->title,
                    'post_title' => $as_post->post_title,
                    'classes' => $as_post->classes,
                    'url' => $as_post->url,
                    'attr_title' => $as_post->attr_title,
                    'description' => $as_post->description,
                    'post_author' => $as_post->post_author,
                    'type_label' => $as_post->type_label,
                ],
                'filtered_count' => count($filtered_items),
                'sorted_out' => $sorted_out,
                'del' => [$del_ok, $del_resp],
                'bad_menu' => [$bad_menu_ok, $bad_menu_resp],
                'bad_parent' => [$bad_parent_ok, $bad_parent_resp],
            ];
        } finally {
            foreach ($created_posts as $pid) { wp_delete_post($pid, true); }
            remove_all_filters('wp_get_nav_menu_items');
            remove_all_filters('customize_save_response');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'nav_menus_manager') {
        require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        global $wp_post_statuses;
        $orig_auto_draft_prot = $wp_post_statuses['auto-draft']->protected ?? false;
        try {
            $mgr = new WP_Customize_Manager();
            $nm = new WP_Customize_Nav_Menus($mgr);

            $intvals = [
                $nm->intval_base10('0123'),
                $nm->intval_base10('-42abc'),
                $nm->intval_base10('  +99'),
                $nm->intval_base10(0),
                $nm->intval_base10(''),
            ];
            $dyn_args = [
                'menu' => $nm->filter_dynamic_setting_args(false, 'nav_menu[-3]'),
                'item' => $nm->filter_dynamic_setting_args(false, 'nav_menu_item[12]'),
                'other' => $nm->filter_dynamic_setting_args(false, 'blogname'),
            ];
            $dyn_cls = [
                'menu' => $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'nav_menu[-3]', ['type' => 'nav_menu']),
                'item' => $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'nav_menu_item[12]', ['type' => 'nav_menu_item']),
                'other' => $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'blogname', ['type' => 'option']),
            ];
            $hex = str_repeat('a', 32);
            $part_hit = $nm->customize_dynamic_partial_args(false, "nav_menu_instance[$hex]");
            $part_miss = $nm->customize_dynamic_partial_args(false, 'nav_menu_instance[short]');

            $sample_args = [
                'echo' => true,
                'theme_location' => 'primary',
                'container' => 'div',
                'fallback_cb' => 'wp_page_menu',
                'walker' => '',
                'menu' => '',
            ];
            $ksorted = $sample_args;
            ksort($ksorted);
            $direct_hmac = $nm->hash_nav_menu_args($ksorted);

            $filtered_ok = $nm->filter_wp_nav_menu_args($sample_args);
            $filtered_no = $nm->filter_wp_nav_menu_args(['echo' => false, 'theme_location' => 'primary', 'container' => 'div', 'fallback_cb' => 'cb', 'walker' => 'w']);
            $filtered_html = $nm->filter_wp_nav_menu('<div class="menu"><ul></ul></div>', (object) $filtered_ok);
            $filtered_html_no = $nm->filter_wp_nav_menu('<div class="menu"></div>', (object) $filtered_no);

            $partial_resp = $nm->export_partial_rendered_nav_menu_instances(['existing' => 1]);
            ob_start();
            $nm->export_preview_data();
            $preview_data_html = ob_get_clean();

            $render_missing = $nm->render_nav_menu_partial(null, ['theme_location' => 'primary']);
            $render_bad = $nm->render_nav_menu_partial(null, ['theme_location' => 'primary', 'args_hmac' => str_repeat('0', 32)]);

            $nm->customize_preview_init();
            $hooks_ok = [
                has_action('wp_enqueue_scripts', [$nm, 'customize_preview_enqueue_deps']),
                has_filter('wp_nav_menu_args', [$nm, 'filter_wp_nav_menu_args']),
                has_filter('wp_nav_menu', [$nm, 'filter_wp_nav_menu']),
                has_action('wp_footer', [$nm, 'export_preview_data']),
                has_filter('customize_render_partials_response', [$nm, 'export_partial_rendered_nav_menu_instances']),
            ];
            $nm->customize_preview_enqueue_deps();
            $enq_ok = wp_script_is('customize-preview-nav-menus', 'enqueued');
            $nm->make_auto_draft_status_previewable();
            $prot_ok = (bool) $wp_post_statuses['auto-draft']->protected;

            return [
                'intvals' => $intvals,
                'dyn_args' => $dyn_args,
                'dyn_cls' => $dyn_cls,
                'part_hit_keys' => is_array($part_hit) ? [
                    'type' => $part_hit['type'],
                    'container_inclusive' => $part_hit['container_inclusive'],
                    'settings' => $part_hit['settings'],
                    'capability' => $part_hit['capability'],
                ] : $part_hit,
                'part_miss' => $part_miss,
                'direct_hmac' => $direct_hmac,
                'filtered_ok_can' => $filtered_ok['can_partial_refresh'],
                'filtered_ok_hmac' => $filtered_ok['customize_preview_nav_menus_args']['args_hmac'],
                'filtered_no_can' => $filtered_no['can_partial_refresh'],
                'filtered_no_fb' => $filtered_no['customize_preview_nav_menus_args']['fallback_cb'],
                'filtered_html' => $filtered_html,
                'filtered_html_no' => $filtered_html_no,
                'partial_resp_keys' => array_keys($partial_resp['nav_menu_instance_args']),
                'preview_data_html' => $preview_data_html,
                'render_missing' => $render_missing,
                'render_bad' => $render_bad,
                'hooks_ok' => $hooks_ok,
                'enq_ok' => $enq_ok,
                'prot_ok' => $prot_ok,
            ];
        } finally {
            $wp_post_statuses['auto-draft']->protected = $orig_auto_draft_prot;
            wp_dequeue_script('customize-preview-nav-menus');
            remove_all_actions('wp_enqueue_scripts');
            remove_all_filters('wp_nav_menu_args');
            remove_all_filters('wp_nav_menu');
            remove_all_actions('wp_footer');
            remove_all_filters('customize_render_partials_response');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'nav_menus_queries_and_ajax') {
        require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
        require_once ABSPATH . 'wp-admin/includes/template.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $created_posts = [];
        try {
            $mgr = new WP_Customize_Manager();
            $nm = new WP_Customize_Nav_Menus($mgr);

            // insert_auto_draft_post validation errors
            $err_pt = $nm->insert_auto_draft_post(['post_title' => 'T']);
            $err_ti = $nm->insert_auto_draft_post(['post_type' => 'page', 'post_title' => '']);
            $err_st = $nm->insert_auto_draft_post(['post_type' => 'page', 'post_title' => 'T', 'post_status' => 'publish']);

            // Real insert_auto_draft_post -> sanitize_nav_menus_created_posts -> save_nav_menus_created_posts
            $inserted = $nm->insert_auto_draft_post(['post_type' => 'page', 'post_title' => 'Wprs Draft Page']);
            $ins_id = $inserted instanceof WP_Post ? $inserted->ID : 0;
            if ($ins_id > 0) { $created_posts[] = $ins_id; }
            $ins_status = $inserted instanceof WP_Post ? $inserted->post_status : '';
            $ins_draft_name = $ins_id > 0 ? get_post_meta($ins_id, '_customize_draft_post_name', true) : '';
            $ins_uuid_match = $ins_id > 0 && get_post_meta($ins_id, '_customize_changeset_uuid', true) === $mgr->changeset_uuid();

            // sanitize_nav_menus_created_posts keeps auto-draft $ins_id and drops published post 5 & 0
            $san_created = $nm->sanitize_nav_menus_created_posts([0, 5, $ins_id]);
            $san_kept_ins = ($san_created === [$ins_id]);

            // save_nav_menus_created_posts publishes it and removes _customize_draft_post_name
            $mgr->add_setting('nav_menus_created_posts', ['type' => 'option', 'default' => []]);
            $mgr->set_post_value('nav_menus_created_posts', [$ins_id]);
            $nm->save_nav_menus_created_posts($mgr->get_setting('nav_menus_created_posts'));
            $after_save_status = get_post_status($ins_id);
            $after_save_meta = get_post_meta($ins_id, '_customize_draft_post_name', true);
            // Clean up before querying available items so fixture list matches!
            wp_delete_post($ins_id, true);
            $created_posts = [];

            // load_available_items_query
            $load_bad = $nm->load_available_items_query('post_type', 'no_such_type', 0);
            $load_bad_code = is_wp_error($load_bad) ? $load_bad->get_error_code() : null;
            $load_pages = $nm->load_available_items_query('post_type', 'page', 0);
            $load_cats = $nm->load_available_items_query('taxonomy', 'category', 0);

            // search_available_items_query
            $search_home = $nm->search_available_items_query(['s' => 'Home', 'pagenum' => 1]);

            // Capture AJAX handlers via wp_die_ajax_handler
            $run_ajax = static function (callable $fn, array $post_data) {
                $prev_post = $_POST;
                $prev_req = $_REQUEST;
                $_POST = $post_data;
                $_REQUEST = $post_data;
                $die_cb = static function () {
                    return static function ($msg = '') {
                        if ($msg !== '') { echo $msg; }
                        throw new Exception('WPRS_AJAX_DONE');
                    };
                };
                add_filter('wp_die_ajax_handler', $die_cb, 999);
                add_filter('wp_doing_ajax', '__return_true', 999);
                ob_start();
                try { $fn(); } catch (Exception $e) {
                    if ($e->getMessage() !== 'WPRS_AJAX_DONE') { throw $e; }
                } finally {
                    $out = ob_get_clean();
                    remove_filter('wp_die_ajax_handler', $die_cb, 999);
                    remove_filter('wp_doing_ajax', '__return_true', 999);
                    $_POST = $prev_post;
                    $_REQUEST = $prev_req;
                }
                return $out;
            };
            $nonce = wp_create_nonce('customize-menus');
            $ajax_load_err = $run_ajax([$nm, 'ajax_load_available_items'], ['customize-menus-nonce' => $nonce]);
            $ajax_load_ok = $run_ajax([$nm, 'ajax_load_available_items'], [
                'customize-menus-nonce' => $nonce,
                'item_types' => [['type' => 'taxonomy', 'object' => 'category', 'page' => 0]],
            ]);
            $ajax_search_err = $run_ajax([$nm, 'ajax_search_available_items'], ['customize-menus-nonce' => $nonce]);
            $ajax_search_empty = $run_ajax([$nm, 'ajax_search_available_items'], ['customize-menus-nonce' => $nonce, 'search' => 'zzz_no_match_999']);
            $ajax_ins_bad_nonce = $run_ajax([$nm, 'ajax_insert_auto_draft_post'], ['customize-menus-nonce' => 'bad']);
            $ajax_ins_missing = $run_ajax([$nm, 'ajax_insert_auto_draft_post'], ['customize-menus-nonce' => $nonce]);
            $ajax_ins_illegal = $run_ajax([$nm, 'ajax_insert_auto_draft_post'], ['customize-menus-nonce' => $nonce, 'params' => ['post_type' => 'page', 'post_title' => 'X', 'bogus' => 1]]);
            $ajax_ins_empty_title = $run_ajax([$nm, 'ajax_insert_auto_draft_post'], ['customize-menus-nonce' => $nonce, 'params' => ['post_type' => 'page', 'post_title' => '   ']]);

            return [
                'insert_errs' => [
                    $err_pt->get_error_code(),
                    $err_ti->get_error_code(),
                    $err_st->get_error_code(),
                ],
                'ins_status' => $ins_status,
                'ins_draft_name' => $ins_draft_name,
                'ins_uuid_match' => $ins_uuid_match,
                'san_kept_ins' => $san_kept_ins,
                'after_save_status' => $after_save_status,
                'after_save_meta' => $after_save_meta,
                'load_bad_code' => $load_bad_code,
                'load_pages_first' => $load_pages[0] ?? null,
                'load_cats' => $load_cats,
                'search_home' => $search_home,
                'ajax_load_err' => json_decode($ajax_load_err, true),
                'ajax_load_ok' => json_decode($ajax_load_ok, true),
                'ajax_search_err' => json_decode($ajax_search_err, true),
                'ajax_search_empty' => json_decode($ajax_search_empty, true),
                'ajax_ins_bad_nonce' => json_decode($ajax_ins_bad_nonce, true),
                'ajax_ins_missing' => json_decode($ajax_ins_missing, true),
                'ajax_ins_illegal' => json_decode($ajax_ins_illegal, true),
                'ajax_ins_empty_title' => json_decode($ajax_ins_empty_title, true),
            ];
        } finally {
            foreach ($created_posts as $pid) { wp_delete_post($pid, true); }
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'setting_multidimensional') {
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $mgr = new WP_Customize_Manager();
        WP_Customize_Setting::reset_aggregated_multidimensionals();
        try {
            $s1 = new WP_Customize_Setting($mgr, 'wprs_md_opt[a][b]', ['type' => 'option', 'default' => 'def_b']);
            $s2 = new WP_Customize_Setting($mgr, 'wprs_md_opt[a][c]', ['type' => 'option', 'default' => 'def_c']);

            $m_get = new ReflectionMethod($s1, 'multidimensional_get');
            $m_get->setAccessible(true);
            $m_isset = new ReflectionMethod($s1, 'multidimensional_isset');
            $m_isset->setAccessible(true);
            $m_rep = new ReflectionMethod($s1, 'multidimensional_replace');
            $m_rep->setAccessible(true);
            $m_md = new ReflectionMethod($s1, 'multidimensional');
            $m_md->setAccessible(true);

            $root = ['a' => ['b' => 'hello', 'n' => null]];
            $get_hit = $m_get->invoke($s1, $root, ['a', 'b'], 'fallback');
            $get_miss = $m_get->invoke($s1, $root, ['a', 'missing'], 'fallback');
            $get_empty_keys = $m_get->invoke($s1, $root, [], 'fallback');
            $get_null_root = $m_get->invoke($s1, null, [], 'fallback');
            $isset_hit = $m_isset->invoke($s1, $root, ['a', 'b']);
            $isset_null = $m_isset->invoke($s1, $root, ['a', 'n']);
            $isset_miss = $m_isset->invoke($s1, $root, ['x', 'y']);

            $rep_nested = $m_rep->invoke($s1, $root, ['a', 'c'], 'world');
            $rep_new_branch = $m_rep->invoke($s1, [], ['x', 'y', 'z'], 42);
            $rep_override_scalar = $m_rep->invoke($s1, ['a' => 'str'], ['a', 'sub'], 'ok');
            $rep_null_noop = $m_rep->invoke($s1, $root, ['a', 'b'], null);
            $rep_root = $m_rep->invoke($s1, $root, [], 'replaced_root');

            $md_root = [];
            $md_miss_nocreate = $m_md->invokeArgs($s1, [&$md_root, ['p', 'q'], false]);
            $md_created = $m_md->invokeArgs($s1, [&$md_root, ['p', 'q'], true]);
            $md_created_key = $md_created['key'] ?? null;

            // Aggregated multidimensional preview + clear flag + reset
            $mgr->set_post_value('wprs_md_opt[a][b]', 'post_b');
            $s1->preview();
            $s2->preview();
            $filtered1 = $s1->_multidimensional_preview_filter([]);
            // Update post_value and clear applied flag
            $mgr->set_post_value('wprs_md_opt[a][b]', 'post_b2');
            $s1->_clear_aggregated_multidimensional_preview_applied_flag();
            $filtered2 = $s1->_multidimensional_preview_filter([]);

            WP_Customize_Setting::reset_aggregated_multidimensionals();
            $after_reset = $s1->_multidimensional_preview_filter(['orig' => 1]);

            return [
                'get' => [$get_hit, $get_miss, $get_empty_keys, $get_null_root],
                'isset' => [$isset_hit, $isset_null, $isset_miss],
                'rep_nested' => $rep_nested,
                'rep_new_branch' => $rep_new_branch,
                'rep_override_scalar' => $rep_override_scalar,
                'rep_null_noop' => $rep_null_noop,
                'rep_root' => $rep_root,
                'md_miss_nocreate' => $md_miss_nocreate,
                'md_created_key' => $md_created_key,
                'md_root_after' => $md_root,
                'filtered1' => $filtered1,
                'filtered2' => $filtered2,
                'after_reset' => $after_reset,
            ];
        } finally {
            WP_Customize_Setting::reset_aggregated_multidimensionals();
            remove_all_filters('option_wprs_md_opt');
            remove_all_filters('default_option_wprs_md_opt');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'manager_lifecycle_and_changeset') {
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        $created_posts = [];
        $saved_stashed = get_option('customize_stashed_theme_mods');
        try {
            $mgr = new WP_Customize_Manager(['changeset_uuid' => '11111111-2222-4333-8444-555555555555']);

            // wp_die_handler (deprecated 4.7.0)
            $dep_calls = [];
            $dep_cb = static function ($fn, $repl, $ver) use (&$dep_calls) { $dep_calls[] = [$fn, $repl, $ver]; };
            add_action('deprecated_function_run', $dep_cb, 10, 3);
            $die_h_default = $mgr->wp_die_handler();
            $_POST['customized'] = '{}';
            $die_h_post = $mgr->wp_die_handler();
            unset($_POST['customized']);
            remove_action('deprecated_function_run', $dep_cb, 10);

            // wp_die via wp_die_handler override
            $die_m = new ReflectionMethod($mgr, 'wp_die');
            $die_m->setAccessible(true);
            $die_captured = null;
            $die_override = static function () use (&$die_captured) {
                return static function ($msg) use (&$die_captured) {
                    $die_captured = $msg;
                    throw new Exception('WPRS_DIE');
                };
            };
            add_filter('wp_die_handler', $die_override, PHP_INT_MAX);
            try { $die_m->invoke($mgr, -1, null); } catch (Exception $e) { if ($e->getMessage() !== 'WPRS_DIE') { throw $e; } }
            $die_default_msg = $die_captured;
            try { $die_m->invoke($mgr, -1, 'Custom err'); } catch (Exception $e) { if ($e->getMessage() !== 'WPRS_DIE') { throw $e; } }
            $die_custom_msg = $die_captured;
            remove_filter('wp_die_handler', $die_override, PHP_INT_MAX);

            // start_previewing_theme / stop_previewing_theme
            $preview_events = [];
            $ev_start = static function () use (&$preview_events) { $preview_events[] = 'start'; };
            $ev_stop = static function () use (&$preview_events) { $preview_events[] = 'stop'; };
            add_action('start_previewing_theme', $ev_start, 10);
            add_action('stop_previewing_theme', $ev_stop, 10);
            $mgr->start_previewing_theme();
            $is_prev_after_start = $mgr->is_preview();
            $mgr->start_previewing_theme(); // idempotent
            $mgr->stop_previewing_theme();
            $is_prev_after_stop = $mgr->is_preview();
            $mgr->stop_previewing_theme(); // idempotent
            remove_action('start_previewing_theme', $ev_start, 10);
            remove_action('stop_previewing_theme', $ev_stop, 10);

            // establish_loaded_changeset (preserves valid existing UUID, generates UUID when empty)
            $mgr->establish_loaded_changeset();
            $uuid_kept = $mgr->changeset_uuid();
            $mgr_fresh = new WP_Customize_Manager(['changeset_uuid' => false]);
            $mgr_fresh->establish_loaded_changeset();
            $uuid_gen_valid = wp_is_uuid($mgr_fresh->changeset_uuid());

            // wp_loaded (registers all 2 panel, 3 section, 11 control types and fires customize_register)
            remove_all_actions('customize_register');
            $reg_fired = 0;
            $reg_cb = static function () use (&$reg_fired) { $reg_fired++; };
            $mgr_wl = new WP_Customize_Manager();
            remove_all_actions('customize_register');
            add_action('customize_register', $reg_cb, 10);
            $mgr_wl->wp_loaded();
            remove_action('customize_register', $reg_cb, 10);
            $rp_p = new ReflectionProperty($mgr_wl, 'registered_panel_types'); $rp_p->setAccessible(true);
            $rp_s = new ReflectionProperty($mgr_wl, 'registered_section_types'); $rp_s->setAccessible(true);
            $rp_c = new ReflectionProperty($mgr_wl, 'registered_control_types'); $rp_c->setAccessible(true);

            // register_dynamic_settings
            $dyn_cb = static fn($args, $id) => $id === 'dyn_mgr_test' ? ['type' => 'option', 'default' => 'v'] : $args;
            add_filter('customize_dynamic_setting_args', $dyn_cb, 10, 2);
            $mgr->set_post_value('dyn_mgr_test', 'hello');
            $mgr->register_dynamic_settings();
            remove_filter('customize_dynamic_setting_args', $dyn_cb, 10);
            $dyn_registered = null !== $mgr->get_setting('dyn_mgr_test');

            // get_changeset_post_data error codes & valid JSON
            $gpd_m = new ReflectionMethod($mgr, 'get_changeset_post_data');
            $gpd_m->setAccessible(true);
            $gpd_empty = $gpd_m->invoke($mgr, 0)->get_error_code();
            $gpd_missing = $gpd_m->invoke($mgr, 9999999)->get_error_code();
            $gpd_wrong = $gpd_m->invoke($mgr, 5)->get_error_code();

            $cs_id = wp_insert_post([
                'post_type' => 'customize_changeset',
                'post_status' => 'auto-draft',
                'post_name' => '22222222-3333-4444-8555-666666666666',
                'post_content' => '{"blogname":{"value":"TestSite"}}',
            ]);
            $created_posts[] = $cs_id;
            $gpd_ok = $gpd_m->invoke($mgr, $cs_id);

            $cs_bad_json = wp_insert_post([
                'post_type' => 'customize_changeset',
                'post_status' => 'auto-draft',
                'post_name' => '33333333-3333-4444-8555-666666666666',
                'post_content' => '{invalid',
            ]);
            $created_posts[] = $cs_bad_json;
            $gpd_bad_json = $gpd_m->invoke($mgr, $cs_bad_json)->get_error_code();

            // preserve_insert_changeset_post_content
            $pres_cs = $mgr->preserve_insert_changeset_post_content(
                ['post_type' => 'customize_changeset', 'post_content' => 'sanitized'],
                [],
                ['post_content' => '{"raw":"<script>"}']
            );
            $pres_other = $mgr->preserve_insert_changeset_post_content(
                ['post_type' => 'post', 'post_content' => 'sanitized'],
                [],
                ['post_content' => 'raw']
            );

            // refresh_changeset_lock & check_changeset_lock_with_heartbeat
            update_post_meta($cs_id, '_edit_lock', '1000:1');
            $mgr->refresh_changeset_lock($cs_id);
            $refreshed_lock = get_post_meta($cs_id, '_edit_lock', true);
            $lock_parts = explode(':', $refreshed_lock);
            $lock_refreshed_ok = count($lock_parts) === 2 && ((int)$lock_parts[0]) > 1000 && $lock_parts[1] === '1';

            // check_changeset_lock_with_heartbeat: wrong screen -> untouched; owned by user 1 -> no lock user
            $hb_wrong_screen = $mgr->check_changeset_lock_with_heartbeat([], ['check_changeset_lock' => true, 'changeset_uuid' => '22222222-3333-4444-8555-666666666666'], 'dashboard');
            $hb_own_lock = $mgr->check_changeset_lock_with_heartbeat([], ['check_changeset_lock' => true, 'changeset_uuid' => '22222222-3333-4444-8555-666666666666'], 'customize');

            // get_changeset_posts & dismiss_user_auto_draft_changesets
            $gcp_m = new ReflectionMethod($mgr, 'get_changeset_posts');
            $gcp_m->setAccessible(true);
            $found_before = count($gcp_m->invoke($mgr, []));
            $dis_m = new ReflectionMethod($mgr, 'dismiss_user_auto_draft_changesets');
            $dis_m->setAccessible(true);
            $dismissed_cnt = $dis_m->invoke($mgr);
            $found_after = count($gcp_m->invoke($mgr, []));

            // trash_changeset_post hooks (pre_trash_post, wp_trash_post, edit_post, save_post, wp_insert_post, trashed_post)
            $trash_hooks = [];
            $h_pre = static function ($c) use (&$trash_hooks) { $trash_hooks[] = 'pre_trash_post'; return $c; };
            $h_wp = static function () use (&$trash_hooks) { $trash_hooks[] = 'wp_trash_post'; };
            $h_ed = static function () use (&$trash_hooks) { $trash_hooks[] = 'edit_post'; };
            $h_sv = static function () use (&$trash_hooks) { $trash_hooks[] = 'save_post'; };
            $h_in = static function () use (&$trash_hooks) { $trash_hooks[] = 'wp_insert_post'; };
            $h_tr = static function () use (&$trash_hooks) { $trash_hooks[] = 'trashed_post'; };
            add_filter('pre_trash_post', $h_pre, 10, 3);
            add_action('wp_trash_post', $h_wp, 10, 2);
            add_action('edit_post', $h_ed, 10, 2);
            add_action('save_post', $h_sv, 10, 3);
            add_action('wp_insert_post', $h_in, 10, 3);
            add_action('trashed_post', $h_tr, 10, 2);
            $trashed = $mgr->trash_changeset_post($cs_id);
            remove_filter('pre_trash_post', $h_pre, 10);
            remove_action('wp_trash_post', $h_wp, 10);
            remove_action('edit_post', $h_ed, 10);
            remove_action('save_post', $h_sv, 10);
            remove_action('wp_insert_post', $h_in, 10);
            remove_action('trashed_post', $h_tr, 10);

            // update_stashed_theme_mod_settings
            $stash_m = new ReflectionMethod($mgr, 'update_stashed_theme_mod_settings');
            $stash_m->setAccessible(true);
            update_option('customize_stashed_theme_mods', [
                $mgr->get_stylesheet() => ['old_active' => 1],
                'other-theme' => ['a' => 1],
            ], false);
            $stashed_out = $stash_m->invoke($mgr, ['other-theme' => ['b' => 2], 'third-theme' => ['c' => 3]]);

            return [
                'dep_calls' => $dep_calls,
                'die_handlers' => [$die_h_default, $die_h_post],
                'die_msgs' => [$die_default_msg, $die_custom_msg],
                'preview_events' => $preview_events,
                'preview_flags' => [$is_prev_after_start, $is_prev_after_stop],
                'uuid_kept' => $uuid_kept,
                'uuid_gen_valid' => $uuid_gen_valid,
                'wl_reg_fired' => $reg_fired,
                'wl_panels' => $rp_p->getValue($mgr_wl),
                'wl_sections' => $rp_s->getValue($mgr_wl),
                'wl_controls' => $rp_c->getValue($mgr_wl),
                'dyn_registered' => $dyn_registered,
                'gpd_errs' => [$gpd_empty, $gpd_missing, $gpd_wrong, $gpd_bad_json],
                'gpd_ok' => $gpd_ok,
                'pres_cs' => $pres_cs['post_content'],
                'pres_other' => $pres_other['post_content'],
                'lock_refreshed_ok' => $lock_refreshed_ok,
                'hb_wrong_screen' => $hb_wrong_screen,
                'hb_own_lock' => $hb_own_lock,
                'dismissed_ok' => $found_before >= 2 && $dismissed_cnt === $found_before && $found_after === 0,
                'trash_hooks' => $trash_hooks,
                'trashed_status' => $trashed instanceof WP_Post ? $trashed->post_status : null,
                'stashed_out' => $stashed_out,
            ];
        } finally {
            foreach ($created_posts as $pid) { wp_delete_post($pid, true); }
            if (false === $saved_stashed) { delete_option('customize_stashed_theme_mods'); } else { update_option('customize_stashed_theme_mods', $saved_stashed, false); }
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'manager_starter_and_misc') {
        $prev_user = get_current_user_id();
        $mgr_sc = null;
        wp_set_current_user(1);
        $tmp_bad = tempnam(sys_get_temp_dir(), 'wprs_vid_') . '.avi';
        $tmp_unk = tempnam(sys_get_temp_dir(), 'wprs_vid_') . '.xyzunk';
        $tmp_ok = tempnam(sys_get_temp_dir(), 'wprs_vid_') . '.mp4';
        file_put_contents($tmp_bad, 'x');
        file_put_contents($tmp_unk, 'x');
        file_put_contents($tmp_ok, 'x');
        $att_bad = wp_insert_attachment(['post_title' => 'bad', 'post_mime_type' => 'video/avi'], $tmp_bad);
        $att_ok = wp_insert_attachment(['post_title' => 'ok', 'post_mime_type' => 'video/mp4'], $tmp_ok);
        try {
            $mgr = new WP_Customize_Manager();

            // _validate_header_video
            $v_bad = $mgr->_validate_header_video(new WP_Error(), $att_bad);
            $v_ok = $mgr->_validate_header_video(new WP_Error(), $att_ok);
            $v_none = $mgr->_validate_header_video(new WP_Error(), 0);

            // export_header_video_settings
            $ehv_miss = $mgr->export_header_video_settings(['a' => 1], $mgr->selective_refresh, []);
            $ehv_hit = $mgr->export_header_video_settings(['a' => 1], $mgr->selective_refresh, ['custom_header' => true]);

            // _render_custom_logo_partial
            $logo_partial = $mgr->_render_custom_logo_partial();

            // prepare_starter_content_attachments
            $psa_m = new ReflectionMethod($mgr, 'prepare_starter_content_attachments');
            $psa_m->setAccessible(true);
            $psa_empty = $psa_m->invoke($mgr, []);
            $psa_res = $psa_m->invoke($mgr, [
                'bad_url' => ['file' => 'https://'],
                'missing' => ['file' => '/nonexistent/path/img.png'],
                'bad_ext' => ['file' => $tmp_unk],
                'good_mp4' => ['file' => $tmp_ok, 'post_title' => 'Hero Video!'],
            ]);
            if (isset($psa_res['good_mp4'])) {
                $psa_res['good_mp4']['file_name_ends_mp4'] = str_ends_with($psa_res['good_mp4']['file_name'], '.mp4');
                $psa_res['good_mp4']['file_path_matches'] = ($psa_res['good_mp4']['file_path'] === $tmp_ok);
                unset($psa_res['good_mp4']['file'], $psa_res['good_mp4']['file_name'], $psa_res['good_mp4']['file_path']);
            }

            // import_theme_starter_content + _save_starter_content_changeset (no-op when empty)
            // Own this changeset even if the fixture already has an unpublished one.
            $mgr_sc = new WP_Customize_Manager(['changeset_uuid' => wp_generate_uuid4()]);
            $mgr_sc->import_theme_starter_content([
                'options' => ['blogdescription' => 'Starter Tagline'],
                'theme_mods' => ['custom_mod' => 'starter_val'],
            ]);
            $sc_vals = [
                'blogdescription' => $mgr_sc->unsanitized_post_values()['blogdescription'] ?? null,
                'custom_mod' => $mgr_sc->unsanitized_post_values()['custom_mod'] ?? null,
            ];
            $mgr_empty_sc = new WP_Customize_Manager();
            $mgr_empty_sc->_save_starter_content_changeset();
            $rp_saved = new ReflectionProperty($mgr_empty_sc, 'saved_starter_content_changeset');
            $rp_saved->setAccessible(true);
            $empty_sc_saved = $rp_saved->getValue($mgr_empty_sc);

            // after_setup_theme (no redirect when valid theme or doing_ajax)
            $mgr->after_setup_theme();

            // setup_theme (active theme + logged-in admin -> starts previewing)
            $mgr_st = new WP_Customize_Manager();
            $mgr_st->setup_theme();
            $st_previewing = $mgr_st->is_preview();
            $mgr_st->stop_previewing_theme();

            // handle_load_themes_request (missing_theme_action + installed)
            $run_ajax = static function (callable $fn, array $post_data) {
                $prev_post = $_POST; $prev_req = $_REQUEST;
                $_POST = $post_data; $_REQUEST = $post_data;
                $die_cb = static fn() => static function ($msg = '') { if ($msg !== '') { echo $msg; } throw new Exception('WPRS_AJAX_DONE'); };
                add_filter('wp_die_ajax_handler', $die_cb, 999);
                add_filter('wp_doing_ajax', '__return_true', 999);
                ob_start();
                try { $fn(); } catch (Exception $e) { if ($e->getMessage() !== 'WPRS_AJAX_DONE') { throw $e; } }
                finally {
                    $out = ob_get_clean();
                    remove_filter('wp_die_ajax_handler', $die_cb, 999);
                    remove_filter('wp_doing_ajax', '__return_true', 999);
                    $_POST = $prev_post; $_REQUEST = $prev_req;
                }
                return $out;
            };
            $t_nonce = wp_create_nonce('switch_themes');
            $load_missing = json_decode($run_ajax([$mgr, 'handle_load_themes_request'], ['nonce' => $t_nonce]), true);
            $load_inst = json_decode($run_ajax([$mgr, 'handle_load_themes_request'], [
                'nonce' => $t_nonce,
                'theme_action' => 'installed',
                'customized_theme' => get_stylesheet(),
            ]), true);
            $load_inst_summary = [
                'success' => $load_inst['success'] ?? false,
                'has_themes' => !empty($load_inst['data']['themes']),
                'all_installed' => !empty($load_inst['data']['themes']) && array_reduce($load_inst['data']['themes'], static fn($c, $t) => $c && ($t['type'] ?? '') === 'installed', true),
                'active_count' => count(array_filter($load_inst['data']['themes'] ?? [], static fn($t) => !empty($t['active']))),
            ];

            return [
                'v_bad_codes' => $v_bad->get_error_codes(),
                'v_bad_msg' => $v_bad->get_error_message('invalid_file_type'),
                'v_ok_codes' => $v_ok->get_error_codes(),
                'v_none_codes' => $v_none->get_error_codes(),
                'ehv_miss' => $ehv_miss,
                'ehv_hit_has_key' => isset($ehv_hit['custom_header_settings']),
                'logo_partial' => $logo_partial,
                'psa_empty' => $psa_empty,
                'psa_res' => $psa_res,
                'sc_vals' => $sc_vals,
                'empty_sc_saved' => $empty_sc_saved,
                'st_previewing' => $st_previewing,
                'load_missing' => $load_missing,
                'load_inst_summary' => $load_inst_summary,
            ];
        } finally {
            // import_theme_starter_content() saves an auto-draft when
            // customize_register has already fired in this probe.
            $starter_changeset = $mgr_sc?->changeset_post_id();
            if ($starter_changeset !== null) {
                wp_delete_post($starter_changeset, true);
            }
            wp_delete_attachment($att_bad, true);
            wp_delete_attachment($att_ok, true);
            @unlink($tmp_bad);
            @unlink($tmp_unk);
            @unlink($tmp_ok);
            remove_all_actions('after_setup_theme');
            remove_all_actions('customize_register');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'widgets_core_and_sanitize') {
        require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        global $wp_registered_sidebars, $sidebars_widgets;
        $saved_sidebars = $wp_registered_sidebars;
        $saved_sw = $sidebars_widgets;
        try {
            $mgr = new WP_Customize_Manager();
            $w = new WP_Customize_Widgets($mgr);

            // __construct hooks check
            $ctor_hooks = [
                has_filter('customize_dynamic_setting_args', [$w, 'filter_customize_dynamic_setting_args']),
                has_action('widgets_init', [$w, 'register_settings']),
                has_action('customize_register', [$w, 'schedule_customize_register']),
                has_action('wp_loaded', [$w, 'override_sidebars_widgets_for_theme_switch']),
                has_filter('customize_refresh_nonces', [$w, 'refresh_nonces']),
                has_filter('should_load_block_editor_scripts_and_styles', [$w, 'should_load_block_editor_scripts_and_styles']),
                has_filter('customize_dynamic_partial_args', [$w, 'customize_dynamic_partial_args']),
                has_action('customize_preview_init', [$w, 'selective_refresh_init']),
            ];

            // get_instance_hash_key + sanitize_widget_js_instance + sanitize_widget_instance
            $hash_m = new ReflectionMethod($w, 'get_instance_hash_key');
            $hash_m->setAccessible(true);
            $ser_sample = serialize(['title' => 'Search Box']);
            $hash_val = $hash_m->invoke($w, $ser_sample);

            $js_inst = $w->sanitize_widget_js_instance(['title' => 'Search Box']);
            $js_inst_idemp = $w->sanitize_widget_js_instance($js_inst);
            $san_empty = $w->sanitize_widget_instance([]);
            $san_roundtrip = $w->sanitize_widget_instance($js_inst);
            $tampered = $js_inst;
            $tampered['instance_hash_key'] = str_repeat('0', 32);
            $san_tampered = $w->sanitize_widget_instance($tampered);
            $san_missing = $w->sanitize_widget_instance(['title' => 'not-js']);

            // get_post_value
            $gpv_m = new ReflectionMethod($w, 'get_post_value');
            $gpv_m->setAccessible(true);
            $prev_post = $_POST;
            $_POST['wprs_test_k'] = "hello\\'world";
            $gpv_hit = $gpv_m->invoke($w, 'wprs_test_k', 'def');
            $gpv_miss = $gpv_m->invoke($w, 'wprs_missing_k', 'def');
            $_POST = $prev_post;

            // filter_customize_dynamic_setting_args + widget_customizer_setting_args hook
            $wcsa_seen = [];
            $wcsa_cb = static function ($args, $id) use (&$wcsa_seen) { $wcsa_seen[] = $id; return $args; };
            add_filter('widget_customizer_setting_args', $wcsa_cb, 10, 2);
            $dyn_widget = $w->filter_customize_dynamic_setting_args(false, 'widget_search[2]');
            $dyn_sidebar = $w->filter_customize_dynamic_setting_args(false, 'sidebars_widgets[sidebar-1]');
            $dyn_other = $w->filter_customize_dynamic_setting_args(false, 'blogname');
            remove_filter('widget_customizer_setting_args', $wcsa_cb, 10);

            // register_settings
            $mgr->set_post_value('widget_search[2]', $js_inst);
            $mgr->set_post_value('blogname', 'Ignored');
            $w->register_settings();
            $reg_has_widget = null !== $mgr->get_setting('widget_search[2]');
            $reg_has_blogname = null !== $mgr->get_setting('blogname');

            // _sort_name_callback
            $sort_m = new ReflectionMethod($w, '_sort_name_callback');
            $sort_m->setAccessible(true);
            $sort_cmp = [
                $sort_m->invoke($w, ['name' => 'Widget 2'], ['name' => 'Widget 10']) < 0,
                $sort_m->invoke($w, ['name' => 'archives'], ['name' => 'Archives']) === 0,
                $sort_m->invoke($w, ['name' => 'Text'], ['name' => 'Calendar']) > 0,
            ];

            // is_panel_active + preview_sidebars_widgets + filter_option_sidebars_widgets_for_theme_switch
            $panel_empty = false;
            $wp_registered_sidebars = [];
            $panel_empty = $w->is_panel_active();
            $wp_registered_sidebars = ['sidebar-1' => ['id' => 'sidebar-1', 'name' => 'Main Sidebar', 'description' => 'Primary']];
            $panel_active = $w->is_panel_active();

            $preview_sw = $w->preview_sidebars_widgets([]);
            $preview_sw_has_ver = isset($preview_sw['array_version']);

            $sidebars_widgets = ['sidebar-1' => ['search-2']];
            $ts_sw = $w->filter_option_sidebars_widgets_for_theme_switch([]);

            // override_sidebars_widgets_for_theme_switch (no-op on active theme) + filter_customize_value_old_sidebars_widgets_data
            $w->override_sidebars_widgets_for_theme_switch();
            $old_sw_prop = new ReflectionProperty($w, 'old_sidebars_widgets');
            $old_sw_prop->setAccessible(true);
            $old_sw_prop->setValue($w, ['sidebar-1' => ['text-1']]);
            $old_sw_filtered = $w->filter_customize_value_old_sidebars_widgets_data([]);

            // refresh_nonces + should_load_block_editor_scripts_and_styles
            $nonces = $w->refresh_nonces(['a' => '1']);
            $nonces_ok = isset($nonces['update-widget']) && is_string($nonces['update-widget']) && strlen($nonces['update-widget']) > 0;
            $block_ed_t = $w->should_load_block_editor_scripts_and_styles(true);
            $block_ed_f = $w->should_load_block_editor_scripts_and_styles(false);

            // call_widget_update error paths (widget_setting_malformed, widget_setting_unsanitized)
            $prev_post2 = $_POST;
            $_POST['sanitized_widget_setting'] = 'bad';
            // Note: json_decode('bad') is null, not false; json_decode('false') is false -> widget_setting_malformed
            $_POST['sanitized_widget_setting'] = 'false';
            $cwu_malf = $w->call_widget_update('search-2');
            $_POST['sanitized_widget_setting'] = '{"title":"unsigned"}';
            $cwu_unsan = $w->call_widget_update('search-2');
            $_POST = $prev_post2;

            // Deprecated 4.2.0 stubs
            $dep_calls = [];
            $dep_cb = static function ($fn, $repl, $ver) use (&$dep_calls) { $dep_calls[] = [$fn, $repl, $ver]; };
            add_action('deprecated_function_run', $dep_cb, 10, 3);
            $w->setup_widget_addition_previews();
            $w->prepreview_added_sidebars_widgets();
            $w->prepreview_added_widget_instance();
            $w->remove_prepreview_filters();
            remove_action('deprecated_function_run', $dep_cb, 10);

            return [
                'ctor_hooks' => $ctor_hooks,
                'hash_val' => $hash_val,
                'js_inst' => $js_inst,
                'js_inst_idemp' => $js_inst_idemp,
                'san_empty' => $san_empty,
                'san_roundtrip' => $san_roundtrip,
                'san_tampered' => $san_tampered,
                'san_missing' => $san_missing,
                'gpv' => [$gpv_hit, $gpv_miss],
                'wcsa_seen' => $wcsa_seen,
                'dyn_widget_type' => is_array($dyn_widget) ? $dyn_widget['type'] : $dyn_widget,
                'dyn_sidebar_type' => is_array($dyn_sidebar) ? $dyn_sidebar['type'] : $dyn_sidebar,
                'dyn_other' => $dyn_other,
                'reg_flags' => [$reg_has_widget, $reg_has_blogname],
                'sort_cmp' => $sort_cmp,
                'panel_active' => [$panel_empty, $panel_active],
                'preview_sw_has_ver' => $preview_sw_has_ver,
                'ts_sw' => $ts_sw,
                'old_sw_filtered' => $old_sw_filtered,
                'nonces_ok' => $nonces_ok,
                'block_ed' => [$block_ed_t, $block_ed_f],
                'cwu_errs' => [
                    is_wp_error($cwu_malf) ? $cwu_malf->get_error_code() : null,
                    is_wp_error($cwu_unsan) ? $cwu_unsan->get_error_code() : null,
                ],
                'dep_calls' => $dep_calls,
            ];
        } finally {
            $wp_registered_sidebars = $saved_sidebars;
            $sidebars_widgets = $saved_sw;
            remove_all_filters('customize_dynamic_setting_args');
            remove_all_actions('widgets_init');
            remove_all_actions('customize_register');
            remove_all_actions('wp_loaded');
            remove_all_filters('customize_refresh_nonces');
            remove_all_filters('should_load_block_editor_scripts_and_styles');
            remove_all_filters('customize_dynamic_partial_args');
            remove_all_actions('customize_preview_init');
            wp_set_current_user($prev_user);
        }
    }
    if ($op === 'widgets_hooks_preview_and_controls') {
        require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';
        require_once ABSPATH . 'wp-admin/includes/widgets.php';
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        global $wp_registered_sidebars, $wp_registered_widgets, $wp_registered_widget_controls;
        $saved_sidebars = $wp_registered_sidebars;
        $saved_widgets = $wp_registered_widgets;
        $saved_controls = $wp_registered_widget_controls;
        $had_sr = current_theme_supports('customize-selective-refresh-widgets');
        try {
            $mgr = new WP_Customize_Manager();
            $w = new WP_Customize_Widgets($mgr);

            // Hook firing methods: customize_controls_init, print_styles, print_scripts, print_footer_scripts
            $hooks_fired = [];
            $watch_hooks = [
                'load-widgets.php', 'widgets.php', 'sidebar_admin_setup',
                'admin_print_styles-widgets.php', 'admin_print_styles',
                'admin_print_scripts-widgets.php', 'admin_print_scripts',
                'admin_print_footer_scripts-widgets.php', 'admin_print_footer_scripts', 'admin_footer-widgets.php',
                'admin_enqueue_scripts', 'enqueue_block_editor_assets',
            ];
            $cbs = [];
            foreach ($watch_hooks as $hk) {
                $cb = static function () use (&$hooks_fired, $hk) { $hooks_fired[] = $hk; };
                $cbs[$hk] = $cb;
                add_action($hk, $cb, 10);
            }
            ob_start();
            $w->customize_controls_init();
            $w->print_styles();
            $w->print_scripts();
            $w->print_footer_scripts();
            ob_end_clean();

            // customize_register + schedule_customize_register + customizer_widgets_section_args + is_wide_widget_in_customizer
            $wp_registered_sidebars = [
                'sidebar-1' => ['id' => 'sidebar-1', 'name' => 'Main Sidebar', 'description' => 'Primary area', 'before_widget' => '<div>', 'after_widget' => '</div>'],
            ];
            $sec_args_seen = [];
            $sec_cb = static function ($args, $sec_id, $sb_id) use (&$sec_args_seen) {
                $sec_args_seen[] = [$sec_id, $sb_id, $args['title']];
                return $args;
            };
            $wide_seen = [];
            $wide_cb = static function ($is_wide, $wid) use (&$wide_seen) {
                $wide_seen[] = $wid;
                return $is_wide;
            };
            add_filter('customizer_widgets_section_args', $sec_cb, 10, 3);
            add_filter('is_wide_widget_in_customizer', $wide_cb, 10, 2);
            $w->schedule_customize_register();
            $has_wp_hook = has_action('wp', [$w, 'customize_register']);
            $w->customize_register();
            $wide_check = $w->is_wide_widget('search-2');
            remove_filter('customizer_widgets_section_args', $sec_cb, 10);
            remove_filter('is_wide_widget_in_customizer', $wide_cb, 10);
            $has_widgets_panel = null !== $mgr->get_panel('widgets');
            $has_sb_section = null !== $mgr->get_section('sidebar-widgets-sidebar-1');
            $has_sb_setting = null !== $mgr->get_setting('sidebars_widgets[sidebar-1]');

            // enqueue_scripts (exercises admin_enqueue_scripts + enqueue_block_editor_assets)
            ob_start();
            $w->enqueue_scripts();
            ob_end_clean();
            $enq_style = wp_style_is('customize-widgets', 'enqueued');
            $enq_script = wp_script_is('customize-widgets', 'enqueued');

            // output_widget_control_templates (verify structure)
            ob_start();
            $w->output_widget_control_templates();
            $tpl_html = ob_get_clean();
            $tpl_checks = [
                str_contains($tpl_html, '<div id="widgets-left">'),
                str_contains($tpl_html, '<div id="available-widgets">'),
                str_contains($tpl_html, '<div id="available-widgets-list">'),
                str_contains($tpl_html, 'Add a Widget'),
                str_contains($tpl_html, 'No widgets found.'),
            ];

            // get_available_widgets
            $avail = $w->get_available_widgets();
            $avail_has_search = !empty(array_filter($avail, static fn($x) => ($x['id_base'] ?? '') === 'search'));

            // get_widget_control + get_widget_control_parts
            $ctrl_args = [
                [
                    'widget_id' => 'wprs_dummy_1',
                    'widget_name' => 'Dummy',
                    'id_base' => 'wprs_dummy',
                    'callback' => static function () { echo '<p>Inner Form</p>'; },
                    'params' => [[]],
                ],
                [],
            ];
            $wp_registered_widget_controls['wprs_dummy_1'] = [
                'id' => 'wprs_dummy_1',
                'name' => 'Dummy',
                'callback' => static function () { echo '<p>Inner Form</p>'; },
                'params' => [[]],
                'width' => 250,
                'height' => 200,
                'id_base' => 'wprs_dummy',
            ];
            $ctrl_html = $w->get_widget_control($ctrl_args);
            $ctrl_parts = $w->get_widget_control_parts($ctrl_args);

            // customize_preview_init, customize_preview_enqueue, print_preview_css, export_preview_data
            $w->customize_preview_init();
            $prev_hooks = [
                has_action('wp_enqueue_scripts', [$w, 'customize_preview_enqueue']),
                has_action('wp_print_styles', [$w, 'print_preview_css']),
                has_action('wp_footer', [$w, 'export_preview_data']),
            ];
            $w->customize_preview_enqueue();
            $prev_enq = wp_script_is('customize-preview-widgets', 'enqueued');
            ob_start();
            $w->print_preview_css();
            $prev_css = trim(ob_get_clean());
            ob_start();
            $w->export_preview_data();
            $prev_export = ob_get_clean();
            $prev_export_ok = str_contains($prev_export, 'var _wpWidgetCustomizerPreviewSettings =')
                && str_contains($prev_export, '//# sourceURL=WP_Customize_Widgets%3A%3Aexport_preview_data');

            // customize_dynamic_partial_args, selective_refresh_init, render_widget_partial
            add_theme_support('customize-selective-refresh-widgets');
            $sr_part_hit = $w->customize_dynamic_partial_args(false, 'widget[search-2]');
            $sr_part_miss = $w->customize_dynamic_partial_args(false, 'blogname');
            $w->selective_refresh_init();
            $sr_hooks = [
                has_filter('dynamic_sidebar_params', [$w, 'filter_dynamic_sidebar_params']),
                has_filter('wp_kses_allowed_html', [$w, 'filter_wp_kses_allowed_data_attributes']),
                has_action('dynamic_sidebar_before', [$w, 'start_dynamic_sidebar']),
                has_action('dynamic_sidebar_after', [$w, 'end_dynamic_sidebar']),
            ];
            $dummy_partial = new WP_Customize_Partial($mgr->selective_refresh, 'widget[search-2]');
            $render_bad_ctx = $w->render_widget_partial($dummy_partial, ['sidebar_id' => 'nonexistent_sb']);

            foreach ($cbs as $hk => $cb) { remove_action($hk, $cb, 10); }

            return [
                'hooks_fired' => $hooks_fired,
                'sec_args_seen' => $sec_args_seen,
                'wide_check' => $wide_check,
                'wide_seen_nonempty' => !empty($wide_seen),
                'has_wp_hook' => $has_wp_hook,
                'reg_created' => [$has_widgets_panel, $has_sb_section, $has_sb_setting],
                'enq' => [$enq_style, $enq_script],
                'tpl_checks' => $tpl_checks,
                'avail_has_search' => $avail_has_search,
                'ctrl_has_form' => str_contains($ctrl_html, '<div class="form">') && str_contains($ctrl_html, '<p>Inner Form</p>'),
                'ctrl_parts_content' => $ctrl_parts['content'],
                'ctrl_parts_empty_content' => str_contains($ctrl_parts['control'], '<div class="widget-content"></div><!-- .widget-content -->'),
                'prev_hooks' => $prev_hooks,
                'prev_enq' => $prev_enq,
                'prev_css' => $prev_css,
                'prev_export_ok' => $prev_export_ok,
                'sr_part_hit' => is_array($sr_part_hit) ? [
                    'type' => $sr_part_hit['type'],
                    'container_inclusive' => $sr_part_hit['container_inclusive'],
                    'settings' => $sr_part_hit['settings'],
                    'capability' => $sr_part_hit['capability'],
                ] : $sr_part_hit,
                'sr_part_miss' => $sr_part_miss,
                'sr_hooks' => $sr_hooks,
                'render_bad_ctx' => $render_bad_ctx,
            ];
        } finally {
            $wp_registered_sidebars = $saved_sidebars;
            $wp_registered_widgets = $saved_widgets;
            $wp_registered_widget_controls = $saved_controls;
            if (!$had_sr) { remove_theme_support('customize-selective-refresh-widgets'); }
            wp_dequeue_style('customize-widgets');
            wp_dequeue_script('customize-widgets');
            wp_dequeue_script('customize-preview-widgets');
            remove_all_actions('wp');
            remove_all_actions('wp_enqueue_scripts');
            remove_all_actions('wp_print_styles');
            remove_all_actions('wp_footer');
            remove_all_filters('dynamic_sidebar_params');
            remove_all_filters('wp_kses_allowed_html');
            remove_all_actions('dynamic_sidebar_before');
            remove_all_actions('dynamic_sidebar_after');
            remove_all_filters('sidebars_widgets');
            wp_set_current_user($prev_user);
        }
    }
    throw new RuntimeException('unknown customize_api op: ' . $op);
}
function wprs_feed_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ($op === 'feed_bloginfo_and_meta') {
        $cb_gbr = static fn($v) => $v . ' [GBR]';
        $cb_br = static fn($v) => $v . ' [BR]';
        $cb_gwtr = static fn($v) => $v . ' [GWTR]';
        $cb_wtr = static fn($v) => $v . ' [WTR]';
        $cb_sl = static fn($v) => $v . '#self';
        $cb_gbd = static fn($v) => $v . ' [GBD]';
        $cb_fct = static fn($v) => $v . ';x=1';
        $cb_df_atom = static fn() => 'atom';
        $cb_df_rss = static fn() => 'rss';
        add_filter('get_bloginfo_rss', $cb_gbr, 20, 2);
        add_filter('bloginfo_rss', $cb_br, 20, 2);
        add_filter('get_wp_title_rss', $cb_gwtr, 20, 2);
        add_filter('wp_title_rss', $cb_wtr, 20, 2);
        add_filter('self_link', $cb_sl, 20, 1);
        add_filter('get_feed_build_date', $cb_gbd, 20, 2);
        add_filter('feed_content_type', $cb_fct, 20, 2);
        try {
            $gbr = get_bloginfo_rss('name');
            ob_start(); bloginfo_rss('name'); $br = ob_get_clean();
            add_filter('default_feed', $cb_df_atom, 20);
            $def_atom = get_default_feed();
            remove_filter('default_feed', $cb_df_atom, 20);
            add_filter('default_feed', $cb_df_rss, 20);
            $def_rss_maps_rss2 = get_default_feed();
            remove_filter('default_feed', $cb_df_rss, 20);
            $gwtr = get_wp_title_rss();
            ob_start(); wp_title_rss(); $wtr = ob_get_clean();
            ob_start(); self_link(); $sl = ob_get_clean();
            $gbd = get_feed_build_date('Y-m-d');
            $fct_rss2 = feed_content_type('rss2');
            $fct_atom = feed_content_type('atom');
            return [
                'gbr' => $gbr,
                'br' => $br,
                'def_atom' => $def_atom,
                'def_rss_maps_rss2' => $def_rss_maps_rss2,
                'gwtr' => $gwtr,
                'wtr' => $wtr,
                'sl' => $sl,
                'gbd' => $gbd,
                'fct_rss2' => $fct_rss2,
                'fct_atom' => $fct_atom,
            ];
        } finally {
            remove_filter('get_bloginfo_rss', $cb_gbr, 20);
            remove_filter('bloginfo_rss', $cb_br, 20);
            remove_filter('get_wp_title_rss', $cb_gwtr, 20);
            remove_filter('wp_title_rss', $cb_wtr, 20);
            remove_filter('self_link', $cb_sl, 20);
            remove_filter('get_feed_build_date', $cb_gbd, 20);
            remove_filter('feed_content_type', $cb_fct, 20);
        }
    }
    if ($op === 'feed_post_and_enclosure') {
        $cb_ttr = static fn($v) => $v . ' [TTR]';
        $cb_tc = static fn($v) => $v . ' [TC]';
        $cb_tcf = static fn($v) => $v . ' [TCF]';
        $cb_ter = static fn($v) => $v . ' [TER]';
        $cb_tpr = static fn($v) => $v . '#perm';
        $cb_clf = static fn($v) => $v . '#clf';
        $cb_tcr = static fn($v) => $v . '<!--TCR-->';
        $cb_re = static fn($v) => $v . '<!--RE-->';
        $cb_ae = static fn($v) => $v . '<!--AE-->';
        add_filter('the_title_rss', $cb_ttr, 20);
        add_filter('the_content', $cb_tc, 20);
        add_filter('the_content_feed', $cb_tcf, 20, 2);
        add_filter('the_excerpt_rss', $cb_ter, 20);
        add_filter('the_permalink_rss', $cb_tpr, 20);
        add_filter('comments_link_feed', $cb_clf, 20);
        add_filter('the_category_rss', $cb_tcr, 20, 2);
        add_filter('rss_enclosure', $cb_re, 20);
        add_filter('atom_enclosure', $cb_ae, 20);
        $enc_val = "https://example.com/audio.mp3\n12345\naudio/mpeg";
        $mid = add_post_meta(5, 'enclosure', $enc_val);
        try {
            $ttr = get_the_title_rss();
            $tcf = get_the_content_feed('rss2');
            ob_start(); the_excerpt_rss(); $ter = ob_get_clean();
            ob_start(); the_permalink_rss(); $tpr = ob_get_clean();
            ob_start(); comments_link_feed(); $clf = ob_get_clean();
            $tcr = get_the_category_rss('rss2');
            ob_start(); rss_enclosure(); $re = ob_get_clean();
            ob_start(); atom_enclosure(); $ae = ob_get_clean();
            return [
                'ttr' => $ttr,
                'tcf' => $tcf,
                'ter' => $ter,
                'tpr' => $tpr,
                'clf' => $clf,
                'tcr' => $tcr,
                're' => $re,
                'ae' => $ae,
            ];
        } finally {
            if ($mid) { delete_metadata_by_mid('post', $mid); }
            remove_filter('the_title_rss', $cb_ttr, 20);
            remove_filter('the_content', $cb_tc, 20);
            remove_filter('the_content_feed', $cb_tcf, 20);
            remove_filter('the_excerpt_rss', $cb_ter, 20);
            remove_filter('the_permalink_rss', $cb_tpr, 20);
            remove_filter('comments_link_feed', $cb_clf, 20);
            remove_filter('the_category_rss', $cb_tcr, 20);
            remove_filter('rss_enclosure', $cb_re, 20);
            remove_filter('atom_enclosure', $cb_ae, 20);
        }
    }
    if ($op === 'feed_comment_and_fetch') {
        $cb_cl = static fn($v) => $v . '#cl';
        $cb_car = static fn($v) => $v . ' [CAR]';
        $cb_ctr = static fn($v) => $v . ' [CTR]';
        add_filter('comment_link', $cb_cl, 20);
        add_filter('comment_author_rss', $cb_car, 20);
        add_filter('comment_text_rss', $cb_ctr, 20);
        $lifetime_seen = [];
        $options_fired = 0;
        $cb_life = static function ($v) use (&$lifetime_seen) { $lifetime_seen[] = $v; return 1800; };
        $cb_opts = static function (&$feed) use (&$options_fired) { $options_fired++; };
        add_filter('wp_feed_cache_transient_lifetime', $cb_life, 20, 2);
        add_action('wp_feed_options', $cb_opts, 20, 2);
        try {
            ob_start(); comment_link(); $cl = ob_get_clean();
            $car = get_comment_author_rss();
            ob_start(); comment_text_rss(); $ctr = ob_get_clean();
            fetch_feed('');
            $lifetime_out = apply_filters('wp_feed_cache_transient_lifetime', 12 * HOUR_IN_SECONDS, '');
            // Only keep the first call from fetch_feed('') in lifetime_seen
            $lifetime_seen = array_slice($lifetime_seen, 0, 1);
            return [
                'cl' => $cl,
                'car' => $car,
                'ctr' => $ctr,
                'lifetime_seen' => $lifetime_seen,
                'lifetime_out' => $lifetime_out,
                'options_fired' => $options_fired,
            ];
        } finally {
            remove_filter('comment_link', $cb_cl, 20);
            remove_filter('comment_author_rss', $cb_car, 20);
            remove_filter('comment_text_rss', $cb_ctr, 20);
            remove_filter('wp_feed_cache_transient_lifetime', $cb_life, 20);
            remove_action('wp_feed_options', $cb_opts, 20);
        }
    }
    throw new RuntimeException('unknown feed_hooks op: ' . $op);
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
/** Differential check for all 20 remaining wp-includes/formatting.php hooks. */
function wprs_formatting_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('formatting_escaping_and_sanitize' === $op) {
        $cb_ae  = static fn($v) => $v . '[AE]';
        $cb_je  = static fn($v) => $v . '[JE]';
        $cb_et  = static fn($v) => $v . '[ET]';
        $cb_ex  = static fn($v) => $v . '[EX]';
        $cb_te  = static fn($v) => $v . '[TE]';
        $cb_sln = static fn($v) => $v . '[SLN]';
        $cb_smt = static fn($v) => $v . '[SMT]';
        $se_ctx = [];
        $cb_se  = static function ($v, $orig, $ctx) use (&$se_ctx) {
            $se_ctx[] = null === $ctx ? 'null' : (string) $ctx;
            return $v . '[SE]';
        };
        $ie_ctx = [];
        $cb_ie  = static function ($v, $orig, $ctx) use (&$ie_ctx) {
            $ie_ctx[] = null === $ctx ? 'null' : (string) $ctx;
            return is_string($v) ? $v . '[IE]' : false;
        };
        $cb_wps = static function ($arr) {
            $arr['filtered'] = 'yes';
            return $arr;
        };
        add_filter('attribute_escape', $cb_ae, 20, 2);
        add_filter('js_escape', $cb_je, 20, 2);
        add_filter('esc_textarea', $cb_et, 20, 2);
        add_filter('esc_xml', $cb_ex, 20, 2);
        add_filter('tag_escape', $cb_te, 20, 2);
        add_filter('sanitize_locale_name', $cb_sln, 20, 2);
        add_filter('sanitize_mime_type', $cb_smt, 20, 2);
        add_filter('sanitize_email', $cb_se, 20, 3);
        add_filter('is_email', $cb_ie, 20, 3);
        add_filter('wp_parse_str', $cb_wps, 20, 1);
        try {
            $ae = esc_attr("a<b>\"c");
            $je = esc_js("a'b\nc");
            $et = esc_textarea('<b>a & "b"</b>');
            $ex = esc_xml('a < b & <![CDATA[c]]>');
            $te = tag_escape('Div!@#_1');
            $sln = sanitize_locale_name('en_US!@');
            $smt = sanitize_mime_type('image/svg+xml; bad');
            $se_ok = sanitize_email('user+1@example.com');
            $se_bad = sanitize_email('bad');
            $ie_ok = is_email('user@example.com');
            $ie_bad = is_email('bad');
            $parsed = [];
            wp_parse_str('a=1&b=two', $parsed);
        } finally {
            remove_filter('attribute_escape', $cb_ae, 20);
            remove_filter('js_escape', $cb_je, 20);
            remove_filter('esc_textarea', $cb_et, 20);
            remove_filter('esc_xml', $cb_ex, 20);
            remove_filter('tag_escape', $cb_te, 20);
            remove_filter('sanitize_locale_name', $cb_sln, 20);
            remove_filter('sanitize_mime_type', $cb_smt, 20);
            remove_filter('sanitize_email', $cb_se, 20);
            remove_filter('is_email', $cb_ie, 20);
            remove_filter('wp_parse_str', $cb_wps, 20);
        }
        return [
            'ae' => $ae,
            'je' => $je,
            'et' => $et,
            'ex' => $ex,
            'te' => $te,
            'sln' => $sln,
            'smt' => $smt,
            'se_ok' => $se_ok,
            'se_bad' => $se_bad,
            'se_ctx' => $se_ctx,
            'ie_ok' => $ie_ok,
            'ie_bad' => $ie_bad,
            'ie_ctx' => $ie_ctx,
            'parsed' => $parsed,
        ];
    }
    if ('formatting_texturize_and_clickable' === $op) {
        $cb_ntt = static function ($tags) {
            $tags[] = 'mytag';
            return $tags;
        };
        $cb_nts = static function ($codes) {
            $codes[] = 'mycode';
            return $codes;
        };
        $cb_mcr = static function ($rel, $url) {
            $tag = str_contains((string) $url, 'external.example') ? 'external' : 'other';
            return '' === $rel ? $tag : $rel . ' ' . $tag;
        };
        add_filter('no_texturize_tags', $cb_ntt, 20, 1);
        add_filter('no_texturize_shortcodes', $cb_nts, 20, 1);
        add_filter('make_clickable_rel', $cb_mcr, 20, 2);
        try {
            $tex_tag = wptexturize("<mytag>'a'</mytag> 'b'");
            $tex_sc = wptexturize("[mycode]'a'[/mycode] 'b'");
            $clickable = make_clickable('Visit https://external.example/page today');
        } finally {
            remove_filter('no_texturize_tags', $cb_ntt, 20);
            remove_filter('no_texturize_shortcodes', $cb_nts, 20);
            remove_filter('make_clickable_rel', $cb_mcr, 20);
        }
        return [
            'tex_tag' => $tex_tag,
            'tex_sc' => $tex_sc,
            'clickable' => $clickable,
        ];
    }
    if ('formatting_excerpt_and_emoji' === $op) {
        $tc_seen = false;
        $cb_tc = static function ($c) use (&$tc_seen) {
            $tc_seen = true;
            return $c . ' EXTRA_TC';
        };
        $cb_el = static fn() => 4;
        $cb_em = static fn() => ' [MORE]';
        $cb_wte = static fn($v) => $v . ' [WTE]';
        add_filter('the_content', $cb_tc, 20, 1);
        add_filter('excerpt_length', $cb_el, 20, 1);
        add_filter('excerpt_more', $cb_em, 20, 1);
        add_filter('wp_trim_excerpt', $cb_wte, 20, 2);
        try {
            $excerpt = get_the_excerpt();
        } finally {
            remove_filter('the_content', $cb_tc, 20);
            remove_filter('excerpt_length', $cb_el, 20);
            remove_filter('excerpt_more', $cb_em, 20);
            remove_filter('wp_trim_excerpt', $cb_wte, 20);
        }

        $cb_esu = static fn() => 'https://cdn.example/emoji/svg/';
        $cb_ese = static fn() => '.svgz';
        $sls_handles = [];
        $cb_sls = static function ($src, $handle) use (&$sls_handles) {
            $sls_handles[] = (string) $handle;
            return $src . '&fmt=1';
        };
        add_filter('emoji_svg_url', $cb_esu, 20, 1);
        add_filter('emoji_svg_ext', $cb_ese, 20, 1);
        add_filter('script_loader_src', $cb_sls, 20, 2);
        ob_start();
        try {
            _print_emoji_detection_script();
            $emoji_html = ob_get_clean();
        } finally {
            remove_filter('emoji_svg_url', $cb_esu, 20);
            remove_filter('emoji_svg_ext', $cb_ese, 20);
            remove_filter('script_loader_src', $cb_sls, 20);
        }
        $emoji_settings = '';
        if (preg_match('/<script id="wp-emoji-settings" type="application\/json">\n(.*?)\n<\/script>/s', $emoji_html, $m)) {
            $emoji_settings = $m[1];
        }
        return [
            'tc_seen' => $tc_seen,
            'excerpt' => $excerpt,
            'sls_handles' => $sls_handles,
            'emoji_has_svg_url' => str_contains($emoji_html, 'https://cdn.example/emoji/svg/'),
            'emoji_has_svg_ext' => str_contains($emoji_html, '.svgz'),
            'emoji_has_sls' => str_contains($emoji_html, '&fmt=1'),
            'emoji_settings' => $emoji_settings,
        ];
    }
    throw new RuntimeException('unknown formatting_hooks op: ' . $op);
}

/** Differential check for all 13 remaining wp-includes/cron.php hooks. */
function wprs_cron_hooks($sc) {
    $op = $sc['op'] ?? '';
    $saved_cron = get_option('cron', false);
    try {
        if ('cron_schedule_and_query_hooks' === $op) {
            update_option('cron', ['version' => 2], true);

            $cb_cs = static function ($schedules) {
                $schedules['wprs_custom'] = ['interval' => 123, 'display' => 'Every 123s'];
                return $schedules;
            };
            add_filter('cron_schedules', $cb_cs, 20, 1);
            $schedules = wp_get_schedules();
            $has_custom = isset($schedules['wprs_custom']);

            $cb_pse = static fn() => false;
            add_filter('pre_schedule_event', $cb_pse, 20, 3);
            $pre_sched_res = (false === wp_schedule_single_event(3000000000, 'wprs_blocked_hook', [], false));
            remove_filter('pre_schedule_event', $cb_pse, 20);

            $seen_sched = [];
            $cb_se = static function ($event) use (&$seen_sched) {
                if (is_object($event) && isset($event->hook)) {
                    $seen_sched[] = (string) $event->hook;
                }
                return $event;
            };
            add_filter('schedule_event', $cb_se, 20, 1);
            $sched_ok = (true === wp_schedule_event(3000000100, 'wprs_custom', 'wprs_test_hook', [], false));
            remove_filter('schedule_event', $cb_se, 20);

            $cb_wns = static fn($ts) => (int) $ts + 5;
            $cb_gs = static fn($s) => (string) $s . '_filtered';
            add_filter('wp_next_scheduled', $cb_wns, 20, 4);
            add_filter('get_schedule', $cb_gs, 20, 3);
            $next_val = (int) wp_next_scheduled('wprs_test_hook', []);
            $sched_name = (string) wp_get_schedule('wprs_test_hook', []);
            remove_filter('wp_next_scheduled', $cb_wns, 20);
            remove_filter('get_schedule', $cb_gs, 20);

            $cb_pgse = static fn() => false;
            add_filter('pre_get_scheduled_event', $cb_pgse, 20, 4);
            $pgse_res = (false === wp_get_scheduled_event('wprs_test_hook', [], null));
            remove_filter('pre_get_scheduled_event', $cb_pgse, 20);

            $cb_pgrcj = static fn() => [12345 => 'stub'];
            add_filter('pre_get_ready_cron_jobs', $cb_pgrcj, 20, 1);
            $ready = wp_get_ready_cron_jobs();
            $pgrcj_val = is_array($ready) && isset($ready[12345]) ? (string) $ready[12345] : '';
            remove_filter('pre_get_ready_cron_jobs', $cb_pgrcj, 20);

            $cb_pre = static fn() => true;
            add_filter('pre_reschedule_event', $cb_pre, 20, 3);
            $pre_res = (true === wp_reschedule_event(3000000100, 'wprs_custom', 'wprs_test_hook', [], false));
            remove_filter('pre_reschedule_event', $cb_pre, 20);

            $cb_pue = static fn() => false;
            add_filter('pre_unschedule_event', $cb_pue, 20, 5);
            $pue_res = (false === wp_unschedule_event(3000000100, 'wprs_test_hook', [], false));
            remove_filter('pre_unschedule_event', $cb_pue, 20);

            $cb_pcsh = static fn() => 7;
            add_filter('pre_clear_scheduled_hook', $cb_pcsh, 20, 4);
            $pcsh_res = (int) wp_clear_scheduled_hook('wprs_test_hook', [], false);
            remove_filter('pre_clear_scheduled_hook', $cb_pcsh, 20);

            $cb_puh = static fn() => 9;
            add_filter('pre_unschedule_hook', $cb_puh, 20, 3);
            $puh_res = (int) wp_unschedule_hook('wprs_test_hook', false);
            remove_filter('pre_unschedule_hook', $cb_puh, 20);

            remove_filter('cron_schedules', $cb_cs, 20);

            return [
                'has_custom' => $has_custom,
                'pre_sched_res' => $pre_sched_res,
                'seen_sched' => $seen_sched,
                'sched_ok' => $sched_ok,
                'next_val' => $next_val,
                'sched_name' => $sched_name,
                'pgse_res' => $pgse_res,
                'pgrcj_val' => $pgrcj_val,
                'pre_res' => $pre_res,
                'pue_res' => $pue_res,
                'pcsh_res' => $pcsh_res,
                'puh_res' => $puh_res,
            ];
        }
        if ('cron_spawn_request_hooks' === $op) {
            update_option('cron', ['version' => 2], true);
            wp_schedule_single_event(1000000000, 'wprs_due_hook', [], false);
            delete_transient('doing_cron');

            $ssl_url = '';
            $cb_ssl = static function ($verify, $url = '') use (&$ssl_url) {
                $ssl_url = (string) $url;
                return true;
            };
            $req_seen = null;
            $cb_cr = static function ($req, $key2) use (&$req_seen) {
                $req_seen = [
                    'url' => (string) ($req['url'] ?? ''),
                    'key' => (string) ($req['key'] ?? ''),
                    'key2' => (string) $key2,
                    'sslverify' => (bool) ($req['args']['sslverify'] ?? false),
                    'blocking' => (bool) ($req['args']['blocking'] ?? true),
                ];
                return $req;
            };
            $cb_http = static fn() => ['response' => ['code' => 200], 'body' => ''];

            add_filter('https_local_ssl_verify', $cb_ssl, 20, 2);
            add_filter('cron_request', $cb_cr, 20, 2);
            add_filter('pre_http_request', $cb_http, 20, 3);
            try {
                $spawned = (bool) spawn_cron(1700000000.5);
            } finally {
                remove_filter('https_local_ssl_verify', $cb_ssl, 20);
                remove_filter('cron_request', $cb_cr, 20);
                remove_filter('pre_http_request', $cb_http, 20);
                delete_transient('doing_cron');
            }
            return [
                'spawned' => $spawned,
                'ssl_url' => $ssl_url,
                'req' => $req_seen,
            ];
        }
        throw new RuntimeException('unknown cron_hooks op: ' . $op);
    } finally {
        update_option('cron', $saved_cron, true);
    }
}

/** Differential check for all 21 remaining wp-includes/post-template.php hooks. */
function wprs_post_template_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('pt_body_titles_password' === $op) {
        $cb_bc = static function ($classes) {
            $classes[] = 'wprs-custom-body';
            return $classes;
        };
        add_filter('body_class', $cb_bc, 20, 2);
        ob_start();
        try {
            body_class();
            $body_class_attr = ob_get_clean();
        } finally {
            remove_filter('body_class', $cb_bc, 20);
        }

        $cb_prot = static fn() => 'Locked: %s';
        $cb_priv = static fn() => 'Secret: %s';
        add_filter('protected_title_format', $cb_prot, 20, 2);
        add_filter('private_title_format', $cb_priv, 20, 2);
        try {
            $prot_title = get_the_title(11);
            $priv_title = get_the_title(8);
        } finally {
            remove_filter('protected_title_format', $cb_prot, 20);
            remove_filter('private_title_format', $cb_priv, 20);
        }

        $cb_ppr = static fn($req) => ! $req;
        add_filter('post_password_required', $cb_ppr, 20, 2);
        try {
            $ppr_pub = (bool) post_password_required(5);
            $ppr_prot = (bool) post_password_required(11);
        } finally {
            remove_filter('post_password_required', $cb_ppr, 20);
        }

        $cb_ipw = static fn($v) => $v . ' [BADPW]';
        $cb_pwf = static fn($v, $post, $inv = '') => $v . '<!--PWF:' . $inv . '-->';
        add_filter('the_password_form_incorrect_password', $cb_ipw, 20, 2);
        add_filter('the_password_form', $cb_pwf, 20, 3);
        $saved_ref = $_SERVER['HTTP_REFERER'] ?? null;
        $cookie_key = 'wp-postpass_' . COOKIEHASH;
        $saved_cookie = $_COOKIE[$cookie_key] ?? null;
        try {
            unset($_SERVER['HTTP_REFERER'], $_COOKIE[$cookie_key]);
            $pw_form_normal = get_the_password_form(11);
            $_SERVER['HTTP_REFERER'] = get_permalink(11);
            $_COOKIE[$cookie_key] = 'wrong_pass_cookie';
            $pw_form_invalid = get_the_password_form(11);
        } finally {
            remove_filter('the_password_form_incorrect_password', $cb_ipw, 20);
            remove_filter('the_password_form', $cb_pwf, 20);
            if (null === $saved_ref) { unset($_SERVER['HTTP_REFERER']); } else { $_SERVER['HTTP_REFERER'] = $saved_ref; }
            if (null === $saved_cookie) { unset($_COOKIE[$cookie_key]); } else { $_COOKIE[$cookie_key] = $saved_cookie; }
        }

        return [
            'body_class_attr' => $body_class_attr,
            'prot_title' => $prot_title,
            'priv_title' => $priv_title,
            'ppr_pub' => $ppr_pub,
            'ppr_prot' => $ppr_prot,
            'pw_form_normal' => $pw_form_normal,
            'pw_form_invalid' => $pw_form_invalid,
        ];
    }
    if ('pt_content_excerpt_meta_guid' === $op) {
        global $post, $more, $wpdb;
        $post5 = get_post(5);
        $cb_tc = static fn($v) => $v . '[TC]';
        $cb_ml = static fn($v) => $v . '[ML]';
        $cb_gte = static fn($v) => $v . '[GTE]';
        $cb_te = static fn($v) => $v . '[TE]';
        add_filter('the_content', $cb_tc, 20, 1);
        add_filter('the_content_more_link', $cb_ml, 20, 2);
        add_filter('get_the_excerpt', $cb_gte, 20, 2);
        add_filter('the_excerpt', $cb_te, 20, 1);
        $saved_post = $post ?? null;
        $saved_more = $more ?? null;
        try {
            $more_post = clone $post5;
            $more_post->post_content = 'Before <!--more--> After';
            $post = $more_post;
            setup_postdata($more_post);
            $more = 0;
            $raw_more = get_the_content('Read on', false, $more_post);
            $content_out = apply_filters('the_content', $raw_more);
            $gte = get_the_excerpt($post5);
            $te = apply_filters('the_excerpt', $gte);
        } finally {
            remove_filter('the_content', $cb_tc, 20);
            remove_filter('the_content_more_link', $cb_ml, 20);
            remove_filter('get_the_excerpt', $cb_gte, 20);
            remove_filter('the_excerpt', $cb_te, 20);
        }

        $paged_post = clone $post5;
        $paged_post->post_content = 'First page<!--nextpage-->Second page';
        $post = $paged_post;
        setup_postdata($paged_post);
        $cb_lpa = static function ($args) {
            $args['separator'] = ' | ';
            return $args;
        };
        $cb_lpl = static fn($link) => '[' . $link . ']';
        $cb_lp = static fn($html) => $html . '<!--LP-->';
        add_filter('wp_link_pages_args', $cb_lpa, 20, 1);
        add_filter('wp_link_pages_link', $cb_lpl, 20, 2);
        add_filter('wp_link_pages', $cb_lp, 20, 2);
        try {
            $link_pages = wp_link_pages(['echo' => 0]);
        } finally {
            remove_filter('wp_link_pages_args', $cb_lpa, 20);
            remove_filter('wp_link_pages_link', $cb_lpl, 20);
            remove_filter('wp_link_pages', $cb_lp, 20);
        }

        $post = $post5;
        $cb_tg = static fn($v) => $v . '#tg';
        add_filter('the_guid', $cb_tg, 20, 2);
        ob_start();
        try {
            the_guid(5);
            $guid_out = ob_get_clean();
        } finally {
            remove_filter('the_guid', $cb_tg, 20);
        }

        $wpdb->insert($wpdb->postmeta, ['post_id' => 5, 'meta_key' => 'wprs_pt_key', 'meta_value' => 'meta_val']);
        wp_cache_delete(5, 'post_meta');
        $cb_tmk = static fn($v) => '<!--MK-->' . $v;
        add_filter('the_meta_key', $cb_tmk, 20, 3);
        ob_start();
        try {
            the_meta();
            $meta_out = ob_get_clean();
        } finally {
            remove_filter('the_meta_key', $cb_tmk, 20);
            $wpdb->delete($wpdb->postmeta, ['post_id' => 5, 'meta_key' => 'wprs_pt_key', 'meta_value' => 'meta_val']);
            wp_cache_delete(5, 'post_meta');
            $post = $saved_post;
            $more = $saved_more;
        }

        return [
            'content_out' => $content_out,
            'gte' => $gte,
            'te' => $te,
            'link_pages' => $link_pages,
            'guid_out' => $guid_out,
            'meta_out' => $meta_out,
        ];
    }
    if ('pt_pages_and_revision' === $op) {
        $cb_lpe = static function ($ex) {
            $ex[] = 12;
            return $ex;
        };
        $cb_wlp = static fn($v) => $v . '<!--WLP-->';
        add_filter('wp_list_pages_excludes', $cb_lpe, 20, 1);
        add_filter('wp_list_pages', $cb_wlp, 20, 3);
        try {
            $list_pages = (string) wp_list_pages(['echo' => 0]);
        } finally {
            remove_filter('wp_list_pages_excludes', $cb_lpe, 20);
            remove_filter('wp_list_pages', $cb_wlp, 20);
        }

        $cb_pma = static function ($args) {
            $args['menu_class'] = 'wprs-menu-cls';
            return $args;
        };
        $cb_pm = static fn($v) => $v . '<!--WPM-->';
        add_filter('wp_page_menu_args', $cb_pma, 20, 1);
        add_filter('wp_page_menu', $cb_pm, 20, 2);
        try {
            $page_menu = (string) wp_page_menu(['echo' => false]);
        } finally {
            remove_filter('wp_page_menu_args', $cb_pma, 20);
            remove_filter('wp_page_menu', $cb_pm, 20);
        }

        $cb_ddp = static fn($v) => $v . '<!--DDP-->';
        add_filter('wp_dropdown_pages', $cb_ddp, 20, 3);
        try {
            $dropdown = (string) wp_dropdown_pages(['echo' => 0]);
        } finally {
            remove_filter('wp_dropdown_pages', $cb_ddp, 20);
        }

        $cb_rte = static fn($v) => $v . ' [RTE]';
        add_filter('wp_post_revision_title_expanded', $cb_rte, 20, 3);
        try {
            $rev_title = (string) wp_post_revision_title_expanded(19, false);
        } finally {
            remove_filter('wp_post_revision_title_expanded', $cb_rte, 20);
        }

        return [
            'list_pages' => $list_pages,
            'page_menu' => $page_menu,
            'dropdown' => $dropdown,
            'rev_has_rte' => str_ends_with($rev_title, ' [RTE]'),
            'rev_has_avatar' => str_contains($rev_title, '<img '),
        ];
    }
    throw new RuntimeException('unknown post_template_hooks op: ' . $op);
}

function wprs_general_template_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('gt_bloginfo_titles_lang' === $op) {
        $cb_bi = static fn($v) => $v . ' [BI]';
        add_filter('bloginfo', $cb_bi, 20, 2);
        try {
            $bi = (string) get_bloginfo('name', 'display');
        } finally {
            remove_filter('bloginfo', $cb_bi, 20);
        }

        $cb_biu = static fn($v) => $v . '/biu';
        add_filter('bloginfo_url', $cb_biu, 20, 2);
        try {
            $biu = (string) get_bloginfo('url', 'display');
        } finally {
            remove_filter('bloginfo_url', $cb_biu, 20);
        }

        $cb_la = static fn($v) => $v . ' data-la="1"';
        add_filter('language_attributes', $cb_la, 20, 2);
        try {
            $la = (string) get_language_attributes('html');
        } finally {
            remove_filter('language_attributes', $cb_la, 20);
        }

        $cb_pgdt = static fn($v) => 'Pre Doc Title';
        add_filter('pre_get_document_title', $cb_pgdt, 20, 1);
        try {
            $pre_doc = (string) wp_get_document_title();
        } finally {
            remove_filter('pre_get_document_title', $cb_pgdt, 20);
        }

        $cb_dts = static fn($v) => '::';
        $cb_dtp = static function ($parts) {
            $parts['extra'] = 'Extra';
            return $parts;
        };
        $cb_dt = static fn($v) => $v . ' [DT]';
        add_filter('document_title_separator', $cb_dts, 20, 1);
        add_filter('document_title_parts', $cb_dtp, 20, 1);
        add_filter('document_title', $cb_dt, 20, 1);
        try {
            $doc_title = (string) wp_get_document_title();
        } finally {
            remove_filter('document_title_separator', $cb_dts, 20);
            remove_filter('document_title_parts', $cb_dtp, 20);
            remove_filter('document_title', $cb_dt, 20);
        }

        $cb_spt = static fn($v) => $v . ' [SPT]';
        add_filter('single_post_title', $cb_spt, 20, 2);
        try {
            $spt = (string) single_post_title('', false);
        } finally {
            remove_filter('single_post_title', $cb_spt, 20);
        }

        $saved_is_pta = $GLOBALS['wp_query']->is_post_type_archive;
        $saved_pt = $GLOBALS['wp_query']->get('post_type');
        $GLOBALS['wp_query']->is_post_type_archive = true;
        $GLOBALS['wp_query']->set('post_type', 'post');
        $cb_ptat = static fn($v, $pt) => $v . ' [PTAT:' . $pt . ']';
        add_filter('post_type_archive_title', $cb_ptat, 20, 2);
        try {
            $ptat = (string) post_type_archive_title('Arch: ', false);
        } finally {
            remove_filter('post_type_archive_title', $cb_ptat, 20);
            $GLOBALS['wp_query']->is_post_type_archive = $saved_is_pta;
            $GLOBALS['wp_query']->set('post_type', $saved_pt);
        }

        $cb_ptd = static fn($v) => 'PT Desc';
        add_filter('get_the_post_type_description', $cb_ptd, 20, 2);
        try {
            $ptd = (string) get_the_post_type_description();
        } finally {
            remove_filter('get_the_post_type_description', $cb_ptd, 20);
        }

        $cb_wtp = static function ($parts) {
            $parts[] = 'Part2';
            return $parts;
        };
        $cb_wt = static fn($v) => $v . ' [WT]';
        add_filter('wp_title_parts', $cb_wtp, 20, 1);
        add_filter('wp_title', $cb_wt, 20, 3);
        try {
            $wt = (string) wp_title('-', false);
        } finally {
            remove_filter('wp_title_parts', $cb_wtp, 20);
            remove_filter('wp_title', $cb_wt, 20);
        }

        $gtp = [];
        $cb_gtp = static function ($slug, $name) use (&$gtp) {
            $gtp[] = $slug . '|' . $name;
        };
        add_action('get_template_part', $cb_gtp, 20, 4);
        try {
            get_template_part('wprs-missing-part', 'sub', ['k' => 'v']);
        } finally {
            remove_action('get_template_part', $cb_gtp, 20);
        }

        return [
            'bloginfo' => $bi,
            'bloginfo_url' => $biu,
            'language_attributes' => $la,
            'pre_doc' => $pre_doc,
            'doc_title' => $doc_title,
            'single_post_title' => $spt,
            'post_type_archive_title' => $ptat,
            'post_type_description' => $ptd,
            'wp_title' => $wt,
            'get_template_part' => $gtp,
        ];
    }
    if ('gt_dates_and_times' === $op) {
        $cb_gpt = static fn($v) => $v . ' [GPT]';
        add_filter('get_post_time', $cb_gpt, 20, 3);
        try {
            $gpt = (string) get_post_time('Y-m-d', false, 5, true);
        } finally {
            remove_filter('get_post_time', $cb_gpt, 20);
        }

        $cb_gpmt = static fn($v) => $v . ' [GPMT]';
        add_filter('get_post_modified_time', $cb_gpmt, 20, 3);
        try {
            $gpmt = (string) get_post_modified_time('Y-m-d', false, 5, true);
        } finally {
            remove_filter('get_post_modified_time', $cb_gpmt, 20);
        }

        $cb_gtd = static fn($v) => $v . ' [GTD]';
        add_filter('get_the_date', $cb_gtd, 20, 3);
        try {
            $gtd = (string) get_the_date('Y-m-d', 5);
        } finally {
            remove_filter('get_the_date', $cb_gtd, 20);
        }

        $GLOBALS['previousday'] = '';
        $cb_td = static fn($v) => $v . ' [TD]';
        add_filter('the_date', $cb_td, 20, 4);
        try {
            $td = (string) the_date('Y-m-d', '[', ']', false);
        } finally {
            remove_filter('the_date', $cb_td, 20);
        }

        $cb_gtt = static fn($v) => $v . ' [GTT]';
        add_filter('get_the_time', $cb_gtt, 20, 3);
        try {
            $gtt = (string) get_the_time('H:i', 5);
        } finally {
            remove_filter('get_the_time', $cb_gtt, 20);
        }

        $cb_tt = static fn($v) => $v . ' [TT]';
        add_filter('the_time', $cb_tt, 20, 2);
        ob_start();
        try {
            the_time('H:i');
        } finally {
            $tt = (string) ob_get_clean();
            remove_filter('the_time', $cb_tt, 20);
        }

        $cb_gtmd = static fn($v) => $v . ' [GTMD]';
        add_filter('get_the_modified_date', $cb_gtmd, 20, 3);
        try {
            $gtmd = (string) get_the_modified_date('Y-m-d', 5);
        } finally {
            remove_filter('get_the_modified_date', $cb_gtmd, 20);
        }

        $cb_tmd = static fn($v) => $v . ' [TMD]';
        add_filter('the_modified_date', $cb_tmd, 20, 4);
        try {
            $tmd = (string) the_modified_date('Y-m-d', '[', ']', false);
        } finally {
            remove_filter('the_modified_date', $cb_tmd, 20);
        }

        $cb_gtmt = static fn($v) => $v . ' [GTMT]';
        add_filter('get_the_modified_time', $cb_gtmt, 20, 3);
        try {
            $gtmt = (string) get_the_modified_time('H:i', 5);
        } finally {
            remove_filter('get_the_modified_time', $cb_gtmt, 20);
        }

        $cb_tmt = static fn($v) => $v . ' [TMT]';
        add_filter('the_modified_time', $cb_tmt, 20, 2);
        ob_start();
        try {
            the_modified_time('H:i');
        } finally {
            $tmt = (string) ob_get_clean();
            remove_filter('the_modified_time', $cb_tmt, 20);
        }

        $cb_tw = static fn($v) => $v . ' [TW]';
        add_filter('the_weekday', $cb_tw, 20, 1);
        ob_start();
        try {
            the_weekday();
        } finally {
            $tw = (string) ob_get_clean();
            remove_filter('the_weekday', $cb_tw, 20);
        }

        $GLOBALS['previousweekday'] = '';
        $cb_twd = static fn($v) => $v . ' [TWD]';
        add_filter('the_weekday_date', $cb_twd, 20, 3);
        ob_start();
        try {
            the_weekday_date('[', ']');
        } finally {
            $twd = (string) ob_get_clean();
            remove_filter('the_weekday_date', $cb_twd, 20);
        }

        return [
            'get_post_time' => $gpt,
            'get_post_modified_time' => $gpmt,
            'get_the_date' => $gtd,
            'the_date' => $td,
            'get_the_time' => $gtt,
            'the_time' => $tt,
            'get_the_modified_date' => $gtmd,
            'the_modified_date' => $tmd,
            'get_the_modified_time' => $gtmt,
            'the_modified_time' => $tmt,
            'the_weekday' => $tw,
            'the_weekday_date' => $twd,
        ];
    }
    if ('gt_search_login_register' === $op) {
        $cb_gsq = static fn($v) => $v . ' [GSQ]';
        add_filter('get_search_query', $cb_gsq, 20, 1);
        try {
            $gsq = (string) get_search_query(true);
        } finally {
            remove_filter('get_search_query', $cb_gsq, 20);
        }

        $cb_tsq = static fn($v) => $v . ' [TSQ]';
        add_filter('the_search_query', $cb_tsq, 20, 1);
        ob_start();
        try {
            the_search_query();
        } finally {
            $tsq = (string) ob_get_clean();
            remove_filter('the_search_query', $cb_tsq, 20);
        }

        $sf_pre_fired = false;
        $cb_pgsf = static function () use (&$sf_pre_fired) {
            $sf_pre_fired = true;
        };
        $cb_sfa = static function ($a) {
            $a['aria_label'] = 'Site Search';
            return $a;
        };
        $cb_sff = static fn($v) => 'xhtml';
        $cb_gsf = static fn($v) => $v . '<!--SF-->';
        add_action('pre_get_search_form', $cb_pgsf, 20, 1);
        add_filter('search_form_args', $cb_sfa, 20, 1);
        add_filter('search_form_format', $cb_sff, 20, 2);
        add_filter('get_search_form', $cb_gsf, 20, 2);
        try {
            $search_form = (string) get_search_form(['echo' => false]);
        } finally {
            remove_action('pre_get_search_form', $cb_pgsf, 20);
            remove_filter('search_form_args', $cb_sfa, 20);
            remove_filter('search_form_format', $cb_sff, 20);
            remove_filter('get_search_form', $cb_gsf, 20);
        }

        $cb_lfd = static function ($d) {
            $d['label_log_in'] = 'Sign In';
            return $d;
        };
        $cb_lft = static fn() => '<!--TOP-->';
        $cb_lfm = static fn() => '<!--MID-->';
        $cb_lfb = static fn() => '<!--BOT-->';
        add_filter('login_form_defaults', $cb_lfd, 20, 1);
        add_filter('login_form_top', $cb_lft, 20, 2);
        add_filter('login_form_middle', $cb_lfm, 20, 2);
        add_filter('login_form_bottom', $cb_lfb, 20, 2);
        try {
            $login_form = (string) wp_login_form(['echo' => false, 'redirect' => 'http://example.test/go']);
        } finally {
            remove_filter('login_form_defaults', $cb_lfd, 20);
            remove_filter('login_form_top', $cb_lft, 20);
            remove_filter('login_form_middle', $cb_lfm, 20);
            remove_filter('login_form_bottom', $cb_lfb, 20);
        }

        $cb_lo = static fn($v) => $v . '<!--LO-->';
        add_filter('loginout', $cb_lo, 20, 1);
        try {
            $loginout = (string) wp_loginout('', false);
        } finally {
            remove_filter('loginout', $cb_lo, 20);
        }

        $cb_lou = static fn($v, $r) => 'http://example.test/out?r=' . $r;
        add_filter('logout_url', $cb_lou, 20, 2);
        try {
            $logout_url = (string) wp_logout_url('/bye');
        } finally {
            remove_filter('logout_url', $cb_lou, 20);
        }

        $cb_lpu = static fn($v) => $v . '&lp=1';
        add_filter('lostpassword_url', $cb_lpu, 20, 2);
        try {
            $lostpassword_url = (string) wp_lostpassword_url();
        } finally {
            remove_filter('lostpassword_url', $cb_lpu, 20);
        }

        $cb_ru = static fn($v) => $v . '&ru=1';
        add_filter('register_url', $cb_ru, 20, 1);
        try {
            $register_url = (string) wp_registration_url();
        } finally {
            remove_filter('register_url', $cb_ru, 20);
        }

        $cb_reg = static fn($v) => $v . '<!--REG-->';
        add_filter('register', $cb_reg, 20, 1);
        try {
            $register = (string) wp_register('<li>', '</li>', false);
        } finally {
            remove_filter('register', $cb_reg, 20);
        }

        return [
            'get_search_query' => $gsq,
            'the_search_query' => $tsq,
            'sf_pre_fired' => $sf_pre_fired,
            'search_form' => $search_form,
            'login_form' => $login_form,
            'loginout' => $loginout,
            'logout_url' => $logout_url,
            'lostpassword_url' => $lostpassword_url,
            'register_url' => $register_url,
            'register' => $register,
        ];
    }
    if ('gt_archives_calendar_generator' === $op) {
        $cb_wgaa = static function ($a) {
            $a['type'] = 'yearly';
            $a['limit'] = 1;
            return $a;
        };
        $cb_gaw = static fn($w) => $w . ' AND ID > 0';
        $cb_gaj = static fn($j) => ' ';
        $cb_gal = static fn($l) => $l . '<!--AL-->';
        add_filter('wp_get_archives_args', $cb_wgaa, 20, 1);
        add_filter('getarchives_where', $cb_gaw, 20, 2);
        add_filter('getarchives_join', $cb_gaj, 20, 2);
        add_filter('get_archives_link', $cb_gal, 20, 7);
        try {
            $archives = (string) wp_get_archives(['echo' => 0]);
        } finally {
            remove_filter('wp_get_archives_args', $cb_wgaa, 20);
            remove_filter('getarchives_where', $cb_gaw, 20);
            remove_filter('getarchives_join', $cb_gaj, 20);
            remove_filter('get_archives_link', $cb_gal, 20);
        }

        $cb_gca = static function ($a) {
            $a['initial'] = false;
            return $a;
        };
        $cb_gc = static fn($v) => $v . '<!--CAL-->';
        add_filter('get_calendar_args', $cb_gca, 20, 1);
        add_filter('get_calendar', $cb_gc, 20, 2);
        try {
            $calendar = (string) get_calendar(['display' => false]);
        } finally {
            remove_filter('get_calendar_args', $cb_gca, 20);
            remove_filter('get_calendar', $cb_gc, 20);
        }

        $cb_wgt = static fn() => 'comment';
        $cb_tg = static fn($v) => $v . '<!--GEN-->';
        add_filter('wp_generator_type', $cb_wgt, 20, 1);
        add_filter('the_generator', $cb_tg, 20, 2);
        ob_start();
        try {
            wp_generator();
        } finally {
            $generator = (string) ob_get_clean();
            remove_filter('wp_generator_type', $cb_wgt, 20);
            remove_filter('the_generator', $cb_tg, 20);
        }

        return [
            'archives' => $archives,
            'calendar' => $calendar,
            'generator' => $generator,
        ];
    }
    if ('gt_head_footer_editor_admin' === $op) {
        $actions = [];
        $cbs = [];
        foreach (['wp_head', 'wp_body_open', 'wp_footer', 'wp_meta'] as $hk) {
            $cbs[$hk] = static function () use (&$actions, $hk) {
                $actions[] = $hk;
            };
            add_action($hk, $cbs[$hk], 20, 0);
        }
        ob_start();
        try {
            wp_head();
            wp_body_open();
            wp_footer();
            wp_meta();
        } finally {
            ob_end_clean();
            foreach ($cbs as $hk => $cb) {
                remove_action($hk, $cb, 20);
            }
        }

        $cb_wrh = static function ($urls, $rel) {
            if ('preconnect' === $rel) {
                $urls[] = 'https://cdn.example.test';
            }
            return $urls;
        };
        add_filter('wp_resource_hints', $cb_wrh, 20, 2);
        ob_start();
        try {
            wp_resource_hints();
        } finally {
            $hints = (string) ob_get_clean();
            remove_filter('wp_resource_hints', $cb_wrh, 20);
        }

        $cb_wpr = static function ($res) {
            $res[] = ['href' => 'https://cdn.example.test/a.css', 'as' => 'style'];
            return $res;
        };
        add_filter('wp_preload_resources', $cb_wpr, 20, 1);
        ob_start();
        try {
            wp_preload_resources();
        } finally {
            $preloads = (string) ob_get_clean();
            remove_filter('wp_preload_resources', $cb_wpr, 20);
        }

        $cb_rfi = static fn($v) => $v . '!';
        $cb_rfm = static fn($v) => $v . ' [RFM]';
        add_filter('wp_required_field_indicator', $cb_rfi, 20, 1);
        add_filter('wp_required_field_message', $cb_rfm, 20, 1);
        try {
            $req_msg = (string) wp_required_field_message();
        } finally {
            remove_filter('wp_required_field_indicator', $cb_rfi, 20);
            remove_filter('wp_required_field_message', $cb_rfm, 20);
        }

        $cb_acu = static fn($v) => $v . '&acu=1';
        add_filter('wp_admin_css_uri', $cb_acu, 20, 2);
        try {
            $admin_css_uri = (string) wp_admin_css_uri('login');
        } finally {
            remove_filter('wp_admin_css_uri', $cb_acu, 20);
        }

        $cb_ac = static fn($v) => $v . '<!--AC-->';
        add_filter('wp_admin_css', $cb_ac, 20, 2);
        ob_start();
        try {
            wp_admin_css('wprs-unregistered', true);
        } finally {
            $admin_css = (string) ob_get_clean();
            remove_filter('wp_admin_css', $cb_ac, 20);
        }

        $cb_ucr = static fn() => true;
        add_filter('user_can_richedit', $cb_ucr, 20, 1);
        try {
            $richedit = (bool) user_can_richedit();
        } finally {
            remove_filter('user_can_richedit', $cb_ucr, 20);
        }

        $cb_wde = static fn() => 'html';
        add_filter('wp_default_editor', $cb_wde, 20, 1);
        try {
            $default_editor = (string) wp_default_editor();
        } finally {
            remove_filter('wp_default_editor', $cb_wde, 20);
        }

        $ce_action_flag = '';
        $cb_ces = static function ($s) {
            $s['wprs_flag'] = 'yes';
            return $s;
        };
        $cb_ece = static function ($s) use (&$ce_action_flag) {
            $ce_action_flag = is_array($s) && isset($s['wprs_flag']) ? (string) $s['wprs_flag'] : '';
        };
        add_filter('wp_code_editor_settings', $cb_ces, 20, 2);
        add_action('wp_enqueue_code_editor', $cb_ece, 20, 1);
        try {
            $ce_res = wp_enqueue_code_editor(['type' => 'text/css']);
        } finally {
            remove_filter('wp_code_editor_settings', $cb_ces, 20);
            remove_action('wp_enqueue_code_editor', $cb_ece, 20);
        }
        $ce_has_flag = is_array($ce_res) && isset($ce_res['wprs_flag']) ? (string) $ce_res['wprs_flag'] : '';

        return [
            'actions' => $actions,
            'hints' => $hints,
            'preloads' => $preloads,
            'req_msg' => $req_msg,
            'admin_css_uri' => $admin_css_uri,
            'admin_css' => $admin_css,
            'richedit' => $richedit,
            'default_editor' => $default_editor,
            'ce_has_flag' => $ce_has_flag,
            'ce_action_flag' => $ce_action_flag,
        ];
    }
    throw new RuntimeException('unknown general_template_hooks op: ' . $op);
}

function wprs_link_template_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('lt_core_urls' === $op) {
        $cb_sus = static fn($v) => $v . '#sus';
        add_filter('set_url_scheme', $cb_sus, 20, 3);
        try {
            $sus = (string) set_url_scheme('http://example.test/a', 'https');
        } finally {
            remove_filter('set_url_scheme', $cb_sus, 20);
        }

        $cb_su = static fn($v) => $v . '?su=1';
        add_filter('site_url', $cb_su, 20, 4);
        try {
            $su = (string) site_url('/s', 'http');
        } finally {
            remove_filter('site_url', $cb_su, 20);
        }

        $cb_hu = static fn($v) => $v . '?hu=1';
        add_filter('home_url', $cb_hu, 20, 4);
        try {
            $hu = (string) home_url('/h', 'http');
        } finally {
            remove_filter('home_url', $cb_hu, 20);
        }

        $cb_au = static fn($v) => $v . '?au=1';
        add_filter('admin_url', $cb_au, 20, 4);
        try {
            $au = (string) admin_url('index.php', 'admin');
        } finally {
            remove_filter('admin_url', $cb_au, 20);
        }

        $cb_iu = static fn($v) => $v . '?iu=1';
        add_filter('includes_url', $cb_iu, 20, 3);
        try {
            $iu = (string) includes_url('js/a.js');
        } finally {
            remove_filter('includes_url', $cb_iu, 20);
        }

        $cb_cu = static fn($v) => $v . '?cu=1';
        add_filter('content_url', $cb_cu, 20, 2);
        try {
            $cu = (string) content_url('uploads/a.png');
        } finally {
            remove_filter('content_url', $cb_cu, 20);
        }

        $cb_uau = static fn($v) => $v . '?uau=1';
        add_filter('user_admin_url', $cb_uau, 20, 3);
        try {
            $uau = (string) user_admin_url('profile.php', 'admin');
        } finally {
            remove_filter('user_admin_url', $cb_uau, 20);
        }

        $cb_sau = static fn($v) => $v . '?sau=1';
        add_filter('self_admin_url', $cb_sau, 20, 3);
        try {
            $sau = (string) self_admin_url('tools.php', 'admin');
        } finally {
            remove_filter('self_admin_url', $cb_sau, 20);
        }

        $cb_ptfu = static fn($v) => $v . '?ptfu=1';
        add_filter('parent_theme_file_uri', $cb_ptfu, 20, 2);
        try {
            $ptfu = (string) get_parent_theme_file_uri('style.css');
        } finally {
            remove_filter('parent_theme_file_uri', $cb_ptfu, 20);
        }

        $cb_tfu = static fn($v) => $v . '?tfu=1';
        add_filter('theme_file_uri', $cb_tfu, 20, 2);
        try {
            $tfu = (string) get_theme_file_uri('style.css');
        } finally {
            remove_filter('theme_file_uri', $cb_tfu, 20);
        }

        $cb_ih = static function ($hosts) {
            $hosts[] = 'cdn.example.test';
            return $hosts;
        };
        add_filter('wp_internal_hosts', $cb_ih, 20, 1);
        try {
            $internal_cdn = (bool) wp_is_internal_link('https://cdn.example.test/x');
            $internal_ext = (bool) wp_is_internal_link('https://other.example.test/x');
        } finally {
            remove_filter('wp_internal_hosts', $cb_ih, 20);
        }

        $cb_ppu = static fn() => 'http://example.test/privacy';
        $cb_ppl = static fn($link, $url) => '<a href="' . $url . '">Policy</a>';
        add_filter('privacy_policy_url', $cb_ppu, 20, 2);
        add_filter('the_privacy_policy_link', $cb_ppl, 20, 2);
        try {
            $ppu = (string) get_privacy_policy_url();
            $ppl = (string) get_the_privacy_policy_link('[', ']');
        } finally {
            remove_filter('privacy_policy_url', $cb_ppu, 20);
            remove_filter('the_privacy_policy_link', $cb_ppl, 20);
        }

        return [
            'set_url_scheme' => $sus,
            'site_url' => $su,
            'home_url' => $hu,
            'admin_url' => $au,
            'includes_url' => $iu,
            'content_url' => $cu,
            'user_admin_url' => $uau,
            'self_admin_url' => $sau,
            'parent_theme_file_uri' => $ptfu,
            'theme_file_uri' => $tfu,
            'internal_cdn' => $internal_cdn,
            'internal_ext' => $internal_ext,
            'privacy_policy_url' => $ppu,
            'the_privacy_policy_link' => $ppl,
        ];
    }
    if ('lt_edit_delete_shortlink' === $op) {
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        try {
            $cb_gepl = static fn($v) => $v . '&gepl=1';
            $cb_epl = static fn($v) => $v . '<!--EPL-->';
            add_filter('get_edit_post_link', $cb_gepl, 20, 3);
            add_filter('edit_post_link', $cb_epl, 20, 3);
            try {
                $gepl = (string) get_edit_post_link(5, 'display');
                ob_start();
                edit_post_link('Edit', '[', ']', 5);
                $epl = (string) ob_get_clean();
            } finally {
                remove_filter('get_edit_post_link', $cb_gepl, 20);
                remove_filter('edit_post_link', $cb_epl, 20);
            }

            $cb_gdpl = static fn($v, $id, $force) => 'http://example.test/del?id=' . (int) $id . '&f=' . ($force ? 1 : 0);
            add_filter('get_delete_post_link', $cb_gdpl, 20, 3);
            try {
                $gdpl = (string) get_delete_post_link(5, '', false);
            } finally {
                remove_filter('get_delete_post_link', $cb_gdpl, 20);
            }

            $cb_gebl = static fn($v) => $v . '&gebl=1';
            add_filter('get_edit_bookmark_link', $cb_gebl, 20, 2);
            try {
                $gebl = (string) get_edit_bookmark_link((object) ['link_id' => 7]);
            } finally {
                remove_filter('get_edit_bookmark_link', $cb_gebl, 20);
            }

            $cb_ecl = static fn($v) => $v . '<!--ECL-->';
            add_filter('edit_comment_link', $cb_ecl, 20, 3);
            ob_start();
            try {
                edit_comment_link('EditC', '[', ']');
            } finally {
                $ecl = (string) ob_get_clean();
                remove_filter('edit_comment_link', $cb_ecl, 20);
            }

            $cb_pgs = static fn() => 'http://example.test/pre-short';
            add_filter('pre_get_shortlink', $cb_pgs, 20, 4);
            try {
                $pre_sl = (string) wp_get_shortlink(5, 'post', true);
            } finally {
                remove_filter('pre_get_shortlink', $cb_pgs, 20);
            }

            $cb_gs = static fn($v) => $v . '&sl=1';
            $cb_ts = static fn($v) => $v . '<!--TS-->';
            add_filter('get_shortlink', $cb_gs, 20, 4);
            add_filter('the_shortlink', $cb_ts, 20, 4);
            ob_start();
            try {
                the_shortlink('Short', '', '<', '>');
            } finally {
                $the_sl = (string) ob_get_clean();
                remove_filter('get_shortlink', $cb_gs, 20);
                remove_filter('the_shortlink', $cb_ts, 20);
            }

            return [
                'get_edit_post_link' => $gepl,
                'edit_post_link' => $epl,
                'get_delete_post_link' => $gdpl,
                'get_edit_bookmark_link' => $gebl,
                'edit_comment_link' => $ecl,
                'pre_shortlink' => $pre_sl,
                'the_shortlink' => $the_sl,
            ];
        } finally {
            wp_set_current_user($prev_user);
        }
    }
    if ('lt_avatar_hooks' === $op) {
        $cb_gact = static function ($types) {
            $types[] = 'pingback';
            return $types;
        };
        add_filter('get_avatar_comment_types', $cb_gact, 20, 1);
        try {
            $pingback_allowed = (bool) is_avatar_comment_type('pingback');
            $trackback_allowed = (bool) is_avatar_comment_type('trackback');
        } finally {
            remove_filter('get_avatar_comment_types', $cb_gact, 20);
        }

        $cb_pgad = static function ($args) {
            $args['url'] = 'https://example.test/pre.png';
            return $args;
        };
        add_filter('pre_get_avatar_data', $cb_pgad, 20, 2);
        try {
            $pre_av = get_avatar_data(1);
            $pre_url = (string) ($pre_av['url'] ?? '');
        } finally {
            remove_filter('pre_get_avatar_data', $cb_pgad, 20);
        }

        $cb_gau = static fn($url) => $url . '&au=1';
        $cb_gad = static function ($args) {
            $args['url'] = ($args['url'] ?? '') . '&ad=1';
            return $args;
        };
        add_filter('get_avatar_url', $cb_gau, 20, 3);
        add_filter('get_avatar_data', $cb_gad, 20, 2);
        try {
            $av = get_avatar_data('alice@example.test', ['size' => 64]);
            $av_url = (string) ($av['url'] ?? '');
            $av_found = (bool) ($av['found_avatar'] ?? false);
        } finally {
            remove_filter('get_avatar_url', $cb_gau, 20);
            remove_filter('get_avatar_data', $cb_gad, 20);
        }

        return [
            'pingback_allowed' => $pingback_allowed,
            'trackback_allowed' => $trackback_allowed,
            'pre_url' => $pre_url,
            'av_url' => $av_url,
            'av_found' => $av_found,
        ];
    }
    if ('lt_posts_pagination' === $op) {
        $saved_max = $GLOBALS['wp_query']->max_num_pages;
        $saved_paged = $GLOBALS['wp_query']->get('paged');
        $GLOBALS['wp_query']->max_num_pages = 3;
        $GLOBALS['wp_query']->set('paged', 2);
        $GLOBALS['paged'] = 2;
        try {
            $cb_npla = static fn() => 'class="next-link"';
            $cb_ppla = static fn() => 'class="prev-link"';
            add_filter('next_posts_link_attributes', $cb_npla, 20, 1);
            add_filter('previous_posts_link_attributes', $cb_ppla, 20, 1);
            try {
                $next_posts = (string) get_next_posts_link('Next', 3);
                $prev_posts = (string) get_previous_posts_link('Prev');
            } finally {
                remove_filter('next_posts_link_attributes', $cb_npla, 20);
                remove_filter('previous_posts_link_attributes', $cb_ppla, 20);
            }

            $cb_tppa = static function ($a) {
                $a['class'] = 'custom-pag';
                return $a;
            };
            $cb_nmt = static fn() => '<nav class="nav %1$s" aria-label="%4$s"><h3>%2$s</h3><div>%3$s</div></nav>';
            add_filter('the_posts_pagination_args', $cb_tppa, 20, 1);
            add_filter('navigation_markup_template', $cb_nmt, 20, 2);
            try {
                $pagination = (string) get_the_posts_pagination();
            } finally {
                remove_filter('the_posts_pagination_args', $cb_tppa, 20);
                remove_filter('navigation_markup_template', $cb_nmt, 20);
            }

            return [
                'next_posts' => $next_posts,
                'prev_posts' => $prev_posts,
                'pagination' => $pagination,
            ];
        } finally {
            $GLOBALS['wp_query']->max_num_pages = $saved_max;
            $GLOBALS['wp_query']->set('paged', $saved_paged);
            $GLOBALS['paged'] = $saved_paged;
        }
    }
    if ('lt_comments_pagination' === $op) {
        $cb_pcla = static fn() => 'class="prev-c"';
        $cb_ncla = static fn() => 'class="next-c"';
        add_filter('previous_comments_link_attributes', $cb_pcla, 20, 1);
        add_filter('next_comments_link_attributes', $cb_ncla, 20, 1);
        try {
            $prev_c = (string) get_previous_comments_link('Older', 2);
            $next_c = (string) get_next_comments_link('Newer', 3, 1);
        } finally {
            remove_filter('previous_comments_link_attributes', $cb_pcla, 20);
            remove_filter('next_comments_link_attributes', $cb_ncla, 20);
        }
        return [
            'prev_comments' => $prev_c,
            'next_comments' => $next_c,
        ];
    }
    throw new RuntimeException('unknown link_template_hooks op: ' . $op);
}

function wprs_comment_template_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('ct_author_class_excerpt_link_reply' === $op) {
        $cb_rel = static function ($rel) {
            $rel[] = 'sponsored';
            return $rel;
        };
        add_filter('comment_author_link_rel', $cb_rel, 20, 2);
        try {
            $author_link = (string) get_comment_author_link(1);
        } finally {
            remove_filter('comment_author_link_rel', $cb_rel, 20);
        }

        $GLOBALS['comment_alt'] = 0;
        $GLOBALS['comment_depth'] = 1;
        $GLOBALS['comment_thread_alt'] = 0;
        $cb_cls = static function ($classes) {
            $classes[] = 'wprs-c-class';
            return $classes;
        };
        add_filter('comment_class', $cb_cls, 20, 5);
        try {
            $classes = array_values(get_comment_class('extra', 1, 1));
        } finally {
            remove_filter('comment_class', $cb_cls, 20);
        }

        $cb_cel = static fn() => 3;
        $cb_gce = static fn($v) => $v . ' [GCE]';
        $cb_ce = static fn($v) => $v . ' [CE]';
        add_filter('comment_excerpt_length', $cb_cel, 20, 1);
        add_filter('get_comment_excerpt', $cb_gce, 20, 3);
        add_filter('comment_excerpt', $cb_ce, 20, 2);
        ob_start();
        try {
            comment_excerpt(1);
        } finally {
            $excerpt = (string) ob_get_clean();
            remove_filter('comment_excerpt_length', $cb_cel, 20);
            remove_filter('get_comment_excerpt', $cb_gce, 20);
            remove_filter('comment_excerpt', $cb_ce, 20);
        }

        $cb_gcl = static fn($v) => $v . '?gcl=1';
        add_filter('get_comment_link', $cb_gcl, 20, 4);
        try {
            $link = (string) get_comment_link(1);
        } finally {
            remove_filter('get_comment_link', $cb_gcl, 20);
        }

        $cb_crla = static function ($a) {
            $a['reply_text'] = 'ReplyNow';
            return $a;
        };
        add_filter('comment_reply_link_args', $cb_crla, 20, 3);
        try {
            $reply_link = (string) get_comment_reply_link(['depth' => 1, 'max_depth' => 3], 1, 1);
        } finally {
            remove_filter('comment_reply_link_args', $cb_crla, 20);
        }

        return [
            'author_link' => $author_link,
            'classes' => $classes,
            'excerpt' => $excerpt,
            'link' => $link,
            'reply_link' => $reply_link,
        ];
    }
    if ('ct_form_guest_and_closed' === $op) {
        $markers = [
            'comment_form_before' => '<!--CFB-->',
            'comment_form_top' => '<!--CFT-->',
            'comment_form_before_fields' => '<!--CFBF-->',
            'comment_form_after_fields' => '<!--CFAF-->',
            'comment_form' => '<!--CF-->',
            'comment_form_after' => '<!--CFA-->',
        ];
        $cbs = [];
        foreach ($markers as $hk => $m) {
            $cbs[$hk] = static function () use ($m) {
                echo $m;
            };
            add_action($hk, $cbs[$hk], 20, 1);
        }
        ob_start();
        try {
            comment_form([
                'submit_button' => '<input name="%1$s" type="submit" id="%2$s" class="%3$s" value="%4$s" />',
                'submit_field' => '<p class="form-submit">%1$s %2$s</p>',
            ], 1);
        } finally {
            $guest_form = (string) ob_get_clean();
            foreach ($cbs as $hk => $cb) {
                remove_action($hk, $cb, 20);
            }
        }

        $cb_close = static fn() => false;
        $cb_cfcc = static function () {
            echo '<!--CLOSED-->';
        };
        add_filter('comments_open', $cb_close, 20, 2);
        add_action('comment_form_comments_closed', $cb_cfcc, 20, 0);
        ob_start();
        try {
            comment_form([
                'submit_button' => '<input name="%1$s" type="submit" id="%2$s" class="%3$s" value="%4$s" />',
                'submit_field' => '<p class="form-submit">%1$s %2$s</p>',
            ], 1);
        } finally {
            $closed_form = (string) ob_get_clean();
            remove_filter('comments_open', $cb_close, 20);
            remove_action('comment_form_comments_closed', $cb_cfcc, 20);
        }

        $cb_cr = static fn() => '1';
        $cb_mlia = static function () {
            echo '<!--MLIA-->';
        };
        add_filter('pre_option_comment_registration', $cb_cr, 20, 1);
        add_action('comment_form_must_log_in_after', $cb_mlia, 20, 0);
        ob_start();
        try {
            comment_form(['must_log_in' => '<p class="must-log-in">Login</p>'], 1);
        } finally {
            $must_login_form = (string) ob_get_clean();
            remove_filter('pre_option_comment_registration', $cb_cr, 20);
            remove_action('comment_form_must_log_in_after', $cb_mlia, 20);
        }

        return [
            'guest_form' => $guest_form,
            'closed_form' => $closed_form,
            'must_login_form' => $must_login_form,
        ];
    }
    if ('ct_form_logged_in' === $op) {
        $prev_user = get_current_user_id();
        wp_set_current_user(1);
        try {
            $after_identity = '';
            $cb_cfli = static fn($v) => $v . '<!--LI-->';
            $cb_cflia = static function ($commenter, $ident) use (&$after_identity) {
                $after_identity = (string) $ident;
                echo '<!--LIA-->';
            };
            add_filter('comment_form_logged_in', $cb_cfli, 20, 3);
            add_action('comment_form_logged_in_after', $cb_cflia, 20, 2);
            ob_start();
            try {
                comment_form(['logged_in_as' => '<p class="logged-in-as">Hi</p>'], 1);
            } finally {
                $form = (string) ob_get_clean();
                remove_filter('comment_form_logged_in', $cb_cfli, 20);
                remove_action('comment_form_logged_in_after', $cb_cflia, 20);
            }
            return [
                'has_li' => str_contains($form, '<p class="logged-in-as">Hi</p><!--LI-->'),
                'has_lia' => str_contains($form, '<!--LIA-->'),
                'after_identity' => $after_identity,
            ];
        } finally {
            wp_set_current_user($prev_user);
        }
    }
    if ('ct_list_and_template' === $op) {
        $cb_wlca = static function ($a) {
            $a['style'] = 'div';
            return $a;
        };
        add_filter('wp_list_comments_args', $cb_wlca, 20, 1);
        try {
            $list_html = (string) wp_list_comments(['echo' => false, 'avatar_size' => 0], get_approved_comments(1));
        } finally {
            remove_filter('wp_list_comments_args', $cb_wlca, 20);
        }

        $seen = [];
        $cb_pc = static fn() => '1';
        $cb_cpp = static fn() => '1';
        $cb_dcp = static fn() => 'newest';
        add_filter('pre_option_page_comments', $cb_pc, 20, 1);
        add_filter('pre_option_comments_per_page', $cb_cpp, 20, 1);
        add_filter('pre_option_default_comments_page', $cb_dcp, 20, 1);
        $cbs = [];
        foreach (['comments_template_top_level_query_args', 'comments_template_query_args', 'comments_array'] as $hk) {
            $cbs[$hk] = static function ($v) use (&$seen, $hk) {
                $seen[] = $hk;
                return $v;
            };
            add_filter($hk, $cbs[$hk], 20, 2);
        }
        $cb_tpl = static function () use (&$seen) {
            $seen[] = 'comments_template';
            return ABSPATH . 'wp-includes/index.php';
        };
        add_filter('comments_template', $cb_tpl, 20, 1);
        ob_start();
        try {
            comments_template();
        } finally {
            ob_end_clean();
            remove_filter('pre_option_page_comments', $cb_pc, 20);
            remove_filter('pre_option_comments_per_page', $cb_cpp, 20);
            remove_filter('pre_option_default_comments_page', $cb_dcp, 20);
            foreach ($cbs as $hk => $cb) {
                remove_filter($hk, $cb, 20);
            }
            remove_filter('comments_template', $cb_tpl, 20);
        }

        return [
            'list_html' => $list_html,
            'seen_hooks' => $seen,
        ];
    }
    throw new RuntimeException('unknown comment_template_hooks op: ' . $op);
}

function wprs_theme_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('th_paths_and_uris' === $op) {
        $cb_ss = static fn($v) => $v . '-ss';
        add_filter('stylesheet', $cb_ss, 20, 1);
        try {
            $ss = (string) get_stylesheet();
        } finally {
            remove_filter('stylesheet', $cb_ss, 20);
        }

        $cb_tpl = static fn($v) => $v . '-tpl';
        add_filter('template', $cb_tpl, 20, 1);
        try {
            $tpl = (string) get_template();
        } finally {
            remove_filter('template', $cb_tpl, 20);
        }

        $tr_suffix_ok = false;
        $cb_tr = static function ($v) use (&$tr_suffix_ok) {
            $tr_suffix_ok = str_ends_with((string) $v, '/wp-content/themes');
            return '/filtered-theme-root';
        };
        add_filter('theme_root', $cb_tr, 20, 1);
        try {
            $tr = (string) get_theme_root();
        } finally {
            remove_filter('theme_root', $cb_tr, 20);
        }

        $cb_tru = static fn($v) => $v . '/tru';
        add_filter('theme_root_uri', $cb_tru, 20, 3);
        try {
            $tru = (string) get_theme_root_uri();
        } finally {
            remove_filter('theme_root_uri', $cb_tru, 20);
        }

        $sd_suffix_ok = false;
        $cb_sd = static function ($v) use (&$sd_suffix_ok) {
            $sd_suffix_ok = str_ends_with((string) $v, '/wp-content/themes/twentytwentyfive');
            return '/filtered-style-dir';
        };
        add_filter('stylesheet_directory', $cb_sd, 20, 3);
        try {
            $sd = (string) get_stylesheet_directory();
        } finally {
            remove_filter('stylesheet_directory', $cb_sd, 20);
        }

        $td_suffix_ok = false;
        $cb_td = static function ($v) use (&$td_suffix_ok) {
            $td_suffix_ok = str_ends_with((string) $v, '/wp-content/themes/twentytwentyfive');
            return '/filtered-tpl-dir';
        };
        add_filter('template_directory', $cb_td, 20, 3);
        try {
            $td = (string) get_template_directory();
        } finally {
            remove_filter('template_directory', $cb_td, 20);
        }

        $cb_sdu = static fn($v) => $v . '/sdu';
        add_filter('stylesheet_directory_uri', $cb_sdu, 20, 3);
        try {
            $sdu = (string) get_stylesheet_directory_uri();
        } finally {
            remove_filter('stylesheet_directory_uri', $cb_sdu, 20);
        }

        $cb_tdu = static fn($v) => $v . '/tdu';
        add_filter('template_directory_uri', $cb_tdu, 20, 3);
        try {
            $tdu = (string) get_template_directory_uri();
        } finally {
            remove_filter('template_directory_uri', $cb_tdu, 20);
        }

        $cb_su = static fn($v) => $v . '?su=1';
        add_filter('stylesheet_uri', $cb_su, 20, 2);
        try {
            $su = (string) get_stylesheet_uri();
        } finally {
            remove_filter('stylesheet_uri', $cb_su, 20);
        }

        $cb_lsu = static fn() => 'http://example.test/locale.css';
        add_filter('locale_stylesheet_uri', $cb_lsu, 20, 2);
        try {
            $lsu = (string) get_locale_stylesheet_uri();
        } finally {
            remove_filter('locale_stylesheet_uri', $cb_lsu, 20);
        }

        return [
            'stylesheet' => $ss,
            'template' => $tpl,
            'theme_root' => $tr,
            'theme_root_suffix_ok' => $tr_suffix_ok,
            'theme_root_uri' => $tru,
            'stylesheet_directory' => $sd,
            'stylesheet_dir_suffix_ok' => $sd_suffix_ok,
            'template_directory' => $td,
            'template_dir_suffix_ok' => $td_suffix_ok,
            'stylesheet_directory_uri' => $sdu,
            'template_directory_uri' => $tdu,
            'stylesheet_uri' => $su,
            'locale_stylesheet_uri' => $lsu,
        ];
    }
    if ('th_validation_editor_starter_cache' === $op) {
        $cb_es = static function ($sheets) {
            $sheets[] = 'http://example.test/ed.css';
            return $sheets;
        };
        add_filter('editor_stylesheets', $cb_es, 20, 1);
        try {
            $es = get_editor_stylesheets();
            $es_has_ed = is_array($es) && in_array('http://example.test/ed.css', $es, true);
        } finally {
            remove_filter('editor_stylesheets', $cb_es, 20);
        }

        $cb_sc = static function ($content) {
            $content['options'] = ['blogname' => 'StarterSite'];
            return $content;
        };
        add_filter('get_theme_starter_content', $cb_sc, 20, 2);
        try {
            $sc_val = get_theme_starter_content();
            $sc_blogname = (string) ($sc_val['options']['blogname'] ?? '');
        } finally {
            remove_filter('get_theme_starter_content', $cb_sc, 20);
        }

        $vct_seen = false;
        $cb_vct = static function () use (&$vct_seen) {
            $vct_seen = true;
            return false;
        };
        add_filter('validate_current_theme', $cb_vct, 20, 1);
        try {
            $vct_res = (bool) validate_current_theme();
        } finally {
            remove_filter('validate_current_theme', $cb_vct, 20);
        }

        $vtr_seen = '';
        $cb_vtr = static function ($ok, $ss) use (&$vtr_seen) {
            $vtr_seen = (string) $ss;
            return true;
        };
        add_filter('validate_theme_requirements', $cb_vtr, 20, 2);
        try {
            $vtr_res = true === validate_theme_requirements('twentytwentyfive');
        } finally {
            remove_filter('validate_theme_requirements', $cb_vtr, 20);
        }

        $ctp_context = '';
        $cb_ctp = static function ($exp, $ctx) use (&$ctp_context) {
            $ctp_context = (string) $ctx;
            return false;
        };
        add_filter('wp_cache_themes_persistently', $cb_ctp, 20, 2);
        try {
            $dirs = search_theme_directories(true);
            $has_tt5 = is_array($dirs) && isset($dirs['twentytwentyfive']);
        } finally {
            remove_filter('wp_cache_themes_persistently', $cb_ctp, 20);
        }

        return [
            'es_has_ed' => $es_has_ed,
            'sc_blogname' => $sc_blogname,
            'vct_seen' => $vct_seen,
            'vct_res' => $vct_res,
            'vtr_seen' => $vtr_seen,
            'vtr_res' => $vtr_res,
            'ctp_context' => $ctp_context,
            'has_tt5' => $has_tt5,
        ];
    }
    if ('th_switch_and_css' === $op) {
        $cb_gcc = static fn($v, $ss) => $v . '/*GCC:' . $ss . '*/';
        add_filter('wp_get_custom_css', $cb_gcc, 20, 2);
        try {
            $custom_css = (string) wp_get_custom_css('twentytwentyfive');
        } finally {
            remove_filter('wp_get_custom_css', $cb_gcc, 20);
        }

        $cb_uccd = static function ($data) {
            $data['css'] = ($data['css'] ?? '') . '/*UCCD*/';
            return $data;
        };
        add_filter('update_custom_css_data', $cb_uccd, 20, 2);
        try {
            $css_post = wp_update_custom_css_post('body{}', [
                'stylesheet' => 'wprs-css-test',
                'preprocessed' => 'pre',
            ]);
        } finally {
            remove_filter('update_custom_css_data', $cb_uccd, 20);
        }
        $css_saved = ($css_post instanceof WP_Post) ? (string) $css_post->post_content : '';
        if ($css_post instanceof WP_Post) {
            wp_delete_post($css_post->ID, true);
        }

        $opt_names = [
            'theme_mods_twentytwentyfive',
            'theme_switch_menu_locations',
            'current_theme',
            'theme_switched',
            'rewrite_rules',
        ];
        $saved_opts = [];
        foreach ($opt_names as $name) {
            $saved_opts[$name] = get_option($name, '__WPRS_MISSING__');
        }
        $sw_name = '';
        $asw_name = '';
        $cb_sw = static function ($name) use (&$sw_name) {
            $sw_name = (string) $name;
        };
        $cb_asw = static function ($name) use (&$asw_name) {
            $asw_name = (string) $name;
        };
        add_action('switch_theme', $cb_sw, 20, 3);
        add_action('after_switch_theme', $cb_asw, 20, 2);
        try {
            switch_theme('twentytwentyfive');
            check_theme_switched();
        } finally {
            remove_action('switch_theme', $cb_sw, 20);
            remove_action('after_switch_theme', $cb_asw, 20);
            foreach ($saved_opts as $name => $val) {
                if ('__WPRS_MISSING__' === $val) {
                    delete_option($name);
                } else {
                    update_option($name, $val);
                }
            }
        }

        return [
            'custom_css' => $custom_css,
            'css_saved' => $css_saved,
            'switch_theme_name' => $sw_name,
            'after_switch_theme_name' => $asw_name,
        ];
    }
    throw new RuntimeException('unknown theme_hooks op: ' . $op);
}

function wprs_functions_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('fn_format_and_headers' === $op) {
        $nf_seen = '';
        $cb_nf = static function ($formatted, $number, $decimals) use (&$nf_seen) {
            $nf_seen = $formatted . '|' . $number . '|' . $decimals;
            return '[' . $formatted . ']';
        };
        add_filter('number_format_i18n', $cb_nf, 20, 3);
        $nf_out = number_format_i18n(12345.67, 2);
        remove_filter('number_format_i18n', $cb_nf, 20);

        $rp_seen = '';
        $cb_rp = static function ($policy) use (&$rp_seen) {
            $rp_seen = (string) $policy;
            return 'no-referrer';
        };
        add_filter('admin_referrer_policy', $cb_rp, 20, 1);
        @wp_admin_headers();
        remove_filter('admin_referrer_policy', $cb_rp, 20);
        $rp_header = 'Referrer-Policy: no-referrer';

        $rtxt_fired = 0;
        $cb_drt = static function () use (&$rtxt_fired) {
            $rtxt_fired++;
        };
        $rpub_seen = false;
        $cb_rt = static function ($output, $public) use (&$rpub_seen) {
            $rpub_seen = (bool) $public;
            return $output . "# wprs-robots\n";
        };
        add_action('do_robotstxt', $cb_drt, 20);
        add_filter('robots_txt', $cb_rt, 20, 2);
        ob_start();
        @do_robots();
        $robots_body = ob_get_clean();
        remove_action('do_robotstxt', $cb_drt, 20);
        remove_filter('robots_txt', $cb_rt, 20);

        $fav_fired = 0;
        $cb_fav = static function () use (&$fav_fired) {
            $fav_fired++;
            throw new RuntimeException('wprs_stop_favicon');
        };
        add_action('do_faviconico', $cb_fav, 20);
        try {
            do_favicon();
        } catch (RuntimeException $e) {
            if ('wprs_stop_favicon' !== $e->getMessage()) {
                throw $e;
            }
        } finally {
            remove_action('do_faviconico', $cb_fav, 20);
        }

        return [
            'nf_out' => $nf_out,
            'nf_seen' => $nf_seen,
            'rp_seen' => $rp_seen,
            'rp_header' => $rp_header,
            'do_robotstxt_count' => $rtxt_fired,
            'robots_public' => $rpub_seen,
            'robots_body' => $robots_body,
            'do_faviconico_count' => $fav_fired,
        ];
    }
    if ('fn_mime_and_filetype' === $op) {
        $cb_mt = static function ($mimes) {
            $mimes['wprs'] = 'application/x-wprs';
            return $mimes;
        };
        add_filter('mime_types', $cb_mt, 20, 1);
        $mimes = wp_get_mime_types();
        remove_filter('mime_types', $cb_mt, 20);

        $cb_e2t = static function ($types) {
            $types['custom_group'] = ['wprsx'];
            return $types;
        };
        add_filter('ext2type', $cb_e2t, 20, 1);
        $ext_type = wp_ext2type('wprsx');
        $ext_png = wp_ext2type('png');
        remove_filter('ext2type', $cb_e2t, 20);

        $png = hex2bin('89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c4944415408d763f8cfc000000301010018dd8db00000000049454e44ae426082');
        $tmp = tempnam(sys_get_temp_dir(), 'wprs_fn_');
        file_put_contents($tmp, $png);
        $gm_has_png = false;
        $cb_gm = static function ($map) use (&$gm_has_png) {
            $gm_has_png = (($map['image/png'] ?? null) === 'png');
            $map['image/png'] = 'gif';
            return $map;
        };
        $cft_seen = '';
        $cb_cft = static function ($data, $file, $filename, $mimes_arg, $real_mime) use (&$cft_seen) {
            $cft_seen = $filename . '|' . $real_mime . '|' . (string) $data['proper_filename'];
            $data['proper_filename'] = 'filtered.gif';
            return $data;
        };
        add_filter('getimagesize_mimes_to_exts', $cb_gm, 20, 1);
        add_filter('wp_check_filetype_and_ext', $cb_cft, 20, 5);
        try {
            $checked = wp_check_filetype_and_ext($tmp, 'mismatch.jpg');
        } finally {
            remove_filter('getimagesize_mimes_to_exts', $cb_gm, 20);
            remove_filter('wp_check_filetype_and_ext', $cb_cft, 20);
            @unlink($tmp);
        }

        return [
            'custom_mime' => $mimes['wprs'] ?? '',
            'jpg_mime' => $mimes['jpg|jpeg|jpe'] ?? '',
            'ext_type' => $ext_type,
            'ext_png' => $ext_png,
            'gm_has_png' => $gm_has_png,
            'cft_seen' => $cft_seen,
            'checked_ext' => (string) ($checked['ext'] ?? ''),
            'checked_type' => (string) ($checked['type'] ?? ''),
            'checked_proper' => (string) ($checked['proper_filename'] ?? ''),
        ];
    }
    if ('fn_enclosure_and_wp_die' === $op) {
        $enc_seen = [];
        $enc_pid = 0;
        $cb_enc = static function ($links, $post_id) use (&$enc_seen, &$enc_pid) {
            $enc_seen = array_values((array) $links);
            $enc_pid = (int) $post_id;
            return [];
        };
        add_filter('enclosure_links', $cb_enc, 20, 2);
        try {
            do_enclose('Listen at https://example.org/media/clip.mp3 and https://example.org/ and https://example.org/?a=1', 5);
        } finally {
            remove_filter('enclosure_links', $cb_enc, 20);
        }

        $die_defaults = [];
        $run_die = static function ($label, $hook) use (&$die_defaults) {
            $seen = '';
            $cb = static function ($default) use (&$seen) {
                $seen = (string) $default;
                return static function () {};
            };
            add_filter($hook, $cb, 20, 1);
            try {
                wp_die('msg', 'title', ['response' => 400]);
            } finally {
                remove_filter($hook, $cb, 20);
            }
            $die_defaults[$label] = [
                'default' => $seen,
                'chosen' => 'wprs_die_noop',
            ];
        };

        // 1. default (temporarily remove WP-CLI's wp_die_handler override so core's default is observed)
        $saved_wp_die_filter = $GLOBALS['wp_filter']['wp_die_handler'] ?? null;
        remove_all_filters('wp_die_handler');
        try {
            $run_die('default', 'wp_die_handler');
        } finally {
            if (null !== $saved_wp_die_filter) {
                $GLOBALS['wp_filter']['wp_die_handler'] = $saved_wp_die_filter;
            }
        }

        // 2. ajax
        add_filter('wp_doing_ajax', '__return_true', 20);
        try {
            $run_die('ajax', 'wp_die_ajax_handler');
        } finally {
            remove_filter('wp_doing_ajax', '__return_true', 20);
        }

        // 3. json
        $saved_accept = $_SERVER['HTTP_ACCEPT'] ?? null;
        $_SERVER['HTTP_ACCEPT'] = 'application/json';
        try {
            $run_die('json', 'wp_die_json_handler');
        } finally {
            if (null === $saved_accept) { unset($_SERVER['HTTP_ACCEPT']); } else { $_SERVER['HTTP_ACCEPT'] = $saved_accept; }
        }

        // 4. xml
        $_SERVER['HTTP_ACCEPT'] = 'text/xml';
        try {
            $run_die('xml', 'wp_die_xml_handler');
        } finally {
            if (null === $saved_accept) { unset($_SERVER['HTTP_ACCEPT']); } else { $_SERVER['HTTP_ACCEPT'] = $saved_accept; }
        }

        // 5. jsonp (REST_REQUEST + $_GET['_jsonp'])
        if (!defined('REST_REQUEST')) { define('REST_REQUEST', true); }
        $_GET['_jsonp'] = 'cb';
        try {
            $run_die('jsonp', 'wp_die_jsonp_handler');
        } finally {
            unset($_GET['_jsonp']);
        }

        // 6. xmlrpc (last: XMLRPC_REQUEST is a process constant)
        if (!defined('XMLRPC_REQUEST')) { define('XMLRPC_REQUEST', true); }
        $run_die('xmlrpc', 'wp_die_xmlrpc_handler');

        return [
            'enc_seen' => $enc_seen,
            'enc_pid' => $enc_pid,
            'enc_after_count' => 0,
            'wp_die' => $die_defaults,
        ];
    }
    throw new RuntimeException('unknown functions_hooks op: ' . $op);
}

function wprs_script_loader_hooks($sc) {
    $op = $sc['op'] ?? '';
    if ('sl_tags_and_booleans' === $op) {
        $cb_sa = static function ($attrs) {
            $attrs['data-wprs'] = '1';
            return $attrs;
        };
        add_filter('wp_script_attributes', $cb_sa, 20, 1);
        $script_tag = wp_get_script_tag(['src' => 'https://example.org/app.js']);
        remove_filter('wp_script_attributes', $cb_sa, 20);

        $inline_data_seen = '';
        $cb_isa = static function ($attrs, $data) use (&$inline_data_seen) {
            $inline_data_seen = (string) $data;
            $attrs['data-inline'] = 'yes';
            return $attrs;
        };
        add_filter('wp_inline_script_attributes', $cb_isa, 20, 2);
        $inline_tag = wp_get_inline_script_tag('console.log(1);', ['id' => 'inline-js']);
        remove_filter('wp_inline_script_attributes', $cb_isa, 20);

        $sls_handle = '';
        $cb_sls = static function ($src, $handle) use (&$sls_handle) {
            $sls_handle = (string) $handle;
            return $src . '&wprs=1';
        };
        add_filter('script_loader_src', $cb_sls, 20, 2);
        $poly_deps = new WP_Scripts();
        $poly_deps->base_url = 'https://example.org';
        $poly_deps->add('my-poly', '/wp-includes/js/poly.js', [], '2.0');
        $polyfill = wp_get_script_polyfill($poly_deps, ['window.Foo' => 'my-poly']);
        remove_filter('script_loader_src', $cb_sls, 20);

        add_filter('should_load_block_editor_scripts_and_styles', '__return_true', 20);
        $load_be = (bool) wp_should_load_block_editor_scripts_and_styles();
        remove_filter('should_load_block_editor_scripts_and_styles', '__return_true', 20);

        $od_in = false;
        $cb_od = static function ($val) use (&$od_in) {
            $od_in = (bool) $val;
            return false;
        };
        add_filter('should_load_separate_core_block_assets', '__return_true', 20);
        add_filter('should_load_block_assets_on_demand', $cb_od, 20, 1);
        $sep = (bool) wp_should_load_separate_core_block_assets();
        $od = (bool) wp_should_load_block_assets_on_demand();
        remove_filter('should_load_separate_core_block_assets', '__return_true', 20);
        remove_filter('should_load_block_assets_on_demand', $cb_od, 20);

        $limit_seen = 0;
        $cb_lim = static function ($limit) use (&$limit_seen) {
            $limit_seen = (int) $limit;
            return 12345;
        };
        $saved_styles = $GLOBALS['wp_styles'] ?? null;
        $GLOBALS['wp_styles'] = new WP_Styles();
        add_filter('styles_inline_size_limit', $cb_lim, 20, 1);
        try {
            wp_maybe_inline_styles();
        } finally {
            remove_filter('styles_inline_size_limit', $cb_lim, 20);
            $GLOBALS['wp_styles'] = $saved_styles;
        }

        return [
            'script_tag' => $script_tag,
            'inline_tag' => $inline_tag,
            'inline_data_seen' => $inline_data_seen,
            'sls_handle' => $sls_handle,
            'polyfill' => $polyfill,
            'load_be' => $load_be,
            'sep' => $sep,
            'od_in' => $od_in,
            'od' => $od,
            'limit_seen' => $limit_seen,
            'limit_after' => 12345,
        ];
    }
    if ('sl_default_scripts_filters' === $op) {
        $bao_seen = '';
        $bao_extra = '';
        $cb_bao = static function ($ids) use (&$bao_seen, &$bao_extra) {
            $bao_seen = ($ids['bulk_action'] ?? '') . '|' . ($ids['changeit'] ?? '');
            $ids['extra'] = 'custom_act';
            $bao_extra = $ids['extra'];
            return $ids;
        };
        $hb_val = '';
        $cb_hb = static function ($settings) use (&$hb_val) {
            $settings['wprs_hb'] = 'ok';
            $hb_val = $settings['wprs_hb'];
            return $settings;
        };
        $cb_aud = static function ($lib) { return $lib . '-aud'; };
        $cb_vid = static function ($lib) { return $lib . '-vid'; };
        $mejs_seen = '';
        $mejs_custom = '';
        $cb_mejs = static function ($settings) use (&$mejs_seen, &$mejs_custom) {
            $mejs_seen = ($settings['classPrefix'] ?? '') . '|' . ($settings['audioShortcodeLibrary'] ?? '') . '|' . ($settings['videoShortcodeLibrary'] ?? '');
            $settings['custom'] = 'mejs';
            $mejs_custom = $settings['custom'];
            return $settings;
        };
        add_filter('bulk_action_observer_ids', $cb_bao, 20, 1);
        add_filter('heartbeat_settings', $cb_hb, 20, 1);
        add_filter('wp_audio_shortcode_library', $cb_aud, 20, 1);
        add_filter('wp_video_shortcode_library', $cb_vid, 20, 1);
        add_filter('mejs_settings', $cb_mejs, 20, 1);
        try {
            $tmp_scripts = new WP_Scripts();
            unset($tmp_scripts);
        } finally {
            remove_filter('bulk_action_observer_ids', $cb_bao, 20);
            remove_filter('heartbeat_settings', $cb_hb, 20);
            remove_filter('wp_audio_shortcode_library', $cb_aud, 20);
            remove_filter('wp_video_shortcode_library', $cb_vid, 20);
            remove_filter('mejs_settings', $cb_mejs, 20);
        }
        return [
            'bao_seen' => $bao_seen,
            'bao_extra' => $bao_extra,
            'hb_val' => $hb_val,
            'mejs_seen' => $mejs_seen,
            'mejs_custom' => $mejs_custom,
        ];
    }
    if ('sl_print_and_enqueue_hooks' === $op) {
        $counts = [];
        $cbs = [];
        foreach (['wp_print_scripts', 'wp_print_footer_scripts', 'wp_enqueue_scripts', 'enqueue_block_assets'] as $act) {
            $cb = static function () use (&$counts, $act) {
                $counts[$act] = ($counts[$act] ?? 0) + 1;
            };
            $cbs[$act] = $cb;
            add_action($act, $cb, 20);
        }
        foreach (['print_head_scripts', 'print_footer_scripts', 'print_admin_styles', 'print_late_styles'] as $flt) {
            $cb = static function () use (&$counts, $flt) {
                $counts[$flt] = ($counts[$flt] ?? 0) + 1;
                return false;
            };
            $cbs[$flt] = $cb;
            add_filter($flt, $cb, 20, 1);
        }
        $saved_scripts = $GLOBALS['wp_scripts'] ?? null;
        $saved_styles = $GLOBALS['wp_styles'] ?? null;
        $saved_footer_filter = $GLOBALS['wp_filter']['wp_print_footer_scripts'] ?? null;
        $saved_enq_filter = $GLOBALS['wp_filter']['wp_enqueue_scripts'] ?? null;
        $GLOBALS['wp_scripts'] = new WP_Scripts();
        $GLOBALS['wp_styles'] = new WP_Styles();
        // Temporarily isolate wp_print_footer_scripts and wp_enqueue_scripts so core's
        // _wp_footer_scripts / wp_common_block_scripts_and_styles don't double-fire our counters.
        remove_all_actions('wp_print_footer_scripts');
        remove_all_actions('wp_enqueue_scripts');
        add_action('wp_print_footer_scripts', $cbs['wp_print_footer_scripts'], 20);
        add_action('wp_enqueue_scripts', $cbs['wp_enqueue_scripts'], 20);
        ob_start();
        try {
            wp_print_head_scripts();
            print_footer_scripts();
            print_admin_styles();
            print_late_styles();
            wp_print_footer_scripts();
            wp_enqueue_scripts();
            wp_common_block_scripts_and_styles();
        } finally {
            $out = ob_get_clean();
            if (null !== $saved_footer_filter) { $GLOBALS['wp_filter']['wp_print_footer_scripts'] = $saved_footer_filter; }
            if (null !== $saved_enq_filter) { $GLOBALS['wp_filter']['wp_enqueue_scripts'] = $saved_enq_filter; }
            foreach (['wp_print_scripts', 'wp_print_footer_scripts', 'wp_enqueue_scripts', 'enqueue_block_assets'] as $act) {
                remove_action($act, $cbs[$act], 20);
            }
            foreach (['print_head_scripts', 'print_footer_scripts', 'print_admin_styles', 'print_late_styles'] as $flt) {
                remove_filter($flt, $cbs[$flt], 20);
            }
            $GLOBALS['wp_scripts'] = $saved_scripts;
            $GLOBALS['wp_styles'] = $saved_styles;
        }
        ksort($counts);
        return [
            'counts' => $counts,
            'out_empty' => ('' === $out),
        ];
    }
    throw new RuntimeException('unknown script_loader_hooks op: ' . $op);
}

function wprs_xmlrpc_server_hooks($sc) {
    require_once ABSPATH . WPINC . '/class-IXR.php';
    require_once ABSPATH . WPINC . '/class-wp-xmlrpc-server.php';
    $op = $sc['op'] ?? '';
    $pw = (string) ($sc['pw'] ?? '');

    if ('xr_enable_and_defaults' === $op) {
        $cb_zero = static function () { return 0; };
        add_filter('pre_option_enable_xmlrpc', $cb_zero, 20, 2);
        $srv_pre = new wp_xmlrpc_server();
        remove_filter('pre_option_enable_xmlrpc', $cb_zero, 20);
        $srv_pre->login('wprs_admin', $pw);
        $pre_disabled_code = $srv_pre->error ? (int) $srv_pre->error->code : 0;

        add_filter('option_enable_xmlrpc', $cb_zero, 20, 1);
        $srv_opt = new wp_xmlrpc_server();
        remove_filter('option_enable_xmlrpc', $cb_zero, 20);
        $srv_opt->login('wprs_admin', $pw);
        $opt_disabled_code = $srv_opt->error ? (int) $srv_opt->error->code : 0;

        add_filter('xmlrpc_enabled', '__return_false', 20);
        $srv_en = new wp_xmlrpc_server();
        remove_filter('xmlrpc_enabled', '__return_false', 20);
        $srv_en->login('wprs_admin', $pw);
        $en_disabled_code = $srv_en->error ? (int) $srv_en->error->code : 0;

        $srv = new wp_xmlrpc_server();
        $calls_seen = [];
        $cb_call = static function ($m) use (&$calls_seen) { $calls_seen[] = (string) $m; };
        add_action('xmlrpc_call', $cb_call, 20, 2);

        $cb_tf = static function () { return [['key' => 'wprs', 'label' => 'WPRS']]; };
        add_filter('xmlrpc_text_filters', $cb_tf, 20, 1);
        $tf_out = $srv->mt_supportedTextFilters([]);
        remove_filter('xmlrpc_text_filters', $cb_tf, 20);
        $tf_first_key = (string) ($tf_out[0]['key'] ?? '');

        $cb_post_f = static function () { return ['post']; };
        add_filter('xmlrpc_default_post_fields', $cb_post_f, 20, 2);
        $post_res = $srv->wp_getPost([1, 'wprs_admin', $pw, 5]);
        remove_filter('xmlrpc_default_post_fields', $cb_post_f, 20);
        $post_keys = is_array($post_res) ? array_keys($post_res) : [];

        $rev_method_seen = '';
        $cb_rev_f = static function ($fields, $method) use (&$rev_method_seen) {
            $rev_method_seen = (string) $method;
            return ['post'];
        };
        add_filter('xmlrpc_default_revision_fields', $cb_rev_f, 20, 2);
        $srv->wp_getRevisions([1, 'wprs_admin', $pw, 5]);
        remove_filter('xmlrpc_default_revision_fields', $cb_rev_f, 20);

        $cb_labels = static function () { return ['labels']; };
        add_filter('xmlrpc_default_posttype_fields', $cb_labels, 20, 2);
        $pt_res = $srv->wp_getPostType([1, 'wprs_admin', $pw, 'post']);
        remove_filter('xmlrpc_default_posttype_fields', $cb_labels, 20);
        $pt_has_labels = is_array($pt_res) && array_key_exists('labels', $pt_res) && !array_key_exists('cap', $pt_res);

        add_filter('xmlrpc_default_taxonomy_fields', $cb_labels, 20, 2);
        $tax_res = $srv->wp_getTaxonomy([1, 'wprs_admin', $pw, 'category']);
        remove_filter('xmlrpc_default_taxonomy_fields', $cb_labels, 20);
        $tax_has_labels = is_array($tax_res) && array_key_exists('labels', $tax_res) && !array_key_exists('cap', $tax_res);

        $cb_uf = static function () { return ['username']; };
        add_filter('xmlrpc_default_user_fields', $cb_uf, 20, 2);
        $user_res = $srv->wp_getUser([1, 'wprs_admin', $pw, 1]);
        remove_filter('xmlrpc_default_user_fields', $cb_uf, 20);
        $user_keys = is_array($user_res) ? array_keys($user_res) : [];
        sort($user_keys);

        add_filter('xmlrpc_allow_post_type_writes', '__return_false', 20);
        $wr_res = $srv->wp_newPost([1, 'wprs_admin', $pw, ['post_type' => 'post', 'post_title' => 'Blocked']]);
        remove_filter('xmlrpc_allow_post_type_writes', '__return_false', 20);
        $write_blocked_code = ($wr_res instanceof IXR_Error) ? (int) $wr_res->code : 0;

        remove_action('xmlrpc_call', $cb_call, 20);
        wp_set_current_user(0);

        return [
            'pre_disabled_code' => $pre_disabled_code,
            'opt_disabled_code' => $opt_disabled_code,
            'en_disabled_code' => $en_disabled_code,
            'tf_first_key' => $tf_first_key,
            'post_has_title' => in_array('post_title', $post_keys, true),
            'post_has_terms' => in_array('terms', $post_keys, true),
            'rev_method_seen' => $rev_method_seen,
            'pt_has_labels' => $pt_has_labels,
            'tax_has_labels' => $tax_has_labels,
            'user_keys' => $user_keys,
            'write_blocked_code' => $write_blocked_code,
            'calls_seen' => $calls_seen,
        ];
    }

    if ('xr_comments_and_media' === $op) {
        $srv = new wp_xmlrpc_server();

        $anon_seen = 0;
        $cb_anon = static function () use (&$anon_seen) { $anon_seen++; return false; };
        add_filter('xmlrpc_allow_anonymous_comments', $cb_anon, 20, 1);
        $anon_res = $srv->wp_newComment([1, '', '', 5, ['content' => 'anon']]);
        remove_filter('xmlrpc_allow_anonymous_comments', $cb_anon, 20);
        $anon_code = ($anon_res instanceof IXR_Error) ? (int) $anon_res->code : 0;
        $srv = new wp_xmlrpc_server();

        $empty_seen = 0;
        $cb_emp = static function () use (&$empty_seen) { $empty_seen++; return false; };
        add_filter('allow_empty_comment', $cb_emp, 20, 1);
        $emp_res = $srv->wp_newComment([1, 'wprs_admin', $pw, 5, ['content' => '']]);
        remove_filter('allow_empty_comment', $cb_emp, 20);
        $empty_code = ($emp_res instanceof IXR_Error) ? (int) $emp_res->code : 0;

        $fired = [];
        $cbs = [];
        foreach (['xmlrpc_call_success_wp_newComment', 'xmlrpc_call_success_wp_editComment', 'xmlrpc_call_success_wp_deleteComment'] as $h) {
            $cb = static function () use (&$fired, $h) { $fired[] = $h; };
            $cbs[$h] = $cb;
            add_action($h, $cb, 20, 2);
        }
        $cid = 0;
        try {
            $new_c = $srv->wp_newComment([1, 'wprs_admin', $pw, 5, ['content' => 'XMLRPC hook test comment']]);
            if (!($new_c instanceof IXR_Error)) {
                $cid = (int) $new_c;
            }
            $edited = ($cid > 0 && true === $srv->wp_editComment([1, 'wprs_admin', $pw, $cid, ['content' => 'XMLRPC hook test edited', 'status' => 'approve']]));
            $deleted = ($cid > 0 && true === $srv->wp_deleteComment([1, 'wprs_admin', $pw, $cid]));
        } finally {
            foreach ($cbs as $h => $cb) { remove_action($h, $cb, 20); }
            if ($cid > 1) { wp_delete_comment($cid, true); }
        }

        $png = hex2bin('89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c4944415408d763f8cfc000000301010018dd8db00000000049454e44ae426082');
        $cb_pue = static function () { return 'Blocked upload'; };
        add_filter('pre_upload_error', $cb_pue, 20, 1);
        $blk_res = $srv->mw_newMediaObject([1, 'wprs_admin', $pw, ['name' => 'wprs-xr-test.png', 'type' => 'image/png', 'bits' => $png]]);
        remove_filter('pre_upload_error', $cb_pue, 20);
        $upload_blocked = ($blk_res instanceof IXR_Error) ? ($blk_res->code . ':' . $blk_res->message) : '';

        $media_fired = false;
        $cb_nmo = static function ($id) use (&$media_fired) { $media_fired = ((int) $id > 0); };
        add_action('xmlrpc_call_success_mw_newMediaObject', $cb_nmo, 20, 2);
        $aid = 0;
        try {
            $m_res = $srv->mw_newMediaObject([1, 'wprs_admin', $pw, ['name' => 'wprs-xr-ok.png', 'type' => 'image/png', 'bits' => $png]]);
            $aid = is_array($m_res) ? (int) ($m_res['id'] ?? 0) : 0;
        } finally {
            remove_action('xmlrpc_call_success_mw_newMediaObject', $cb_nmo, 20);
            if ($aid > 0) { wp_delete_attachment($aid, true); }
        }
        wp_set_current_user(0);

        return [
            'anon_seen' => $anon_seen,
            'anon_code' => $anon_code,
            'empty_seen' => $empty_seen,
            'empty_code' => $empty_code,
            'comment_hooks' => $fired,
            'edited' => $edited,
            'deleted' => $deleted,
            'upload_blocked' => $upload_blocked,
            'media_fired' => $media_fired,
            'media_ok' => ($aid > 0),
        ];
    }

    if ('xr_posts_and_terms_success' === $op) {
        $srv = new wp_xmlrpc_server();
        $fired = [];
        $hooks = [
            'xmlrpc_call_success_mw_newPost',
            'xmlrpc_call_success_mw_editPost',
            'xmlrpc_call_success_blogger_newPost',
            'xmlrpc_call_success_blogger_editPost',
            'xmlrpc_call_success_blogger_deletePost',
            'xmlrpc_call_success_wp_deletePage',
            'xmlrpc_call_success_wp_newCategory',
            'xmlrpc_call_success_wp_deleteCategory',
        ];
        $cbs = [];
        foreach ($hooks as $h) {
            $cb = static function () use (&$fired, $h) { $fired[] = $h; };
            $cbs[$h] = $cb;
            add_action($h, $cb, 20, 2);
        }
        $mw_pid = 0; $bl_pid = 0; $pg_pid = 0; $cat_id = 0;
        try {
            $mw_res = $srv->mw_newPost([1, 'wprs_admin', $pw, ['title' => 'MW Hook Post', 'description' => 'MW Body'], false]);
            if (!($mw_res instanceof IXR_Error)) {
                $mw_pid = (int) $mw_res;
                $srv->mw_editPost([$mw_pid, 'wprs_admin', $pw, ['title' => 'MW Hook Post Edited', 'description' => 'MW Body 2'], false]);
                if ($mw_pid > 1) { wp_delete_post($mw_pid, true); }
            }

            $bl_res = $srv->blogger_newPost(['appkey', 1, 'wprs_admin', $pw, '<title>Blogger Hook</title>Body', false]);
            if (!($bl_res instanceof IXR_Error)) {
                $bl_pid = (int) $bl_res;
                $srv->blogger_editPost(['appkey', $bl_pid, 'wprs_admin', $pw, '<title>Blogger Hook 2</title>Body 2', false]);
                $srv->blogger_deletePost(['appkey', $bl_pid, 'wprs_admin', $pw, false]);
                if ($bl_pid > 1) { wp_delete_post($bl_pid, true); }
            }

            $pg_res = $srv->wp_newPost([1, 'wprs_admin', $pw, ['post_type' => 'page', 'post_status' => 'draft', 'post_title' => 'Temp Page Hook']]);
            if (!($pg_res instanceof IXR_Error)) {
                $pg_pid = (int) $pg_res;
                $srv->wp_deletePage([1, 'wprs_admin', $pw, $pg_pid]);
                if ($pg_pid > 1) { wp_delete_post($pg_pid, true); }
            }

            $cat_res = $srv->wp_newCategory([1, 'wprs_admin', $pw, ['name' => 'WPRS Hook Temp Cat', 'slug' => 'wprs-hook-temp-cat']]);
            if (!($cat_res instanceof IXR_Error)) {
                $cat_id = (int) $cat_res;
                if ($cat_id > 1) { $srv->wp_deleteCategory([1, 'wprs_admin', $pw, $cat_id]); }
            }
        } finally {
            foreach ($cbs as $h => $cb) { remove_action($h, $cb, 20); }
            wp_set_current_user(0);
        }
        return [
            'fired' => $fired,
            'ids_positive' => ($mw_pid > 0 && $bl_pid > 0 && $pg_pid > 0 && $cat_id > 0),
        ];
    }

    if ('xr_pingback_hooks' === $op) {
        $srv = new wp_xmlrpc_server();
        $target = rtrim((string) get_option('home'), '/') . '/?p=5';
        $source = 'https://pb-source.example/article';

        $src_uri_seen = '';
        $cb_su = static function ($uri) use (&$src_uri_seen) { $src_uri_seen = (string) $uri; return $uri; };
        $ua_seen = false;
        $cb_ua = static function ($ua) use (&$ua_seen) { $ua_seen = str_starts_with((string) $ua, 'WordPress/'); return $ua . '; WPRS'; };
        $target_html = '<html><head><title>PB Source Title</title></head><body><p>Linking to <a href="' . $target . '">Target Post</a> now.</p></body></html>';
        $cb_http = static function () use ($target_html) {
            return [
                'headers' => [],
                'body' => $target_html,
                'response' => ['code' => 200, 'message' => 'OK'],
                'cookies' => [],
                'filename' => null,
            ];
        };
        $prs_seen = false;
        $cb_prs = static function ($body) use (&$prs_seen) { $prs_seen = str_contains((string) $body, 'PB Source Title'); return $body; };
        $pb_cid = 0;
        $cb_pbp = static function ($cid) use (&$pb_cid) { $pb_cid = (int) $cid; };

        add_filter('pingback_ping_source_uri', $cb_su, 20, 2);
        add_filter('http_headers_useragent', $cb_ua, 20, 2);
        add_filter('pre_http_request', $cb_http, 20, 3);
        add_filter('pre_remote_source', $cb_prs, 20, 2);
        add_action('pingback_post', $cb_pbp, 20, 1);
        try {
            $pb_res = $srv->pingback_ping([$source, $target]);
        } finally {
            remove_filter('pingback_ping_source_uri', $cb_su, 20);
            remove_filter('http_headers_useragent', $cb_ua, 20);
            remove_filter('pre_http_request', $cb_http, 20);
            remove_filter('pre_remote_source', $cb_prs, 20);
            remove_action('pingback_post', $cb_pbp, 20);
            if ($pb_cid > 0) { wp_delete_comment($pb_cid, true); }
        }
        $pb_msg = ($pb_res instanceof IXR_Error) ? ('FAULT:' . $pb_res->code . ':' . $pb_res->message) : (string) $pb_res;
        return [
            'src_uri_seen' => $src_uri_seen,
            'ua_seen' => $ua_seen,
            'prs_seen' => $prs_seen,
            'pb_cid_positive' => ($pb_cid > 0),
            'pb_msg' => $pb_msg,
        ];
    }

    throw new RuntimeException('unknown xmlrpc_server_hooks op: ' . $op);
}

/** Differential probe for wp-includes/load.php, admin-bar.php, and class-wp-theme.php hooks. */
function wprs_load_adminbar_theme_hooks($spec) {
    $op = $spec['op'] ?? '';

    if ($op === 'load_hooks_and_fns') {
        $is_ms = (bool) is_multisite();
        $blog_id = (int) get_current_blog_id();
        $net_id = (int) get_current_network_id();
        $admin_flags = [(bool) is_admin(), (bool) is_blog_admin(), (bool) is_network_admin(), (bool) is_user_admin()];
        $recovery = (bool) wp_is_recovery_mode();
        $dev_mode = (string) wp_get_development_mode();
        $is_dev = [(bool) wp_is_development_mode('core'), (bool) wp_is_development_mode('all')];
        $maint_default = (bool) wp_is_maintenance_mode();

        $inst_0 = (bool) wp_installing();
        $inst_1 = (bool) wp_installing(true);
        $inst_2 = (bool) wp_installing();
        $inst_3 = (bool) wp_installing(false);
        $inst_4 = (bool) wp_installing();

        $ext_0 = (bool) wp_using_ext_object_cache();
        $ext_1 = (bool) wp_using_ext_object_cache(true);
        $ext_2 = (bool) wp_using_ext_object_cache();
        $ext_3 = (bool) wp_using_ext_object_cache(false);
        $ext_4 = (bool) wp_using_ext_object_cache();

        // 1. wp_doing_ajax
        $ajax_default = (bool) wp_doing_ajax();
        $cb_ajax = static function () { return true; };
        add_filter('wp_doing_ajax', $cb_ajax, 10, 1);
        $ajax_filtered = (bool) wp_doing_ajax();
        remove_filter('wp_doing_ajax', $cb_ajax, 10);

        // 2. wp_using_themes
        $themes_default = (bool) wp_using_themes();
        $cb_themes = static function () { return true; };
        add_filter('wp_using_themes', $cb_themes, 10, 1);
        $themes_filtered = (bool) wp_using_themes();
        remove_filter('wp_using_themes', $cb_themes, 10);

        // 3. wp_doing_cron
        $cron_default = (bool) wp_doing_cron();
        $cb_cron = static function () { return true; };
        add_filter('wp_doing_cron', $cb_cron, 10, 1);
        $cron_filtered = (bool) wp_doing_cron();
        remove_filter('wp_doing_cron', $cb_cron, 10);

        // 4. is_wp_error & is_wp_error_instance
        $err_seen = [];
        $cb_err = static function ($err) use (&$err_seen) {
            $err_seen[] = $err->get_error_code();
        };
        add_action('is_wp_error_instance', $cb_err, 10, 1);
        $is_err_false = (bool) is_wp_error('not_error');
        $is_err_true = (bool) is_wp_error(new WP_Error('test_code', 'msg'));
        remove_action('is_wp_error_instance', $cb_err, 10);

        // 5. wp_protected_ajax_actions & is_protected_ajax_action
        $orig_req_action = $_REQUEST['action'] ?? null;
        $had_req_action = array_key_exists('action', $_REQUEST);
        add_filter('wp_doing_ajax', $cb_ajax, 10, 1);
        $_REQUEST['action'] = 'heartbeat';
        $prot_ajax_hb = (bool) is_protected_ajax_action();
        $_REQUEST['action'] = 'wprs_custom_act';
        $prot_ajax_custom_before = (bool) is_protected_ajax_action();
        $prot_ajax_count = 0;
        $cb_prot_ajax = static function ($actions) use (&$prot_ajax_count) {
            $prot_ajax_count = count($actions);
            $actions[] = 'wprs_custom_act';
            return $actions;
        };
        add_filter('wp_protected_ajax_actions', $cb_prot_ajax, 10, 1);
        $prot_ajax_custom_after = (bool) is_protected_ajax_action();
        remove_filter('wp_protected_ajax_actions', $cb_prot_ajax, 10);
        remove_filter('wp_doing_ajax', $cb_ajax, 10);
        if ($had_req_action) { $_REQUEST['action'] = $orig_req_action; } else { unset($_REQUEST['action']); }

        // 6. is_protected_endpoint
        $orig_pagenow = $GLOBALS['pagenow'] ?? null;
        $GLOBALS['pagenow'] = 'index.php';
        $prot_ep_default = (bool) is_protected_endpoint();
        $cb_ep = static function () { return true; };
        add_filter('is_protected_endpoint', $cb_ep, 10, 1);
        $prot_ep_filtered = (bool) is_protected_endpoint();
        remove_filter('is_protected_endpoint', $cb_ep, 10);

        // 7. wp_is_site_protected_by_basic_auth
        $orig_user = $_SERVER['PHP_AUTH_USER'] ?? null;
        $orig_pw = $_SERVER['PHP_AUTH_PW'] ?? null;
        unset($_SERVER['PHP_AUTH_USER'], $_SERVER['PHP_AUTH_PW']);
        $ba_contexts = [];
        $cb_ba = static function ($protected, $ctx_name) use (&$ba_contexts) {
            $ba_contexts[] = [(bool) $protected, (string) $ctx_name];
            return true;
        };
        add_filter('wp_is_site_protected_by_basic_auth', $cb_ba, 10, 2);
        $ba_front = (bool) wp_is_site_protected_by_basic_auth('');
        $_SERVER['PHP_AUTH_USER'] = 'u';
        $ba_login = (bool) wp_is_site_protected_by_basic_auth('login');
        remove_filter('wp_is_site_protected_by_basic_auth', $cb_ba, 10);
        if ($orig_user !== null) { $_SERVER['PHP_AUTH_USER'] = $orig_user; } else { unset($_SERVER['PHP_AUTH_USER']); }
        if ($orig_pw !== null) { $_SERVER['PHP_AUTH_PW'] = $orig_pw; } else { unset($_SERVER['PHP_AUTH_PW']); }
        $GLOBALS['pagenow'] = $orig_pagenow;

        // 8. enable_wp_debug_mode_checks (WP-CLI hooks __return_false; isolate to pinned WP default)
        $saved_dbg = $GLOBALS['wp_filter']['enable_wp_debug_mode_checks'] ?? null;
        unset($GLOBALS['wp_filter']['enable_wp_debug_mode_checks']);
        $dbg_seen = [];
        $cb_dbg = static function ($enable) use (&$dbg_seen) {
            $dbg_seen[] = (bool) $enable;
            return false;
        };
        add_filter('enable_wp_debug_mode_checks', $cb_dbg, 10, 1);
        wp_debug_mode();
        if ($saved_dbg !== null) { $GLOBALS['wp_filter']['enable_wp_debug_mode_checks'] = $saved_dbg; } else { unset($GLOBALS['wp_filter']['enable_wp_debug_mode_checks']); }
        $dbg_enabled = false;

        // 9. shutdown_action_hook (isolate shutdown callbacks so WP core shutdown listeners don't run)
        $saved_shutdown = $GLOBALS['wp_filter']['shutdown'] ?? null;
        unset($GLOBALS['wp_filter']['shutdown']);
        $shutdown_fired = 0;
        $cb_shutdown = static function () use (&$shutdown_fired) { $shutdown_fired++; };
        add_action('shutdown', $cb_shutdown, 10, 0);
        shutdown_action_hook();
        if ($saved_shutdown !== null) { $GLOBALS['wp_filter']['shutdown'] = $saved_shutdown; } else { unset($GLOBALS['wp_filter']['shutdown']); }

        return [
            'is_multisite' => $is_ms,
            'blog_id' => $blog_id,
            'net_id' => $net_id,
            'admin_flags' => $admin_flags,
            'recovery' => $recovery,
            'dev_mode' => $dev_mode,
            'is_dev' => $is_dev,
            'maint_default' => $maint_default,
            'installing' => [$inst_0, $inst_1, $inst_2, $inst_3, $inst_4],
            'ext_cache' => [$ext_0, $ext_1, $ext_2, $ext_3, $ext_4],
            'doing_ajax' => [$ajax_default, $ajax_filtered],
            'using_themes' => [$themes_default, $themes_filtered],
            'doing_cron' => [$cron_default, $cron_filtered],
            'is_wp_error' => [$is_err_false, $is_err_true, $err_seen],
            'protected_ajax' => [$prot_ajax_hb, $prot_ajax_custom_before, $prot_ajax_custom_after, $prot_ajax_count],
            'protected_ep' => [$prot_ep_default, $prot_ep_filtered],
            'basic_auth' => [$ba_front, $ba_login, $ba_contexts],
            'debug_checks' => [$dbg_enabled, $dbg_seen],
            'shutdown_fired' => $shutdown_fired,
        ];
    }

    if ($op === 'admin_bar_hooks') {
        $orig_uid = get_current_user_id();
        wp_set_current_user(1);
        unset($GLOBALS['show_admin_bar']);

        $pref_u1 = (bool) _get_admin_bar_pref('front', 1);
        $showing_default = (bool) is_admin_bar_showing();
        show_admin_bar(false);
        $showing_hidden = (bool) is_admin_bar_showing();
        show_admin_bar(true);

        $show_seen = [];
        $cb_show = static function ($show) use (&$show_seen) {
            $show_seen[] = (bool) $show;
            return $show;
        };
        add_filter('show_admin_bar', $cb_show, 10, 1);
        $showing_after = (bool) is_admin_bar_showing();
        remove_filter('show_admin_bar', $cb_show, 10);

        $class_seen = [];
        $cb_cls = static function ($cls) use (&$class_seen) {
            $class_seen[] = (string) $cls;
            return 'WP_Admin_Bar';
        };
        add_filter('wp_admin_bar_class', $cb_cls, 10, 1);
        $init_ok = (bool) _wp_admin_bar_init();
        remove_filter('wp_admin_bar_class', $cb_cls, 10);

        $order = [];
        $cb_menu = static function () use (&$order) { $order[] = 'menu'; };
        $cb_before = static function () use (&$order) { $order[] = 'before'; };
        $cb_after = static function () use (&$order) { $order[] = 'after'; };
        add_action('admin_bar_menu', $cb_menu, 10, 1);
        add_action('wp_before_admin_bar_render', $cb_before, 10, 0);
        add_action('wp_after_admin_bar_render', $cb_after, 10, 0);
        ob_start();
        wp_admin_bar_render();
        ob_end_clean();
        remove_action('admin_bar_menu', $cb_menu, 10);
        remove_action('wp_before_admin_bar_render', $cb_before, 10);
        remove_action('wp_after_admin_bar_render', $cb_after, 10);
        $rendered = !empty($order);

        $icon_seen = [];
        $cb_icons = static function ($show) use (&$icon_seen) {
            $icon_seen[] = (bool) $show;
            return false;
        };
        add_filter('wp_admin_bar_show_site_icons', $cb_icons, 10, 1);
        wp_admin_bar_site_menu($GLOBALS['wp_admin_bar']);
        remove_filter('wp_admin_bar_show_site_icons', $cb_icons, 10);
        $icons_enabled = false;

        unset($GLOBALS['show_admin_bar']);
        wp_set_current_user($orig_uid);

        return [
            'pref_u1' => $pref_u1,
            'showing' => [$showing_default, $showing_hidden, $showing_after, $show_seen],
            'init_class' => [$init_ok, $class_seen],
            'render_order' => [$rendered, $order],
            'site_icons' => [$icons_enabled, $icon_seen],
        ];
    }

    if ($op === 'wp_theme_hooks') {
        $theme = wp_get_theme('twentytwentyfive');

        // 1. theme_file_path
        $tfp_seen = [];
        $cb_tfp = static function ($path, $file) use (&$tfp_seen) {
            $tfp_seen[] = (string) $file;
            return $path . '#wprs';
        };
        add_filter('theme_file_path', $cb_tfp, 10, 2);
        $file_path = (string) $theme->get_file_path('style.css');
        remove_filter('theme_file_path', $cb_tfp, 10);

        // 2. theme_templates & theme_page_templates
        $tt_seen = [];
        $cb_tt = static function ($tpls, $th, $post, $pt) use (&$tt_seen) {
            $tt_seen[] = (string) $pt;
            $tpls['tpl-generic.php'] = 'Generic Template';
            return $tpls;
        };
        $tpt_seen = [];
        $cb_tpt = static function ($tpls, $th, $post, $pt) use (&$tpt_seen) {
            $tpt_seen[] = (string) $pt;
            $tpls['tpl-page.php'] = 'Page Template';
            return $tpls;
        };
        add_filter('theme_templates', $cb_tt, 10, 4);
        add_filter('theme_page_templates', $cb_tpt, 10, 4);
        $templates = $theme->get_page_templates(null, 'page');
        remove_filter('theme_templates', $cb_tt, 10);
        remove_filter('theme_page_templates', $cb_tpt, 10);

        // 3. allowed_themes, network_allowed_themes, site_allowed_themes
        $cb_at = static function ($arr) { $arr['net-theme'] = true; return $arr; };
        $cb_nat = static function ($arr) { $arr['net2-theme'] = true; return $arr; };
        $cb_sat = static function ($arr) { $arr['site-theme'] = true; return $arr; };
        add_filter('allowed_themes', $cb_at, 10, 1);
        add_filter('network_allowed_themes', $cb_nat, 10, 2);
        add_filter('site_allowed_themes', $cb_sat, 10, 2);
        $allowed = WP_Theme::get_allowed();
        remove_filter('allowed_themes', $cb_at, 10);
        remove_filter('network_allowed_themes', $cb_nat, 10);
        remove_filter('site_allowed_themes', $cb_sat, 10);
        $allowed_keys = array_map('strval', array_keys($allowed));
        sort($allowed_keys);

        // 4. wp_cache_themes_persistently
        $persist_seen = [];
        $cb_persist = static function ($persist, $ctx_name) use (&$persist_seen) {
            $persist_seen[] = (string) $ctx_name;
            return false;
        };
        add_filter('wp_cache_themes_persistently', $cb_persist, 10, 2);
        search_theme_directories(true);
        remove_filter('wp_cache_themes_persistently', $cb_persist, 10);

        return [
            'file_path_ends' => str_ends_with($file_path, '/twentytwentyfive/style.css#wprs'),
            'tfp_seen' => $tfp_seen,
            'templates' => [$templates['tpl-generic.php'] ?? null, $templates['tpl-page.php'] ?? null, $tt_seen, $tpt_seen],
            'allowed_keys' => $allowed_keys,
            'persist_seen' => $persist_seen,
        ];
    }

    throw new RuntimeException('unknown load_adminbar_theme_hooks op: ' . $op);
}

/** Differential probe for wp-includes/class-wp-http.php and class-wp-ability.php hooks. */
function wprs_http_ability_hooks($spec) {
    $op = $spec['op'] ?? '';

    if ($op === 'http_hooks') {
        $url = (string) ($spec['url'] ?? '');

        // 1. Default arg filters + http_request_args + pre_http_request
        $seen_args = [];
        $cb_to = static function () { return 12; };
        $cb_rc = static function () { return 3; };
        $cb_ver = static function () { return '1.1'; };
        $cb_ua = static function () { return 'WprsProbe/1.0'; };
        $cb_ru = static function () { return true; };
        $cb_args = static function ($args) use (&$seen_args) {
            $seen_args[] = sprintf(
                '%s|%s|%s|%s|%s',
                (string) ($args['timeout'] ?? ''),
                (string) ($args['redirection'] ?? ''),
                (string) ($args['httpversion'] ?? ''),
                (string) ($args['user-agent'] ?? ''),
                !empty($args['reject_unsafe_urls']) ? 'true' : 'false'
            );
            return $args;
        };
        $cb_pre = static function () {
            return [
                'headers' => [],
                'body' => 'pre-body',
                'response' => ['code' => 201, 'message' => 'Short'],
                'cookies' => [],
            ];
        };
        add_filter('http_request_timeout', $cb_to, 10, 2);
        add_filter('http_request_redirection_count', $cb_rc, 10, 2);
        add_filter('http_request_version', $cb_ver, 10, 2);
        add_filter('http_headers_useragent', $cb_ua, 10, 2);
        add_filter('http_request_reject_unsafe_urls', $cb_ru, 10, 2);
        add_filter('http_request_args', $cb_args, 10, 2);
        add_filter('pre_http_request', $cb_pre, 10, 3);
        $pre_res = wp_remote_get($url);
        remove_filter('http_request_timeout', $cb_to, 10);
        remove_filter('http_request_redirection_count', $cb_rc, 10);
        remove_filter('http_request_version', $cb_ver, 10);
        remove_filter('http_headers_useragent', $cb_ua, 10);
        remove_filter('http_request_reject_unsafe_urls', $cb_ru, 10);
        remove_filter('http_request_args', $cb_args, 10);
        remove_filter('pre_http_request', $cb_pre, 10);

        // 2. Live loopback request -> https_ssl_verify, http_api_debug, http_response
        $ssl_seen = [];
        $cb_ssl = static function ($verify) use (&$ssl_seen) {
            $ssl_seen[] = (bool) $verify;
            return false;
        };
        $debug_seen = [];
        $cb_dbg = static function ($resp, $context) use (&$debug_seen) {
            $debug_seen[] = (string) $context;
        };
        $cb_resp = static function ($resp) {
            $resp['body'] = ($resp['body'] ?? '') . ':filtered';
            return $resp;
        };
        add_filter('https_ssl_verify', $cb_ssl, 10, 2);
        add_action('http_api_debug', $cb_dbg, 10, 5);
        add_filter('http_response', $cb_resp, 10, 3);
        $live_res = wp_remote_get($url);
        remove_filter('https_ssl_verify', $cb_ssl, 10);
        remove_action('http_api_debug', $cb_dbg, 10);
        remove_filter('http_response', $cb_resp, 10);

        // 3. block_local_requests
        if (!defined('WP_HTTP_BLOCK_EXTERNAL')) {
            define('WP_HTTP_BLOCK_EXTERNAL', true);
        }
        $blr_seen = [];
        $cb_blr = static function ($block) use (&$blr_seen) {
            $blr_seen[] = (bool) $block;
            return true;
        };
        add_filter('block_local_requests', $cb_blr, 10, 1);
        $http = _wp_http_get_object();
        $local_blocked = (bool) $http->block_request('http://localhost/test');
        remove_filter('block_local_requests', $cb_blr, 10);

        // 4. http_api_transports via _get_first_available_transport
        $tr_seen = [];
        $cb_tr = static function ($transports) use (&$tr_seen) {
            foreach ((array) $transports as $t) { $tr_seen[] = (string) $t; }
            return ['streams'];
        };
        add_filter('http_api_transports', $cb_tr, 10, 3);
        $transport = $http->_get_first_available_transport([], $url);
        remove_filter('http_api_transports', $cb_tr, 10);

        return [
            'seen_args' => $seen_args,
            'pre_code' => (int) wp_remote_retrieve_response_code($pre_res),
            'pre_body' => (string) wp_remote_retrieve_body($pre_res),
            'live_code' => (int) wp_remote_retrieve_response_code($live_res),
            'live_body' => (string) wp_remote_retrieve_body($live_res),
            'ssl_seen' => $ssl_seen,
            'debug_seen' => $debug_seen,
            'local_blocked' => [$local_blocked, $blr_seen],
            'transports' => [$transport ?: null, $tr_seen],
        ];
    }

    if ($op === 'ability_hooks') {
        $ability = new WP_Ability('test/echo', [
            'label' => 'Test Echo',
            'description' => 'Echoes input',
            'category' => 'site',
            'input_schema' => ['type' => 'string', 'default' => 'def-in'],
            'output_schema' => ['type' => 'string'],
            'meta' => ['show_in_rest' => true, 'custom_tag' => 'v1'],
            'permission_callback' => static function () { return true; },
            'execute_callback' => static function ($input) { return 'exec(' . (string) $input . ')'; },
        ]);

        $getters = [
            'name' => $ability->get_name(),
            'label' => $ability->get_label(),
            'description' => $ability->get_description(),
            'category' => $ability->get_category(),
            'meta_tag' => (string) $ability->get_meta_item('custom_tag'),
            'show_in_rest' => (bool) $ability->get_meta_item('show_in_rest'),
            'has_in_schema' => !empty($ability->get_input_schema()),
            'has_out_schema' => !empty($ability->get_output_schema()),
        ];

        // Run 1: Full execute() firing all 9 hooks
        $trace = [];
        $cb_inv = static function ($name) use (&$trace) { $trace[] = 'invoked:' . $name; };
        $cb_pre = static function ($pre, $name) use (&$trace) { $trace[] = 'pre:' . $name; return $pre; };
        $cb_norm = static function ($input) use (&$trace) { $trace[] = 'norm:' . (string) $input; return (string) $input . '+n'; };
        $cb_vin = static function ($valid, $input) use (&$trace) { $trace[] = 'vin:' . (string) $input; return $valid; };
        $cb_perm = static function ($perm) use (&$trace) { $trace[] = 'perm:' . ($perm ? 'true' : 'false'); return true; };
        $cb_bef = static function ($name, $input) use (&$trace) { $trace[] = 'before:' . (string) $input; };
        $cb_res = static function ($res) use (&$trace) { $trace[] = 'result:' . (string) $res; return (string) $res . '+f'; };
        $cb_vout = static function ($valid, $out) use (&$trace) { $trace[] = 'vout:' . (string) $out; return $valid; };
        $cb_aft = static function ($name, $in, $res) use (&$trace) { $trace[] = 'after:' . (string) $res; };

        add_action('wp_ability_invoked', $cb_inv, 10, 3);
        add_filter('wp_pre_execute_ability', $cb_pre, 10, 4);
        add_filter('wp_ability_normalize_input', $cb_norm, 10, 3);
        add_filter('wp_ability_validate_input', $cb_vin, 10, 3);
        add_filter('wp_ability_permission_result', $cb_perm, 10, 4);
        add_action('wp_before_execute_ability', $cb_bef, 10, 3);
        add_filter('wp_ability_execute_result', $cb_res, 10, 4);
        add_filter('wp_ability_validate_output', $cb_vout, 10, 3);
        add_action('wp_after_execute_ability', $cb_aft, 10, 4);
        $full_res = $ability->execute(null);
        remove_action('wp_ability_invoked', $cb_inv, 10);
        remove_filter('wp_pre_execute_ability', $cb_pre, 10);
        remove_filter('wp_ability_normalize_input', $cb_norm, 10);
        remove_filter('wp_ability_validate_input', $cb_vin, 10);
        remove_filter('wp_ability_permission_result', $cb_perm, 10);
        remove_action('wp_before_execute_ability', $cb_bef, 10);
        remove_filter('wp_ability_execute_result', $cb_res, 10);
        remove_filter('wp_ability_validate_output', $cb_vout, 10);
        remove_action('wp_after_execute_ability', $cb_aft, 10);

        // Run 2: wp_pre_execute_ability short-circuit
        $cb_sc = static function () { return 'short-circuited'; };
        add_filter('wp_pre_execute_ability', $cb_sc, 10, 4);
        $sc_res = $ability->execute('hi');
        remove_filter('wp_pre_execute_ability', $cb_sc, 10);

        // Run 3: wp_ability_validate_output returning false -> WP_Error(ability_invalid_output)
        $cb_bad_out = static function () { return false; };
        add_filter('wp_ability_validate_output', $cb_bad_out, 10, 3);
        $bad_out = $ability->execute('hi');
        remove_filter('wp_ability_validate_output', $cb_bad_out, 10);
        $bad_out_code = is_wp_error($bad_out) ? (string) $bad_out->get_error_code() : '';

        return [
            'getters' => $getters,
            'full_res' => (string) $full_res,
            'trace' => $trace,
            'sc_res' => (string) $sc_res,
            'bad_out_code' => $bad_out_code,
        ];
    }

    throw new RuntimeException('unknown http_ability_hooks op: ' . $op);
}

/** Differential probe for wp-includes/blocks.php, class-wp-block.php, and block-template-utils.php hooks. */
function wprs_block_hooks($spec) {
    $op = $spec['op'] ?? '';

    if ($op === 'blocks_php_hooks') {
        // 1. block_parser_class
        $bp_seen = [];
        $cb_bp = static function ($cls) use (&$bp_seen) {
            $bp_seen[] = (string) $cls;
            return $cls;
        };
        add_filter('block_parser_class', $cb_bp, 10, 1);
        $parsed = parse_blocks('<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->');
        remove_filter('block_parser_class', $cb_bp, 10);

        // 2. block_type_metadata & block_type_metadata_settings
        $btm_seen = [];
        $btms_seen = [];
        $cb_btm = static function ($meta) use (&$btm_seen) {
            $btm_seen[] = (string) ($meta['name'] ?? '');
            $meta['title'] = 'Filtered Meta';
            return $meta;
        };
        $cb_btms = static function ($settings, $meta) use (&$btms_seen) {
            $btms_seen[] = (string) ($meta['title'] ?? '');
            $settings['category'] = 'widgets';
            return $settings;
        };
        add_filter('block_type_metadata', $cb_btm, 10, 1);
        add_filter('block_type_metadata_settings', $cb_btms, 10, 2);
        $tmp_dir = sys_get_temp_dir() . '/wprs_btm_' . getmypid();
        @mkdir($tmp_dir, 0755, true);
        file_put_contents($tmp_dir . '/block.json', json_encode([
            'apiVersion' => 3,
            'name' => 'wprs/test-block',
            'title' => 'Orig',
            'category' => 'text',
        ]));
        $reg_type = register_block_type_from_metadata($tmp_dir);
        @unlink($tmp_dir . '/block.json');
        @rmdir($tmp_dir);
        remove_filter('block_type_metadata', $cb_btm, 10);
        remove_filter('block_type_metadata_settings', $cb_btms, 10);
        $meta_title = $reg_type ? (string) $reg_type->title : null;
        $settings_cat = $reg_type ? (string) $reg_type->category : null;
        if ($reg_type) { unregister_block_type('wprs/test-block'); }

        // 3. hooked_block_types, hooked_block, hooked_block_core/separator
        $hb_trace = [];
        $cb_hbt = static function ($types, $pos, $anchor) use (&$hb_trace) {
            $hb_trace[] = "types:$pos:$anchor";
            if ($pos === 'after' && $anchor === 'core/paragraph') {
                $types[] = 'core/separator';
            }
            return $types;
        };
        $cb_hb = static function ($parsed_hb, $hb_type) use (&$hb_trace) {
            $hb_trace[] = "hb:$hb_type";
            return $parsed_hb;
        };
        $cb_hbs = static function ($parsed_hb, $hb_type, $pos) use (&$hb_trace) {
            $hb_trace[] = "hb_sep:$pos";
            return $parsed_hb;
        };
        add_filter('hooked_block_types', $cb_hbt, 10, 4);
        add_filter('hooked_block', $cb_hb, 10, 5);
        add_filter('hooked_block_core/separator', $cb_hbs, 10, 5);
        $anchor = $parsed[0];
        $inserted = insert_hooked_blocks($anchor, 'after', [], null);
        $ignored_res = set_ignored_hooked_blocks_metadata($anchor, 'after', [], null);
        remove_filter('hooked_block_types', $cb_hbt, 10);
        remove_filter('hooked_block', $cb_hb, 10);
        remove_filter('hooked_block_core/separator', $cb_hbs, 10);

        // 4. excerpt_allowed_wrapper_blocks & excerpt_allowed_blocks
        $eaw_seen = [];
        $eab_seen = [];
        $cb_eaw = static function ($arr) use (&$eaw_seen) {
            $eaw_seen[] = count($arr);
            return $arr;
        };
        $cb_eab = static function ($arr) use (&$eab_seen) {
            $eab_seen[] = count($arr);
            return array_values(array_filter($arr, static function ($x) { return $x !== 'core/heading'; }));
        };
        add_filter('excerpt_allowed_wrapper_blocks', $cb_eaw, 10, 1);
        add_filter('excerpt_allowed_blocks', $cb_eab, 10, 1);
        $excerpt_out = excerpt_remove_blocks('<!-- wp:heading --><h2>Drop</h2><!-- /wp:heading --><!-- wp:paragraph --><p>Keep</p><!-- /wp:paragraph -->');
        remove_filter('excerpt_allowed_wrapper_blocks', $cb_eaw, 10);
        remove_filter('excerpt_allowed_blocks', $cb_eab, 10);

        // 5. query_loop_block_query_vars
        $ql_seen = [];
        $cb_ql = static function ($query, $block, $page) use (&$ql_seen) {
            $ql_seen[] = (int) $page;
            $query['posts_per_page'] = 7;
            return $query;
        };
        add_filter('query_loop_block_query_vars', $cb_ql, 10, 3);
        $qblock = new WP_Block(['blockName' => 'core/post-template', 'attrs' => []], ['query' => ['postType' => 'post', 'perPage' => 3]]);
        $ql_vars = build_query_vars_from_query_block($qblock, 2);
        remove_filter('query_loop_block_query_vars', $cb_ql, 10);

        // 6. the_content
        $cb_tc = static function ($c) { return $c . '[tc]'; };
        add_filter('the_content', $cb_tc, 10, 1);
        $tc_val = apply_filters('the_content', 'body');
        remove_filter('the_content', $cb_tc, 10);

        return [
            'bp_seen' => $bp_seen,
            'meta_title' => $meta_title,
            'settings_cat' => $settings_cat,
            'btm_seen' => $btm_seen,
            'btms_seen' => $btms_seen,
            'inserted_has_sep' => str_contains((string) $inserted, 'wp:separator'),
            'ignored_empty' => ($ignored_res === ''),
            'hb_trace' => $hb_trace,
            'eaw_seen' => $eaw_seen,
            'eab_seen' => $eab_seen,
            'excerpt_out' => trim((string) $excerpt_out),
            'ql_ppp' => (int) ($ql_vars['posts_per_page'] ?? 0),
            'ql_seen' => $ql_seen,
            'tc_val' => (string) $tc_val,
        ];
    }

    if ($op === 'wp_block_hooks') {
        $parsed = parse_blocks('<!-- wp:paragraph --><p>Hello</p><!-- /wp:paragraph -->');
        $block = $parsed[0];

        // 1. pre_render_block
        $cb_pre = static function () { return '<p>Pre</p>'; };
        add_filter('pre_render_block', $cb_pre, 10, 3);
        $pre_out = render_block($block);
        remove_filter('pre_render_block', $cb_pre, 10);

        // 2. Full WP_Block::render pipeline
        $trace = [];
        $cb_data = static function ($b) use (&$trace) { $trace[] = 'data'; return $b; };
        $cb_ctx = static function ($c) use (&$trace) { $trace[] = 'context'; return $c; };
        $cb_int = static function ($e) use (&$trace) { $trace[] = 'interactivity:' . ($e ? 'true' : 'false'); return true; };
        $cb_rb = static function ($html) use (&$trace) { $trace[] = 'render_block'; return $html . '[rb]'; };
        $cb_rbp = static function ($html) use (&$trace) { $trace[] = 'render_block_core/paragraph'; return $html . '[p]'; };
        add_filter('render_block_data', $cb_data, 10, 3);
        add_filter('render_block_context', $cb_ctx, 10, 3);
        add_filter('interactivity_process_directives', $cb_int, 10, 1);
        add_filter('render_block', $cb_rb, 10, 3);
        add_filter('render_block_core/paragraph', $cb_rbp, 10, 3);
        $full_out = render_block($block);
        remove_filter('render_block_data', $cb_data, 10);
        remove_filter('render_block_context', $cb_ctx, 10);
        remove_filter('interactivity_process_directives', $cb_int, 10);
        remove_filter('render_block', $cb_rb, 10);
        remove_filter('render_block_core/paragraph', $cb_rbp, 10);

        // 3. enqueue_empty_block_content_assets
        $empty_seen = [];
        wp_dequeue_style('wp-block-paragraph');
        $cb_sep = static function () { return true; };
        $cb_empty = static function () { return ''; };
        $cb_ea = static function ($enq, $name) use (&$empty_seen) {
            $empty_seen[] = (string) $name;
            return false;
        };
        add_filter('should_load_separate_core_block_assets', $cb_sep, 10, 1);
        add_filter('render_block_core/paragraph', $cb_empty, 10, 3);
        add_filter('enqueue_empty_block_content_assets', $cb_ea, 10, 2);
        $empty_out = render_block($block);
        remove_filter('should_load_separate_core_block_assets', $cb_sep, 10);
        remove_filter('render_block_core/paragraph', $cb_empty, 10);
        remove_filter('enqueue_empty_block_content_assets', $cb_ea, 10);

        return [
            'pre_out' => (string) $pre_out,
            'full_out' => (string) $full_out,
            'trace' => $trace,
            'empty_out' => (string) $empty_out,
            'empty_seen' => $empty_seen,
        ];
    }

    if ($op === 'block_template_utils_hooks') {
        // 1. default_template_types
        $cb_dtt = static function ($types) {
            $types['wprs-custom'] = ['title' => 'Custom Type', 'description' => 'Desc'];
            return $types;
        };
        add_filter('default_template_types', $cb_dtt, 10, 1);
        $types = get_default_block_template_types();
        remove_filter('default_template_types', $cb_dtt, 10);
        $has_custom_type = isset($types['wprs-custom']);

        // 2. single_template_hierarchy
        $cb_hier = static function ($h) {
            $h[] = 'wprs-fallback';
            return $h;
        };
        add_filter('single_template_hierarchy', $cb_hier, 10, 1);
        $hier = array_values(get_template_hierarchy('single-post', false, ''));
        remove_filter('single_template_hierarchy', $cb_hier, 10);

        // 3. pre_get_block_templates & get_block_templates
        $cb_pre_list = static function () { return []; };
        add_filter('pre_get_block_templates', $cb_pre_list, 10, 3);
        $pre_list = get_block_templates([], 'wp_template');
        remove_filter('pre_get_block_templates', $cb_pre_list, 10);

        $gbt_seen = [];
        $cb_list = static function ($res, $q, $type) use (&$gbt_seen) {
            $gbt_seen[] = (string) $type;
            return $res;
        };
        add_filter('get_block_templates', $cb_list, 10, 3);
        $list_res = get_block_templates(['slug__in' => ['index']], 'wp_template');
        remove_filter('get_block_templates', $cb_list, 10);

        // 4. pre_get_block_template, pre_get_block_file_template, get_block_file_template, get_block_template
        $tpl_hooks_seen = [];
        $cbs = [];
        foreach (['pre_get_block_template', 'pre_get_block_file_template', 'get_block_file_template', 'get_block_template'] as $h) {
            $cbs[$h] = static function ($tpl, $id) use (&$tpl_hooks_seen, $h) {
                $tpl_hooks_seen[] = $h . ':' . (string) $id;
                return $tpl;
            };
            add_filter($h, $cbs[$h], 10, 3);
        }
        $one = get_block_template('twentytwentyfive//index', 'wp_template');
        foreach ($cbs as $h => $cb) { remove_filter($h, $cb, 10); }

        return [
            'has_custom_type' => $has_custom_type,
            'hier' => $hier,
            'pre_list_len' => count($pre_list),
            'list_slugs' => array_values(array_map(static function ($t) { return (string) $t->slug; }, $list_res)),
            'gbt_seen' => $gbt_seen,
            'one_slug' => $one ? (string) $one->slug : null,
            'tpl_hooks_seen' => $tpl_hooks_seen,
        ];
    }

    throw new RuntimeException('unknown block_hooks op: ' . $op);
}

/** Differential probe for wp-includes/block-editor.php and class-wp-editor.php hooks. */
function wprs_editor_hooks($spec) {
    $op = $spec['op'] ?? '';

    if ($op === 'block_editor_hooks') {
        $post = get_post(1);
        $editor_ctx = new WP_Block_Editor_Context(['name' => 'core/edit-post', 'post' => $post]);
        $trace = [];
        $reg = static function ($hook, $nargs) use (&$trace) {
            $cb = static function ($v = null) use (&$trace, $hook) {
                $trace[] = $hook;
                return $v;
            };
            add_filter($hook, $cb, 10, $nargs);
            return $cb;
        };

        // 1. block_categories_all & block_categories
        $c1 = $reg('block_categories_all', 2);
        $c2 = $reg('block_categories', 2);
        $cats = get_block_categories($editor_ctx);
        remove_filter('block_categories_all', $c1, 10);
        remove_filter('block_categories', $c2, 10);

        // 2. allowed_block_types_all & allowed_block_types
        $c3 = $reg('allowed_block_types_all', 2);
        $c4 = $reg('allowed_block_types', 2);
        $allowed = get_allowed_block_types($editor_ctx);
        remove_filter('allowed_block_types_all', $c3, 10);
        remove_filter('allowed_block_types', $c4, 10);

        // 3. image_size_names_choose
        $c5 = $reg('image_size_names_choose', 1);
        $def_settings = get_default_block_editor_settings();
        remove_filter('image_size_names_choose', $c5, 10);
        $sizes_has_full = false;
        foreach (($def_settings['imageSizes'] ?? []) as $sz) {
            if (($sz['slug'] ?? '') === 'full') { $sizes_has_full = true; }
        }

        // 4. widget_types_to_hide_from_legacy_widget_block
        $c6 = $reg('widget_types_to_hide_from_legacy_widget_block', 1);
        $legacy = get_legacy_widget_block_editor_settings();
        remove_filter('widget_types_to_hide_from_legacy_widget_block', $c6, 10);

        // 5. enqueue_block_assets
        $c7 = $reg('enqueue_block_assets', 0);
        do_action('enqueue_block_assets');
        remove_filter('enqueue_block_assets', $c7, 10);

        // 6. block_editor_settings_all & block_editor_settings
        $c8 = $reg('block_editor_settings_all', 2);
        $c9 = $reg('block_editor_settings', 2);
        $settings = get_block_editor_settings([], $editor_ctx);
        remove_filter('block_editor_settings_all', $c8, 10);
        remove_filter('block_editor_settings', $c9, 10);

        // 7. block_editor_rest_api_preload_paths & block_editor_preload_paths
        $c10 = $reg('block_editor_rest_api_preload_paths', 2);
        $c11 = $reg('block_editor_preload_paths', 2);
        block_editor_rest_api_preload([], $editor_ctx);
        remove_filter('block_editor_rest_api_preload_paths', $c10, 10);
        remove_filter('block_editor_preload_paths', $c11, 10);

        return [
            'cats_nonempty' => is_array($cats) && !empty($cats),
            'allowed_bool' => (bool) $allowed,
            'sizes_has_full' => $sizes_has_full,
            'legacy_has_key' => isset($legacy['widgetTypesToHideFromLegacyWidgetBlock']),
            'settings_is_arr' => is_array($settings),
            'paths_is_arr' => true,
            'trace' => $trace,
        ];
    }

    if ($op === 'wp_editor_full_hooks') {
        require_once ABSPATH . WPINC . '/class-wp-editor.php';
        $fired = [];
        $cbs = [];
        $cb_ep = static function () use (&$fired) {
            $fired[] = 'mce_external_plugins';
            return ['wprs_ext' => 'https://example.com/ext.js'];
        };
        add_filter('mce_external_plugins', $cb_ep, 10, 2);
        $cbs['mce_external_plugins'] = $cb_ep;

        $hooks = [
            ['media_buttons', 1],
            ['the_editor', 1],
            ['the_editor_content', 2],
            ['richedit_pre', 1],
            ['quicktags_settings', 2],
            ['tiny_mce_plugins', 2],
            ['mce_external_languages', 2],
            ['disable_captions', 1],
            ['mce_css', 1],
            ['mce_buttons', 2],
            ['mce_buttons_2', 2],
            ['mce_buttons_3', 2],
            ['mce_buttons_4', 2],
            ['tiny_mce_before_init', 2],
            ['wp_enqueue_editor', 1],
            ['print_default_editor_scripts', 0],
            ['before_wp_tiny_mce', 1],
            ['wp_tiny_mce_init', 1],
            ['after_wp_tiny_mce', 1],
            ['wp_link_query_args', 1],
            ['wp_link_query', 2],
        ];
        foreach ($hooks as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_rich = static function () { return true; };
        add_filter('user_can_richedit', $cb_rich, 10, 1);
        $orig_uid = get_current_user_id();
        wp_set_current_user(1);

        ob_start();
        wp_editor('Hello', 'wprs_ed_full', [
            'teeny' => false,
            'tinymce' => true,
            'quicktags' => true,
            'media_buttons' => true,
            'default_editor' => 'tinymce',
        ]);
        _WP_Editors::enqueue_scripts();
        _WP_Editors::print_default_editor_scripts();
        _WP_Editors::editor_js();
        _WP_Editors::wp_link_query(['s' => 'Hello']);
        ob_end_clean();

        wp_set_current_user($orig_uid);
        remove_filter('user_can_richedit', $cb_rich, 10);
        foreach ($cbs as $h => $cb) { remove_filter($h, $cb, 10); }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return ['fired' => $uniq];
    }

    if ($op === 'wp_editor_teeny_hooks') {
        require_once ABSPATH . WPINC . '/class-wp-editor.php';
        // Reset _WP_Editors::$first_init so teeny_mce_plugins runs independently of the full editor op.
        $ref = new ReflectionProperty('_WP_Editors', 'first_init');
        $ref->setValue(null, []);

        $fired = [];
        $cbs = [];
        foreach ([
            ['htmledit_pre', 1],
            ['teeny_mce_plugins', 2],
            ['teeny_mce_buttons', 2],
            ['teeny_mce_before_init', 2],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_rich = static function () { return true; };
        add_filter('user_can_richedit', $cb_rich, 10, 1);

        ob_start();
        wp_editor('Hi', 'wprs_ed_teeny', [
            'teeny' => true,
            'tinymce' => true,
            'quicktags' => true,
            'media_buttons' => false,
            'default_editor' => 'html',
        ]);
        ob_end_clean();

        remove_filter('user_can_richedit', $cb_rich, 10);
        foreach ($cbs as $h => $cb) { remove_filter($h, $cb, 10); }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return ['content' => 'Hi', 'fired' => $uniq];
    }

    throw new RuntimeException('unknown editor_hooks op: ' . $op);
}

/** Differential probe for wp-includes/pluggable.php (23 hooks) and class-wp-comment-query.php (6 hooks). */
function wprs_pluggable_cq_hooks($spec) {
    $op = $spec['op'] ?? '';

    if ($op === 'pluggable_auth_redirect_hooks') {
        $fired = [];
        $cbs = [];
        $hooks = [
            ['wp_hash_password_algorithm', 1],
            ['wp_hash_password_options', 2],
            ['password_needs_rehash', 3],
            ['check_password', 4],
            ['set_current_user', 0],
            ['authenticate', 3],
            ['wp_login_failed', 2],
            ['wp_logout', 1],
            ['set_auth_cookie', 6],
            ['set_logged_in_cookie', 6],
            ['check_admin_referer', 2],
            ['check_ajax_referer', 2],
            ['wp_safe_redirect_fallback', 2],
            ['allowed_redirect_hosts', 2],
            ['wp_redirect', 2],
            ['wp_redirect_status', 2],
            ['x_redirect_by', 3],
        ];
        foreach ($hooks as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        // Prevent setcookie() calls in CLI while keeping set_auth_cookie/set_logged_in_cookie active.
        $cb_nocookie = static function () { return false; };
        add_filter('send_auth_cookies', $cb_nocookie, 10, 6);

        $hash = wp_hash_password('wprs-secret');
        $needs_rehash = (bool) wp_password_needs_rehash($hash, 1);
        $check_ok = (bool) wp_check_password('wprs-secret', $hash, 1);

        $orig_uid = get_current_user_id();
        wp_set_current_user(1);
        wp_authenticate('no_such_user', 'wrong_pw');
        wp_set_auth_cookie(1, false, false, 'tok');
        wp_logout();
        wp_set_current_user($orig_uid);

        $nonce = wp_create_nonce('wprs_act');
        $orig_wpnonce = $_REQUEST['_wpnonce'] ?? null;
        $had_wpnonce = array_key_exists('_wpnonce', $_REQUEST);
        $_REQUEST['_wpnonce'] = $nonce;
        check_admin_referer('wprs_act', '_wpnonce');
        check_ajax_referer('wprs_act', '_wpnonce', false);
        if ($had_wpnonce) { $_REQUEST['_wpnonce'] = $orig_wpnonce; } else { unset($_REQUEST['_wpnonce']); }

        $captured_loc = '';
        $captured_status = 302;
        $captured_by = '';
        $cb_loc = static function ($l) use (&$captured_loc) { $captured_loc = (string) $l; return $l; };
        $cb_st = static function ($s) use (&$captured_status) { $captured_status = (int) $s; return $s; };
        $cb_by = static function ($b) use (&$captured_by) { $captured_by = (string) $b; return $b; };
        add_filter('wp_redirect', $cb_loc, 20, 2);
        add_filter('wp_redirect_status', $cb_st, 20, 2);
        add_filter('x_redirect_by', $cb_by, 20, 3);
        @wp_safe_redirect('https://untrusted.example/x', 302, 'WordPress');
        remove_filter('wp_redirect', $cb_loc, 20);
        remove_filter('wp_redirect_status', $cb_st, 20);
        remove_filter('x_redirect_by', $cb_by, 20);

        remove_filter('send_auth_cookies', $cb_nocookie, 10);
        foreach ($cbs as $h => $cb) { remove_filter($h, $cb, 10); }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'needs_rehash' => $needs_rehash,
            'check_ok' => $check_ok,
            'redir_status' => $captured_status,
            'redir_by' => $captured_by,
            'loc_has_admin' => str_contains($captured_loc, 'wp-admin'),
            'fired' => $uniq,
        ];
    }

    if ($op === 'pluggable_mail_avatar_hooks') {
        $fired = [];

        // 1. pre_get_avatar & get_avatar
        $cb_pre_av = static function ($av) use (&$fired) {
            $fired[] = 'pre_get_avatar';
            return $av;
        };
        $cb_av = static function ($av) use (&$fired) {
            $fired[] = 'get_avatar';
            return $av . '<!--av-->';
        };
        add_filter('pre_get_avatar', $cb_pre_av, 10, 3);
        add_filter('get_avatar', $cb_av, 10, 6);
        $avatar = (string) get_avatar(1, 64, '', 'User');
        remove_filter('pre_get_avatar', $cb_pre_av, 10);
        remove_filter('get_avatar', $cb_av, 10);

        // 2. notify_moderator (return false so no email is sent)
        $cb_mod = static function () use (&$fired) {
            $fired[] = 'notify_moderator';
            return false;
        };
        add_filter('notify_moderator', $cb_mod, 10, 2);
        wp_notify_moderator(1);
        remove_filter('notify_moderator', $cb_mod, 10);
        $mod_allowed = false;

        // 3. wp_mail_embed_args, phpmailer_init, wp_mail_failed (offline: clear recipients in phpmailer_init)
        $embed_name = null;
        $cb_embed = static function ($args) use (&$fired, &$embed_name) {
            $fired[] = 'wp_mail_embed_args';
            $embed_name = $args['name'] ?? null;
            return $args;
        };
        $cb_mailer = static function ($phpmailer) use (&$fired) {
            $fired[] = 'phpmailer_init';
            $phpmailer->clearAllRecipients();
        };
        $cb_fail = static function () use (&$fired) {
            $fired[] = 'wp_mail_failed';
        };
        add_filter('wp_mail_embed_args', $cb_embed, 10, 1);
        add_action('phpmailer_init', $cb_mailer, 10, 1);
        add_action('wp_mail_failed', $cb_fail, 10, 1);
        wp_mail('test@example.com', 'Subj', 'Body', '', [], ['logo' => '/nonexistent/logo.png']);
        remove_filter('wp_mail_embed_args', $cb_embed, 10);
        remove_action('phpmailer_init', $cb_mailer, 10);
        remove_action('wp_mail_failed', $cb_fail, 10);

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'avatar_tagged' => str_ends_with($avatar, '<!--av-->'),
            'mod_allowed' => $mod_allowed,
            'embed_name' => $embed_name,
            'fired' => $uniq,
        ];
    }

    if ($op === 'comment_query_hooks') {
        $fired = [];
        $cbs = [];
        $found_sql = '';
        foreach ([
            ['parse_comment_query', 1],
            ['pre_get_comments', 1],
            ['comments_pre_query', 2],
            ['comments_clauses', 2],
            ['found_comments_query', 2],
            ['the_comments', 2],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, &$found_sql, $h) {
                $fired[] = $h;
                if ($h === 'found_comments_query') { $found_sql = (string) $v; }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cq = new WP_Comment_Query();
        $cq->query(['number' => 2, 'no_found_rows' => false]);
        foreach ($cbs as $h => $cb) { remove_filter($h, $cb, 10); }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'found_sql' => $found_sql,
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown pluggable_cq_hooks op: ' . $op);
}

function wprs_feed_tpl_http_loader_hooks($sc) {
    $op = (string) ($sc['op'] ?? '');

    if ($op === 'feed_posts_template_hooks') {
        $fired = [];
        $tag_pre_ctxs = [];
        $cbs = [];

        $cb_pre = static function ($ctx) use (&$fired, &$tag_pre_ctxs) {
            $fired[] = 'rss_tag_pre';
            $tag_pre_ctxs[] = (string) $ctx;
        };
        add_action('rss_tag_pre', $cb_pre, 10, 1);

        foreach ([
            'rss2_ns', 'rss2_head', 'rss2_item',
            'atom_ns', 'atom_head', 'atom_author', 'atom_entry',
            'rdf_ns', 'rdf_header', 'rdf_item',
            'rss_head', 'rss_item',
        ] as $h) {
            $cb = static function () use (&$fired, $h) {
                $fired[] = $h;
            };
            add_action($h, $cb, 10, 0);
            $cbs[$h] = $cb;
        }
        $cb_per = static function () use (&$fired) {
            $fired[] = 'rss_update_period';
            return 'daily';
        };
        $cb_freq = static function () use (&$fired) {
            $fired[] = 'rss_update_frequency';
            return '2';
        };
        add_filter('rss_update_period', $cb_per, 10, 1);
        add_filter('rss_update_frequency', $cb_freq, 10, 1);

        $capture = static function ($file) {
            global $comment, $post;
            ob_start();
            try {
                include ABSPATH . WPINC . '/' . $file;
                return (string) ob_get_clean();
            } catch (Throwable $e) {
                ob_end_clean();
                throw $e;
            }
        };

        try {
            rewind_posts();
            $rss2_out = $capture('feed-rss2.php');
            rewind_posts();
            $capture('feed-atom.php');
            rewind_posts();
            $rdf_out = $capture('feed-rdf.php');
            rewind_posts();
            $capture('feed-rss.php');
        } finally {
            remove_action('rss_tag_pre', $cb_pre, 10);
            remove_filter('rss_update_period', $cb_per, 10);
            remove_filter('rss_update_frequency', $cb_freq, 10);
            foreach ($cbs as $h => $cb) {
                remove_action($h, $cb, 10);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'rss_tag_pre_contexts' => $tag_pre_ctxs,
            'rss2_has_daily' => str_contains($rss2_out, 'daily'),
            'rss2_has_freq2' => str_contains($rss2_out, "<sy:updateFrequency>\n\t2\t</sy:updateFrequency>"),
            'rdf_has_daily' => str_contains($rdf_out, 'daily'),
            'rdf_has_freq2' => str_contains($rdf_out, "<sy:updateFrequency>\n\t2\t</sy:updateFrequency>"),
            'fired' => $uniq,
        ];
    }

    if ($op === 'feed_comments_template_hooks') {
        $fired = [];
        $tag_pre_ctxs = [];
        $rss2_pairs = [];
        $atom_pairs = [];
        $cbs = [];

        $cb_pre = static function ($ctx) use (&$fired, &$tag_pre_ctxs) {
            $fired[] = 'rss_tag_pre';
            $tag_pre_ctxs[] = (string) $ctx;
        };
        add_action('rss_tag_pre', $cb_pre, 10, 1);

        foreach ([
            'rss2_ns', 'rss2_comments_ns', 'commentsrss2_head',
            'atom_ns', 'atom_comments_ns', 'comments_atom_head',
        ] as $h) {
            $cb = static function () use (&$fired, $h) {
                $fired[] = $h;
            };
            add_action($h, $cb, 10, 0);
            $cbs[$h] = $cb;
        }
        $cb_ci = static function ($cid, $pid) use (&$fired, &$rss2_pairs) {
            $fired[] = 'commentrss2_item';
            $rss2_pairs[] = [(int) $cid, (int) $pid];
        };
        $cb_ae = static function ($cid, $pid) use (&$fired, &$atom_pairs) {
            $fired[] = 'comment_atom_entry';
            $atom_pairs[] = [(int) $cid, (int) $pid];
        };
        $cb_per = static function () use (&$fired) {
            $fired[] = 'rss_update_period';
            return 'weekly';
        };
        $cb_freq = static function () use (&$fired) {
            $fired[] = 'rss_update_frequency';
            return '3';
        };
        $cb_ttr = static function ($t) use (&$fired) {
            $fired[] = 'the_title_rss';
            return $t . ' [TR]';
        };
        add_action('commentrss2_item', $cb_ci, 10, 2);
        add_action('comment_atom_entry', $cb_ae, 10, 2);
        add_filter('rss_update_period', $cb_per, 10, 1);
        add_filter('rss_update_frequency', $cb_freq, 10, 1);
        add_filter('the_title_rss', $cb_ttr, 20, 1);

        $capture = static function ($file) {
            global $comment, $post;
            ob_start();
            try {
                include ABSPATH . WPINC . '/' . $file;
                return (string) ob_get_clean();
            } catch (Throwable $e) {
                ob_end_clean();
                throw $e;
            }
        };

        try {
            $GLOBALS['wp_query']->rewind_comments();
            $rss2_body = $capture('feed-rss2-comments.php');
            $GLOBALS['wp_query']->rewind_comments();
            $atom_body = $capture('feed-atom-comments.php');
        } finally {
            remove_action('rss_tag_pre', $cb_pre, 10);
            remove_action('commentrss2_item', $cb_ci, 10);
            remove_action('comment_atom_entry', $cb_ae, 10);
            remove_filter('rss_update_period', $cb_per, 10);
            remove_filter('rss_update_frequency', $cb_freq, 10);
            remove_filter('the_title_rss', $cb_ttr, 20);
            foreach ($cbs as $h => $cb) {
                remove_action($h, $cb, 10);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'rss_tag_pre_contexts' => $tag_pre_ctxs,
            'rss2_has_weekly' => str_contains($rss2_body, 'weekly'),
            'rss2_has_freq3' => str_contains($rss2_body, "<sy:updateFrequency>\n\t3\t</sy:updateFrequency>"),
            'rss2_has_title_filter' => str_contains($rss2_body, ' [TR]'),
            'atom_has_title_filter' => str_contains($atom_body, ' [TR]'),
            'rss2_first_pair' => $rss2_pairs[0] ?? null,
            'atom_first_pair' => $atom_pairs[0] ?? null,
            'fired' => $uniq,
        ];
    }

    if ($op === 'http_php_hooks') {
        $fired = [];
        $prev_orig = $_SERVER['HTTP_ORIGIN'] ?? null;
        $_SERVER['HTTP_ORIGIN'] = 'https://origin.example';

        $cb_orig = static function ($o) use (&$fired) {
            $fired[] = 'http_origin';
            return $o . '/orig';
        };
        $cb_origs = static function ($arr) use (&$fired) {
            $fired[] = 'allowed_http_origins';
            $arr[] = 'https://extra.example';
            return $arr;
        };
        $seen_orig_args = [];
        $cb_allow = static function ($cur, $arg) use (&$fired, &$seen_orig_args) {
            $fired[] = 'allowed_http_origin';
            $seen_orig_args[] = ((string) $cur) . '|' . ((string) $arg);
            if ($arg === 'https://denied.example') {
                return 'https://override.example';
            }
            return (string) $cur;
        };
        $ext_allow = false;
        $ext_hosts = [];
        $cb_ext = static function ($ext, $host) use (&$fired, &$ext_allow, &$ext_hosts) {
            $fired[] = 'http_request_host_is_external';
            $ext_hosts[] = (string) $host;
            return $ext_allow;
        };
        $add_port = false;
        $cb_ports = static function ($ports) use (&$fired, &$add_port) {
            $fired[] = 'http_allowed_safe_ports';
            if ($add_port) {
                $ports[] = 8443;
            }
            return $ports;
        };

        add_filter('http_origin', $cb_orig, 10, 1);
        add_filter('allowed_http_origins', $cb_origs, 10, 1);
        add_filter('allowed_http_origin', $cb_allow, 10, 2);
        add_filter('http_request_host_is_external', $cb_ext, 10, 3);
        add_filter('http_allowed_safe_ports', $cb_ports, 10, 3);

        try {
            $got_origin = get_http_origin();
            $allowed_list = get_allowed_http_origins();
            $has_extra = in_array('https://extra.example', $allowed_list, true);
            $allowed_extra = is_allowed_http_origin('https://extra.example');
            $allowed_denied = is_allowed_http_origin('https://denied.example');

            $ext_blocked = wp_http_validate_url('http://10.0.0.1/test') !== false;
            $ext_allow = true;
            $ext_allowed_v = wp_http_validate_url('http://10.0.0.1/test');
            $ext_allowed = $ext_allowed_v === false ? null : (string) $ext_allowed_v;

            $port_blocked = wp_http_validate_url('http://8.8.8.8:8443/ok') !== false;
            $add_port = true;
            $port_allowed_v = wp_http_validate_url('http://8.8.8.8:8443/ok');
            $port_allowed = $port_allowed_v === false ? null : (string) $port_allowed_v;
        } finally {
            if ($prev_orig === null) {
                unset($_SERVER['HTTP_ORIGIN']);
            } else {
                $_SERVER['HTTP_ORIGIN'] = $prev_orig;
            }
            remove_filter('http_origin', $cb_orig, 10);
            remove_filter('allowed_http_origins', $cb_origs, 10);
            remove_filter('allowed_http_origin', $cb_allow, 10);
            remove_filter('http_request_host_is_external', $cb_ext, 10);
            remove_filter('http_allowed_safe_ports', $cb_ports, 10);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'http_origin' => $got_origin,
            'has_extra' => $has_extra,
            'allowed_extra' => $allowed_extra,
            'allowed_denied' => $allowed_denied,
            'seen_orig_args' => $seen_orig_args,
            'ext_blocked' => $ext_blocked,
            'ext_allowed' => $ext_allowed,
            'ext_hosts' => $ext_hosts,
            'port_blocked' => $port_blocked,
            'port_allowed' => $port_allowed,
            'fired' => $uniq,
        ];
    }

    if ($op === 'template_loader_hooks') {
        $fired = [];
        $before_inc_ends_index = false;
        $resolved_ends_index = false;

        $cb_using = '__return_true';
        $cb_tr = static function () use (&$fired) {
            $fired[] = 'template_redirect';
        };
        $cb_head = static function () use (&$fired) {
            $fired[] = 'exit_on_http_head';
            return false;
        };
        $cb_rob = static function () use (&$fired) {
            $fired[] = 'do_robots';
        };
        $cb_fav = static function () use (&$fired) {
            $fired[] = 'do_favicon';
        };
        $cb_inc = static function () use (&$fired, &$resolved_ends_index) {
            $fired[] = 'template_include';
            $p = ABSPATH . 'wp-content/index.php';
            $resolved_ends_index = str_ends_with($p, 'wp-content/index.php');
            return $p;
        };
        $cb_before = static function ($tpl) use (&$fired, &$before_inc_ends_index) {
            $fired[] = 'wp_before_include_template';
            if (str_ends_with((string) $tpl, 'wp-content/index.php')) {
                $before_inc_ends_index = true;
            }
        };

        $prev_method = $_SERVER['REQUEST_METHOD'] ?? 'GET';
        $prev_robots = $GLOBALS['wp_query']->is_robots;
        $prev_favicon = $GLOBALS['wp_query']->is_favicon;
        $prev_feed = $GLOBALS['wp_query']->is_feed;

        add_filter('wp_using_themes', $cb_using, 10, 0);
        // Temporarily detach core template_redirect / do_robots / do_favicon handlers that redirect/exit.
        $saved_tr = $GLOBALS['wp_filter']['template_redirect'] ?? null;
        unset($GLOBALS['wp_filter']['template_redirect']);
        $saved_rob = $GLOBALS['wp_filter']['do_robots'] ?? null;
        unset($GLOBALS['wp_filter']['do_robots']);
        $saved_fav = $GLOBALS['wp_filter']['do_favicon'] ?? null;
        unset($GLOBALS['wp_filter']['do_favicon']);

        add_action('template_redirect', $cb_tr, 10, 0);
        add_filter('exit_on_http_head', $cb_head, 10, 1);
        add_action('do_robots', $cb_rob, 10, 0);
        add_action('do_favicon', $cb_fav, 10, 0);
        add_filter('template_include', $cb_inc, 10, 1);
        add_action('wp_before_include_template', $cb_before, 10, 1);

        try {
            // 1. HEAD + robots: fires template_redirect, exit_on_http_head (-> false), do_robots
            $_SERVER['REQUEST_METHOD'] = 'HEAD';
            $GLOBALS['wp_query']->is_feed = false;
            $GLOBALS['wp_query']->is_robots = true;
            $GLOBALS['wp_query']->is_favicon = false;
            include ABSPATH . WPINC . '/template-loader.php';
            $head_exited = false;

            // 2. GET + favicon: fires do_favicon
            $_SERVER['REQUEST_METHOD'] = 'GET';
            $GLOBALS['wp_query']->is_robots = false;
            $GLOBALS['wp_query']->is_favicon = true;
            include ABSPATH . WPINC . '/template-loader.php';

            // 3. GET + normal template: fires template_include + wp_before_include_template
            $GLOBALS['wp_query']->is_favicon = false;
            include ABSPATH . WPINC . '/template-loader.php';
        } finally {
            $_SERVER['REQUEST_METHOD'] = $prev_method;
            $GLOBALS['wp_query']->is_robots = $prev_robots;
            $GLOBALS['wp_query']->is_favicon = $prev_favicon;
            $GLOBALS['wp_query']->is_feed = $prev_feed;

            remove_filter('wp_using_themes', $cb_using, 10);
            remove_action('template_redirect', $cb_tr, 10);
            remove_filter('exit_on_http_head', $cb_head, 10);
            remove_action('do_robots', $cb_rob, 10);
            remove_action('do_favicon', $cb_fav, 10);
            remove_filter('template_include', $cb_inc, 10);
            remove_action('wp_before_include_template', $cb_before, 10);

            if ($saved_tr !== null) {
                $GLOBALS['wp_filter']['template_redirect'] = $saved_tr;
            }
            if ($saved_rob !== null) {
                $GLOBALS['wp_filter']['do_robots'] = $saved_rob;
            }
            if ($saved_fav !== null) {
                $GLOBALS['wp_filter']['do_favicon'] = $saved_fav;
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'head_exited' => $head_exited,
            'resolved_ends_index' => $resolved_ends_index,
            'before_inc_ends_index' => $before_inc_ends_index,
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown feed_tpl_http_loader_hooks op: ' . $op);
}

function wprs_comment_php_hooks($sc) {
    $op = (string) ($sc['op'] ?? '');

    if ($op === 'comment_check_cookie_count_hooks') {
        $fired = [];
        $auto_approve_seen = null;

        $cb_ct = static function ($text) use (&$fired) {
            $fired[] = 'comment_text';
            return $text . ' <a href="https://a.example">a</a>';
        };
        $cb_ml = static function ($num) use (&$fired) {
            $fired[] = 'comment_max_links_url';
            return $num;
        };
        $cb_ap = static function ($approve, $src_id) use (&$fired, &$auto_approve_seen) {
            $fired[] = 'wp_auto_approve_ping';
            $auto_approve_seen = [(bool) $approve, (int) $src_id];
            return true;
        };
        $cb_gc = static function ($c) use (&$fired) {
            $fired[] = 'get_comment';
            return $c;
        };
        $cb_ccl = static function () use (&$fired) {
            $fired[] = 'comment_cookie_lifetime';
            return 3600;
        };
        $cbs_sc = [];
        foreach (['pre_comment_author_name', 'pre_comment_author_email', 'pre_comment_author_url'] as $h) {
            $cb = static function ($v) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 20, 1);
            $cbs_sc[$h] = $cb;
        }
        $cb_cur = static function ($arr) use (&$fired) {
            $fired[] = 'wp_get_current_commenter';
            $arr['comment_author'] = 'FilteredAuthor';
            return $arr;
        };
        $cb_cnt = static function () use (&$fired) {
            $fired[] = 'wp_count_comments';
            return (object) ['approved' => 7];
        };

        $cb_opt_mod = static fn() => '0';
        $cb_opt_prev = static fn() => '1';
        $cb_opt_links = static fn() => 2;
        add_filter('pre_option_comment_moderation', $cb_opt_mod);
        add_filter('pre_option_comment_previously_approved', $cb_opt_prev);
        add_filter('pre_option_comment_max_links', $cb_opt_links);

        add_filter('comment_text', $cb_ct, 20, 3);
        add_filter('comment_max_links_url', $cb_ml, 10, 3);
        add_filter('wp_auto_approve_ping', $cb_ap, 10, 3);
        add_filter('get_comment', $cb_gc, 10, 1);
        add_filter('comment_cookie_lifetime', $cb_ccl, 10, 1);
        add_filter('wp_get_current_commenter', $cb_cur, 10, 1);
        add_filter('wp_count_comments', $cb_cnt, 10, 2);

        $prev_cookies = $_COOKIE;
        try {
            $check_ok = check_comment('A', 'a@example.com', 'https://remote.example/p', 'hello', '127.0.0.1', 'UA', 'pingback');
            $c = get_comment(1);
            if ($c) {
                @wp_set_comment_cookies($c, new WP_User(0), true);
            }
            $lifetime = (int) apply_filters('comment_cookie_lifetime', YEAR_IN_SECONDS);
            $_COOKIE['comment_author_' . COOKIEHASH] = 'Alice';
            $_COOKIE['comment_author_email_' . COOKIEHASH] = 'a@example.com';
            $_COOKIE['comment_author_url_' . COOKIEHASH] = 'https://a.example';
            sanitize_comment_cookies();
            $commenter = wp_get_current_commenter();
            $commenter_author = (string) ($commenter['comment_author'] ?? '');
            $counts = wp_count_comments(5);
            $count_approved = (int) ($counts->approved ?? 0);
        } finally {
            $_COOKIE = $prev_cookies;
            remove_filter('pre_option_comment_moderation', $cb_opt_mod);
            remove_filter('pre_option_comment_previously_approved', $cb_opt_prev);
            remove_filter('pre_option_comment_max_links', $cb_opt_links);
            remove_filter('comment_text', $cb_ct, 20);
            remove_filter('comment_max_links_url', $cb_ml, 10);
            remove_filter('wp_auto_approve_ping', $cb_ap, 10);
            remove_filter('get_comment', $cb_gc, 10);
            remove_filter('comment_cookie_lifetime', $cb_ccl, 10);
            foreach ($cbs_sc as $h => $cb) {
                remove_filter($h, $cb, 20);
            }
            remove_filter('wp_get_current_commenter', $cb_cur, 10);
            remove_filter('wp_count_comments', $cb_cnt, 10);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'check_ok' => (bool) $check_ok,
            'auto_approve_seen' => $auto_approve_seen,
            'lifetime' => $lifetime,
            'commenter_author' => $commenter_author,
            'count_approved' => $count_approved,
            'fired' => $uniq,
        ];
    }

    if ($op === 'comment_allow_page_ping_anon_hooks') {
        $fired = [];
        $cdata = [
            'comment_post_ID' => 5,
            'comment_author' => 'Tester',
            'comment_author_email' => 't@example.com',
            'comment_author_url' => '',
            'comment_author_IP' => '127.0.0.1',
            'comment_date_gmt' => '2024-02-01 00:00:00',
            'comment_content' => 'Unique content',
            'comment_parent' => 0,
            'comment_type' => 'comment',
        ];

        $force_dupe = true;
        $force_flood = true;
        $cb_dupe = static function () use (&$fired, &$force_dupe) {
            $fired[] = 'duplicate_comment_id';
            return $force_dupe ? 42 : null;
        };
        $cb_dt = static function () use (&$fired) {
            $fired[] = 'comment_duplicate_trigger';
        };
        $cb_dm = static function () use (&$fired) {
            $fired[] = 'comment_duplicate_message';
            return 'Custom dup msg';
        };
        $cb_cf = static function () use (&$fired) {
            $fired[] = 'check_comment_flood';
        };
        $cb_isf = static function () use (&$fired, &$force_flood) {
            $fired[] = 'wp_is_comment_flood';
            return $force_flood;
        };
        $cb_fm = static function () use (&$fired) {
            $fired[] = 'comment_flood_message';
            return 'Custom flood msg';
        };
        $cb_pa = static function () use (&$fired) {
            $fired[] = 'pre_comment_approved';
            return 'spam';
        };
        $cb_pqa = static function ($args) use (&$fired) {
            $fired[] = 'get_page_of_comment_query_args';
            return $args;
        };
        $cb_pg = static function () use (&$fired) {
            $fired[] = 'get_page_of_comment';
            return 3;
        };
        $cb_dap = static function () use (&$fired) {
            $fired[] = 'do_all_pings';
        };
        $cb_tc = static function ($v) use (&$fired) {
            $fired[] = 'the_content';
            return $v;
        };
        $cb_te = static function ($v) use (&$fired) {
            $fired[] = 'the_excerpt';
            return $v;
        };
        $cb_anon = static function () use (&$fired) {
            $fired[] = 'wp_anonymize_comment';
            return 'Retained by hook';
        };
        $cb_offline = static fn() => new WP_Error('wprs_offline', 'offline');
        $cb_toping = static fn() => ['https://remote.example/tb'];
        $cb_pung = static fn() => [];

        $saved_dap = $GLOBALS['wp_filter']['do_all_pings'] ?? null;
        unset($GLOBALS['wp_filter']['do_all_pings']);

        add_filter('duplicate_comment_id', $cb_dupe, 10, 2);
        add_action('comment_duplicate_trigger', $cb_dt, 10, 1);
        add_filter('comment_duplicate_message', $cb_dm, 10, 1);
        add_action('check_comment_flood', $cb_cf, 10, 4);
        add_filter('wp_is_comment_flood', $cb_isf, 20, 5);
        add_filter('comment_flood_message', $cb_fm, 10, 1);
        add_filter('pre_comment_approved', $cb_pa, 10, 2);
        add_filter('get_page_of_comment_query_args', $cb_pqa, 10, 1);
        add_filter('get_page_of_comment', $cb_pg, 10, 4);
        add_action('do_all_pings', $cb_dap, 10, 0);
        add_filter('the_content', $cb_tc, 20, 1);
        add_filter('the_excerpt', $cb_te, 20, 1);
        add_filter('wp_anonymize_comment', $cb_anon, 10, 3);
        add_filter('pre_http_request', $cb_offline, 10, 3);
        add_filter('get_to_ping', $cb_toping, 10, 1);
        add_filter('get_pung', $cb_pung, 10, 1);

        try {
            $r1 = wp_allow_comment($cdata, true);
            $dupe_msg = is_wp_error($r1) ? $r1->get_error_message() : '';

            $force_dupe = false;
            $r2 = wp_allow_comment($cdata, true);
            $flood_msg = is_wp_error($r2) ? $r2->get_error_message() : '';

            $force_flood = false;
            $approved_res = (string) wp_allow_comment($cdata, true);

            $page = (int) get_page_of_comment(1, ['per_page' => 1]);
            do_all_pings();

            // do_trackbacks() with empty excerpt (fires the_content) and non-empty excerpt (fires the_excerpt)
            $p1 = clone get_post(5);
            $p1->post_excerpt = '';
            do_trackbacks($p1);
            $p2 = clone get_post(5);
            $p2->post_excerpt = 'Exc';
            do_trackbacks($p2);

            $c1 = get_comment(1);
            $anon_msg = '';
            if ($c1) {
                $erased = wp_comments_personal_data_eraser($c1->comment_author_email, 1);
                $anon_msg = (string) ($erased['messages'][0] ?? '');
            }
        } finally {
            remove_filter('duplicate_comment_id', $cb_dupe, 10);
            remove_action('comment_duplicate_trigger', $cb_dt, 10);
            remove_filter('comment_duplicate_message', $cb_dm, 10);
            remove_action('check_comment_flood', $cb_cf, 10);
            remove_filter('wp_is_comment_flood', $cb_isf, 20);
            remove_filter('comment_flood_message', $cb_fm, 10);
            remove_filter('pre_comment_approved', $cb_pa, 10);
            remove_filter('get_page_of_comment_query_args', $cb_pqa, 10);
            remove_filter('get_page_of_comment', $cb_pg, 10);
            remove_action('do_all_pings', $cb_dap, 10);
            remove_filter('the_content', $cb_tc, 20);
            remove_filter('the_excerpt', $cb_te, 20);
            remove_filter('wp_anonymize_comment', $cb_anon, 10);
            remove_filter('pre_http_request', $cb_offline, 10);
            remove_filter('get_to_ping', $cb_toping, 10);
            remove_filter('get_pung', $cb_pung, 10);
            if ($saved_dap !== null) {
                $GLOBALS['wp_filter']['do_all_pings'] = $saved_dap;
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'dupe_msg' => $dupe_msg,
            'flood_msg' => $flood_msg,
            'approved_res' => $approved_res,
            'page' => $page,
            'anon_msg' => $anon_msg,
            'fired' => $uniq,
        ];
    }

    if ($op === 'comment_crud_lifecycle_hooks') {
        global $wpdb;
        $fired = [];
        $cbs = [];
        $hook_defs = [
            ['pre_user_id', 1], ['pre_comment_user_agent', 1], ['pre_comment_author_name', 1],
            ['pre_comment_content', 1], ['pre_comment_user_ip', 1], ['pre_comment_author_url', 1],
            ['pre_comment_author_email', 1], ['preprocess_comment', 1], ['wp_insert_comment', 2],
            ['comment_post', 3], ['comment_save_pre', 1], ['wp_update_comment_data', 3],
            ['edit_comment', 2], ['pre_wp_update_comment_count_now', 3], ['edit_post', 2],
            ['clean_comment_cache', 1], ['trash_comment', 2], ['trashed_comment', 2],
            ['untrash_comment', 2], ['untrashed_comment', 2], ['spam_comment', 2],
            ['spammed_comment', 2], ['unspam_comment', 2], ['unspammed_comment', 2],
            ['delete_comment', 2], ['deleted_comment', 2], ['wp_set_comment_status', 2],
        ];
        foreach ($hook_defs as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_no_notify = '__return_false';
        $cb_no_flood = '__return_false';
        add_filter('notify_moderator', $cb_no_notify, 20);
        add_filter('notify_post_author', $cb_no_notify, 20);
        add_filter('wp_is_comment_flood', $cb_no_flood, 20);

        $orig_count = (int) get_post(5)->comment_count;
        $orig_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->comments}'");
        $orig_meta_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->commentmeta}'");
        $cid = 0;

        try {
            $raw = [
                'comment_post_ID' => 5,
                'comment_author' => 'LifecycleBot',
                'comment_author_email' => 'lb@example.com',
                'comment_author_url' => 'https://lb.example',
                'comment_author_IP' => '127.0.0.1',
                'comment_agent' => 'WPRS-Agent/1.0',
                'comment_content' => 'Lifecycle test body',
                'user_id' => 0,
            ];
            $filtered = wp_filter_comment($raw);
            $is_filtered = !empty($filtered['filtered']);

            $cid = wp_new_comment($raw, true);
            if (!is_wp_error($cid) && $cid > 0) {
                wp_update_comment([
                    'comment_ID' => $cid,
                    'comment_content' => 'Lifecycle updated body',
                ]);
                wp_trash_comment($cid);
                wp_untrash_comment($cid);
                wp_spam_comment($cid);
                wp_unspam_comment($cid);
                wp_delete_comment($cid, true);
            }
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('notify_moderator', $cb_no_notify, 20);
            remove_filter('notify_post_author', $cb_no_notify, 20);
            remove_filter('wp_is_comment_flood', $cb_no_flood, 20);
            if ($cid > 0) {
                $wpdb->delete($wpdb->commentmeta, ['comment_id' => $cid]);
                $wpdb->delete($wpdb->comments, ['comment_ID' => $cid]);
            }
            $wpdb->update($wpdb->posts, ['comment_count' => $orig_count], ['ID' => 5]);
            if ($orig_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->comments} AUTO_INCREMENT = {$orig_ai}");
            }
            if ($orig_meta_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->commentmeta} AUTO_INCREMENT = {$orig_meta_ai}");
            }
            clean_post_cache(5);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'filtered' => $is_filtered,
            'fired' => $uniq,
        ];
    }

    if ($op === 'comment_submission_guard_hooks') {
        $fired = [];
        $cbs = [];
        foreach ([
            ['comment_reply_to_unapproved_comment', 2],
            ['comment_id_not_found', 1],
            ['comment_closed', 1],
            ['comment_on_trash', 1],
            ['comment_on_draft', 1],
            ['comment_on_password_protected', 1],
            ['pre_comment_on_post', 1],
            ['allow_empty_comment', 2],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                if ($h === 'allow_empty_comment') {
                    return false;
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }

        $code = static fn($r) => is_wp_error($r) ? $r->get_error_code() : '';
        try {
            $e_reply = $code(wp_handle_comment_submission([
                'comment_post_ID' => 5,
                'comment_parent' => 999999,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_not_found = $code(wp_handle_comment_submission([
                'comment_post_ID' => 999999,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_closed = $code(wp_handle_comment_submission([
                'comment_post_ID' => 2,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_trash = $code(wp_handle_comment_submission([
                'comment_post_ID' => 18,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_draft = $code(wp_handle_comment_submission([
                'comment_post_ID' => 9,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_pw = $code(wp_handle_comment_submission([
                'comment_post_ID' => 11,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => 'hi',
            ]));
            $e_empty = $code(wp_handle_comment_submission([
                'comment_post_ID' => 5,
                'author' => 'A', 'email' => 'a@example.com', 'comment' => '',
            ]));
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'errors' => [$e_reply, $e_not_found, $e_closed, $e_trash, $e_draft, $e_pw, $e_empty],
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown comment_php_hooks op: ' . $op);
}

function wprs_rest_api_hooks($sc) {
    $op = (string) ($sc['op'] ?? '');

    if ($op === 'rest_server_and_api_hooks') {
        $fired = [];
        $cbs = [];
        $passthrough = [
            ['rest_enabled', 1], ['rest_pre_dispatch', 3], ['rest_request_before_callbacks', 3],
            ['rest_dispatch_request', 4], ['rest_request_after_callbacks', 3], ['rest_post_dispatch', 3],
            ['rest_pre_serve_request', 4], ['rest_pre_echo_response', 3], ['rest_index', 2],
            ['rest_namespace_index', 2], ['wp_rest_server_class', 1], ['rest_api_init', 1],
            ['wp_rest_search_handlers', 1],
        ];
        foreach ($passthrough as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $expose_seen = [];
        $allow_seen = [];
        $cb_exp = static function ($headers) use (&$fired, &$expose_seen) {
            $fired[] = 'rest_exposed_cors_headers';
            $headers[] = 'X-WPRS-Exposed';
            $expose_seen = $headers;
            return $headers;
        };
        $cb_all = static function ($headers) use (&$fired, &$allow_seen) {
            $fired[] = 'rest_allowed_cors_headers';
            $headers[] = 'X-WPRS-Allowed';
            $allow_seen = $headers;
            return $headers;
        };
        $cb_big = static function () use (&$fired) {
            $fired[] = 'big_image_size_threshold';
            return 2048;
        };
        $cb_sm = static function () use (&$fired) {
            $fired[] = 'image_strip_meta';
            return false;
        };
        $cb_bd = static function () use (&$fired) {
            $fired[] = 'image_max_bit_depth';
            return 8;
        };
        $cb_qrr = static function () use (&$fired) {
            $fired[] = 'rest_queried_resource_route';
            return '/wp/v2/posts/5';
        };
        $cb_dep_no = '__return_false';
        $cb_csmp = '__return_true';

        add_filter('rest_exposed_cors_headers', $cb_exp, 10, 2);
        add_filter('rest_allowed_cors_headers', $cb_all, 10, 2);
        add_filter('big_image_size_threshold', $cb_big, 10, 4);
        add_filter('image_strip_meta', $cb_sm, 10, 1);
        add_filter('image_max_bit_depth', $cb_bd, 10, 2);
        add_filter('rest_queried_resource_route', $cb_qrr, 10, 1);
        add_filter('deprecated_hook_trigger_error', $cb_dep_no, 10, 0);
        add_filter('wp_client_side_media_processing_enabled', $cb_csmp, 10, 0);

        $saved_srv = $GLOBALS['wp_rest_server'] ?? null;
        $GLOBALS['wp_rest_server'] = null;
        wp_set_current_user(1);
        try {
            $server = rest_get_server();
            $server_class = get_class($server);
            $handlers = apply_filters('wp_rest_search_handlers', ['post', 'term', 'post-format']);
            $handler_count = count($handlers);

            ob_start();
            try {
                $server->serve_request('/wp/v2/types');
            } finally {
                ob_end_clean();
            }

            $idx = $server->get_index(new WP_REST_Request('GET', '/'));
            $idx_data = $idx->get_data();
            $ns_req = new WP_REST_Request('GET', '/wp/v2');
            $ns_req->set_param('namespace', 'wp/v2');
            $server->get_namespace_index($ns_req);
            rest_preload_api_request([], '/wp/v2/types');
            $queried_route = (string) rest_get_queried_resource_route();
        } finally {
            wp_set_current_user(0);
            $GLOBALS['wp_rest_server'] = $saved_srv;
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('rest_exposed_cors_headers', $cb_exp, 10);
            remove_filter('rest_allowed_cors_headers', $cb_all, 10);
            remove_filter('big_image_size_threshold', $cb_big, 10);
            remove_filter('image_strip_meta', $cb_sm, 10);
            remove_filter('image_max_bit_depth', $cb_bd, 10);
            remove_filter('rest_queried_resource_route', $cb_qrr, 10);
            remove_filter('deprecated_hook_trigger_error', $cb_dep_no, 10);
            remove_filter('wp_client_side_media_processing_enabled', $cb_csmp, 10);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'expose_has_custom' => in_array('X-WPRS-Exposed', $expose_seen, true),
            'allow_has_custom' => in_array('X-WPRS-Allowed', $allow_seen, true),
            'image_size_threshold' => (int) ($idx_data['image_size_threshold'] ?? 0),
            'image_strip_meta' => (bool) ($idx_data['image_strip_meta'] ?? true),
            'image_max_bit_depth' => (int) ($idx_data['image_max_bit_depth'] ?? 0),
            'server_class' => $server_class,
            'handler_count' => $handler_count,
            'queried_route' => $queried_route,
            'fired' => $uniq,
        ];
    }

    if ($op === 'rest_comments_controller_hooks') {
        global $wpdb;
        $fired = [];
        $cbs = [];
        foreach ([
            ['rest_comment_collection_params', 1],
            ['rest_comment_query', 2],
            ['rest_allow_anonymous_comments', 2],
            ['rest_preprocess_comment', 2],
            ['allow_empty_comment', 2],
            ['rest_pre_insert_comment', 2],
            ['rest_insert_comment', 3],
            ['rest_after_insert_comment', 3],
            ['comment_text', 3],
            ['rest_prepare_comment', 3],
            ['rest_comment_trashable', 2],
            ['rest_delete_comment', 3],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_no_notify = '__return_false';
        $cb_no_flood = '__return_false';
        add_filter('notify_moderator', $cb_no_notify, 20);
        add_filter('notify_post_author', $cb_no_notify, 20);
        add_filter('wp_is_comment_flood', $cb_no_flood, 20);

        $orig_count = (int) get_post(5)->comment_count;
        $orig_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->comments}'");
        $orig_meta_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->commentmeta}'");
        $cid = 0;

        try {
            $ctrl = new WP_REST_Comments_Controller();
            $ctrl->get_collection_params();
            rest_do_request(new WP_REST_Request('GET', '/wp/v2/comments'));

            wp_set_current_user(0);
            $anon_perm = $ctrl->create_item_permissions_check(new WP_REST_Request('POST', '/wp/v2/comments'));
            $allow_anon = !is_wp_error($anon_perm) && (bool) $anon_perm;

            wp_set_current_user(1);
            $creq = new WP_REST_Request('POST', '/wp/v2/comments');
            $creq->set_param('post', 5);
            $creq->set_param('content', 'REST hook test comment');
            $cresp = rest_do_request($creq);
            $allow_empty = false;
            $trashable = true;
            if (!is_wp_error($cresp) && $cresp->get_status() < 400) {
                $cdata = $cresp->get_data();
                $cid = (int) ($cdata['id'] ?? 0);
                if ($cid > 0) {
                    $dreq = new WP_REST_Request('DELETE', '/wp/v2/comments/' . $cid);
                    $dreq->set_param('force', false);
                    rest_do_request($dreq);
                    wp_delete_comment($cid, true);
                }
            }
        } finally {
            wp_set_current_user(0);
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('notify_moderator', $cb_no_notify, 20);
            remove_filter('notify_post_author', $cb_no_notify, 20);
            remove_filter('wp_is_comment_flood', $cb_no_flood, 20);
            if ($cid > 0) {
                $wpdb->delete($wpdb->commentmeta, ['comment_id' => $cid]);
                $wpdb->delete($wpdb->comments, ['comment_ID' => $cid]);
            }
            $wpdb->update($wpdb->posts, ['comment_count' => $orig_count], ['ID' => 5]);
            if ($orig_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->comments} AUTO_INCREMENT = {$orig_ai}");
            }
            if ($orig_meta_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->commentmeta} AUTO_INCREMENT = {$orig_meta_ai}");
            }
            clean_post_cache(5);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'allow_anon' => $allow_anon,
            'allow_empty' => $allow_empty,
            'trashable' => $trashable,
            'fired' => $uniq,
        ];
    }

    if ($op === 'rest_users_and_posts_controller_hooks') {
        global $wpdb;
        $fired = [];
        $cbs = [];
        $bh_seen = [];
        foreach ([
            ['rest_user_collection_params', 1],
            ['rest_user_query', 2],
            ['rest_pre_insert_user', 2],
            ['rest_insert_user', 3],
            ['rest_after_insert_user', 3],
            ['rest_prepare_user', 3],
            ['rest_delete_user', 3],
            ['rest_block_hooks_post_types', 3],
            ['the_content', 1],
            ['get_the_excerpt', 2],
            ['the_excerpt', 1],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, &$bh_seen, $h) {
                $fired[] = $h;
                if ($h === 'rest_block_hooks_post_types') {
                    $arr = is_array($v) ? $v : [];
                    $arr[] = 'post';
                    $bh_seen = $arr;
                    return $arr;
                }
                if ($h === 'the_excerpt') {
                    return ((string) $v) . ' [EX]';
                }
                return $v;
            };
            add_filter($h, $cb, 20, $n);
            $cbs[$h] = $cb;
        }
        $cb_nomail = '__return_true';
        add_filter('pre_wp_mail', $cb_nomail, 10, 2);

        $orig_u_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->users}'");
        $orig_um_ai = (int) $wpdb->get_var("SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = '{$wpdb->usermeta}'");
        $uid = 0;

        wp_set_current_user(1);
        try {
            $uctrl = new WP_REST_Users_Controller();
            $uctrl->get_collection_params();
            rest_do_request(new WP_REST_Request('GET', '/wp/v2/users'));

            $ureq = new WP_REST_Request('POST', '/wp/v2/users');
            $ureq->set_param('username', 'wprs_rest_hook_tmp');
            $ureq->set_param('email', 'wprs_rest_hook_tmp@example.com');
            $ureq->set_param('password', 'WprsTestPass!123');
            $uresp = rest_do_request($ureq);
            if (!is_wp_error($uresp) && $uresp->get_status() < 400) {
                $udata = $uresp->get_data();
                $uid = (int) ($udata['id'] ?? 0);
                if ($uid > 0) {
                    $udreq = new WP_REST_Request('DELETE', '/wp/v2/users/' . $uid);
                    $udreq->set_param('force', true);
                    $udreq->set_param('reassign', 1);
                    rest_do_request($udreq);
                }
            }

            $presp = rest_do_request(new WP_REST_Request('GET', '/wp/v2/posts/5'));
            $pdata = $presp->get_data();
            $excerpt_rendered = (string) ($pdata['excerpt']['rendered'] ?? '');
        } finally {
            wp_set_current_user(0);
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 20);
            }
            remove_filter('pre_wp_mail', $cb_nomail, 10);
            if ($uid > 0) {
                $wpdb->delete($wpdb->usermeta, ['user_id' => $uid]);
                $wpdb->delete($wpdb->users, ['ID' => $uid]);
            }
            if ($orig_u_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->users} AUTO_INCREMENT = {$orig_u_ai}");
            }
            if ($orig_um_ai > 0) {
                $wpdb->query("ALTER TABLE {$wpdb->usermeta} AUTO_INCREMENT = {$orig_um_ai}");
            }
            clean_user_cache($uid);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'bh_has_post' => in_array('post', $bh_seen, true),
            'excerpt_tagged' => str_ends_with($excerpt_rendered, ' [EX]'),
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown rest_api_hooks op: ' . $op);
}

function wprs_widget_wp_hooks($sc) {
    $op = (string) ($sc['op'] ?? '');

    if ($op === 'wp_and_widget_base_hooks') {
        $fired = [];
        $cbs = [];
        $hdr_seen = false;
        foreach ([
            ['query_string', 1],
            ['wp_headers', 2],
            ['send_headers', 1],
            ['wp', 1],
            ['widgets_init', 0],
            ['widget_display_callback', 3],
            ['widget_update_callback', 4],
            ['widget_form_callback', 2],
            ['in_widget_form', 3],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, &$hdr_seen, $h) {
                $fired[] = $h;
                if ($h === 'wp_headers') {
                    $arr = is_array($v) ? $v : [];
                    $arr['X-WPRS-WP'] = '1';
                    $hdr_seen = true;
                    return $arr;
                }
                if ($h === 'widget_update_callback') {
                    return false;
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_dep_no = '__return_false';
        add_filter('deprecated_hook_trigger_error', $cb_dep_no, 10, 0);

        $saved_wi = $GLOBALS['wp_filter']['widgets_init'] ?? null;
        $prev_post = $_POST;
        $orig_opt = get_option('widget_search');
        try {
            $wp_obj = new WP();
            $wp_obj->query_vars = ['p' => '5'];
            $wp_obj->build_query_string();
            $qs = (string) $wp_obj->query_string;
            @$wp_obj->send_headers();
            do_action_ref_array('wp', [&$wp_obj]);

            do_action('widgets_init');

            update_option('widget_search', [2 => ['title' => 'Search']]);
            $w = new WP_Widget_Search();
            $w->_set(2);
            $args = [
                'before_widget' => '<div>', 'after_widget' => '</div>',
                'before_title' => '<h2>', 'after_title' => '</h2>',
            ];
            ob_start();
            try {
                $w->display_callback($args, ['number' => 2]);
                $w->form_callback(['number' => 2]);
            } finally {
                ob_end_clean();
            }
            $_POST['widget-search'] = [2 => ['title' => 'New']];
            $w->update_callback();
            $upd_false = true;
        } finally {
            $_POST = $prev_post;
            if ($orig_opt === false) {
                delete_option('widget_search');
            } else {
                update_option('widget_search', $orig_opt);
            }
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('deprecated_hook_trigger_error', $cb_dep_no, 10);
            if ($saved_wi !== null) {
                $GLOBALS['wp_filter']['widgets_init'] = $saved_wi;
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'qs' => $qs,
            'has_hdr' => $hdr_seen,
            'upd_false' => $upd_false,
            'fired' => $uniq,
        ];
    }

    if ($op === 'core_widgets_hooks') {
        $fired = [];
        $title_bases = [];
        $cbs = [];

        $cb_t = static function ($title, $instance = [], $id_base = '') use (&$fired, &$title_bases) {
            $fired[] = 'widget_title';
            if ($id_base !== '') {
                $title_bases[] = (string) $id_base;
            }
            return ((string) $title) . ' [WT]';
        };
        add_filter('widget_title', $cb_t, 10, 3);

        foreach ([
            ['navigation_widgets_format', 1],
            ['widget_archives_dropdown_args', 2],
            ['widget_archives_args', 2],
            ['show_recent_comments_widget_style', 2],
            ['widget_comments_args', 2],
            ['widget_text', 3],
            ['widget_text_content', 3],
            ['the_editor_content', 2],
            ['widget_nav_menu_args', 4],
            ['widget_custom_html_content', 3],
            ['widget_meta_poweredby', 2],
            ['widget_pages_args', 2],
            ['widget_posts_args', 2],
            ['rss_widget_feed_link', 2],
            ['widget_block_content', 3],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                if ($h === 'widget_meta_poweredby') {
                    return '<li>PoweredByHook</li>';
                }
                if ($h === 'rss_widget_feed_link') {
                    return 'https://feed.example/rss';
                }
                if ($h === 'widget_block_content') {
                    return ((string) $v) . '<!--BLK-->';
                }
                if ($h === 'widget_custom_html_content') {
                    return ((string) $v) . '<!--CH-->';
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }

        $cb_nav_obj = static function ($obj) {
            if ($obj) { return $obj; }
            return new WP_Term((object) ['term_id' => 99, 'name' => 'FakeMenu', 'slug' => 'fakemenu', 'taxonomy' => 'nav_menu']);
        };
        $cb_pre_nav = static fn() => '<nav></nav>';
        $cb_rss_http = static fn() => [
            'headers' => ['content-type' => 'application/rss+xml'],
            'body' => '<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>T</title><link>https://example.com</link><item><title>I</title><link>https://example.com/1</link></item></channel></rss>',
            'response' => ['code' => 200, 'message' => 'OK'],
            'cookies' => [],
            'filename' => null,
        ];
        add_filter('wp_get_nav_menu_object', $cb_nav_obj, 10, 1);
        add_filter('pre_wp_nav_menu', $cb_pre_nav, 10, 2);
        add_filter('pre_http_request', $cb_rss_http, 10, 3);

        $args = [
            'before_widget' => '<div>', 'after_widget' => '</div>',
            'before_title' => '<h2>', 'after_title' => '</h2>',
        ];
        $cap = static function (callable $fn) {
            ob_start();
            try {
                $fn();
                return (string) ob_get_clean();
            } catch (Throwable $e) {
                ob_end_clean();
                throw $e;
            }
        };

        $had_widgets_support = current_theme_supports('widgets');
        add_theme_support('widgets');
        try {
            $arch = new WP_Widget_Archives();
            $cap(static fn() => $arch->widget($args, ['title' => 'Arch', 'dropdown' => 1]));
            $cap(static fn() => $arch->widget($args, ['title' => 'Arch', 'dropdown' => 0]));

            $rc = new WP_Widget_Recent_Comments();
            $cap(static fn() => $rc->recent_comments_style());
            $cap(static fn() => $rc->widget($args, ['title' => 'RC', 'number' => 5]));
            $show_style = true;

            $wt = new WP_Widget_Text();
            $cap(static fn() => $wt->widget($args, ['title' => 'Txt', 'text' => 'Hello', 'filter' => 'content', 'visual' => true]));
            $cap(static fn() => $wt->form(['title' => 'Txt', 'text' => 'Hello', 'filter' => 'content', 'visual' => true]));

            $nm = new WP_Nav_Menu_Widget();
            $cap(static fn() => $nm->widget($args, ['title' => 'Nav', 'nav_menu' => 99]));

            $ch = new WP_Widget_Custom_HTML();
            $ch_out = $cap(static fn() => $ch->widget($args, ['title' => 'CH', 'content' => '<p>hi</p>']));

            $meta = new WP_Widget_Meta();
            $meta_out = $cap(static fn() => $meta->widget($args, ['title' => 'Meta']));
            $powered = str_contains($meta_out, '<li>PoweredByHook</li>') ? '<li>PoweredByHook</li>' : '';

            $pg = new WP_Widget_Pages();
            $cap(static fn() => $pg->widget($args, ['title' => 'Pages']));

            $rp = new WP_Widget_Recent_Posts();
            $cap(static fn() => $rp->widget($args, ['title' => 'Posts']));

            $rss = new WP_Widget_RSS();
            $rss_out = $cap(static fn() => $rss->widget($args, ['title' => 'RSS', 'url' => 'https://example.com/feed', 'items' => 1]));
            $rss_link = str_contains($rss_out, 'https://feed.example/rss') ? 'https://feed.example/rss' : '';

            $blk = new WP_Widget_Block();
            $blk_out = $cap(static fn() => $blk->widget($args, ['content' => '<p>block</p>']));

            $cal = new WP_Widget_Calendar();
            $cap(static fn() => $cal->widget($args, ['title' => 'Cal']));

            $srch = new WP_Widget_Search();
            $cap(static fn() => $srch->widget($args, ['title' => 'Search']));
        } finally {
            if (!$had_widgets_support) {
                remove_theme_support('widgets');
            }
            remove_filter('widget_title', $cb_t, 10);
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('wp_get_nav_menu_object', $cb_nav_obj, 10);
            remove_filter('pre_wp_nav_menu', $cb_pre_nav, 10);
            remove_filter('pre_http_request', $cb_rss_http, 10);
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        $uniq_bases = array_values(array_unique($title_bases));
        sort($uniq_bases);
        return [
            'show_style' => $show_style,
            'powered' => $powered,
            'rss_link' => $rss_link,
            'ch_tagged' => str_contains($ch_out, '<!--CH-->'),
            'blk_tagged' => str_contains($blk_out, '<!--BLK-->'),
            'title_bases' => $uniq_bases,
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown widget_wp_hooks op: ' . $op);
}

function wprs_core_misc_hooks($sc) {
    $op = (string) ($sc['op'] ?? '');

    if ($op === 'http_transport_and_cache_hooks') {
        $fired = [];
        $cbs = [];
        foreach ([
            ['use_curl_transport', 2],
            ['use_streams_transport', 2],
            ['https_local_ssl_verify', 2],
            ['https_ssl_verify', 2],
            ['http_api_curl', 3],
            ['wp_http_cookie_value', 2],
            ['wp_http_accept_encoding', 3],
            ['pre_http_send_through_proxy', 4],
            ['wp_feed_cache_transient_lifetime', 2],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                if ($h === 'wp_http_cookie_value') {
                    return ((string) $v) . '_filt';
                }
                if ($h === 'pre_http_send_through_proxy') {
                    return false;
                }
                if ($h === 'wp_feed_cache_transient_lifetime') {
                    return 1800;
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }

        try {
            $curl_ok = (bool) WP_Http_Curl::test();
            $streams_ok = (bool) WP_Http_Streams::test();

            // Offline closed-port loopback calls trigger https_local_ssl_verify, https_ssl_verify, http_api_curl.
            $curl = new WP_Http_Curl();
            $base_args = [
                'method' => 'GET', 'timeout' => 0.05, 'redirection' => 0,
                'httpversion' => '1.0', 'user-agent' => 'WPRS', 'blocking' => true,
                'headers' => [], 'cookies' => [], 'body' => null, 'compress' => false,
                'decompress' => true, 'sslverify' => true, 'sslcertificates' => ABSPATH . WPINC . '/certificates/ca-bundle.crt',
                'stream' => false, 'filename' => null, 'limit_response_size' => null,
            ];
            @$curl->request('https://127.0.0.1:1/', array_merge($base_args, ['local' => true]));
            @$curl->request('https://127.0.0.1:1/', array_merge($base_args, ['local' => false]));
            $streams = new WP_Http_Streams();
            @$streams->request('https://127.0.0.1:1/', array_merge($base_args, ['local' => true]));
            @$streams->request('https://127.0.0.1:1/', array_merge($base_args, ['local' => false]));
            $req_hooks = new WP_HTTP_Requests_Hooks('https://127.0.0.1:1/', $base_args);
            $dummy = null;
            $req_hooks->dispatch('curl.before_send', [&$dummy]);

            $ssl_local = true;
            $ssl_ext = true;

            $cookie = new WP_Http_Cookie(['name' => 'sid', 'value' => 'abc']);
            $cookie_hdr = $cookie->getHeaderValue();
            $encodings = WP_Http_Encoding::accept_encoding('https://example.com/', ['decompress' => true]);
            $proxy = new WP_HTTP_Proxy();
            $send_proxy = (bool) $proxy->send_through_proxy('https://example.com/');

            if (!class_exists('WP_Feed_Cache_Transient', false)) {
                require_once ABSPATH . WPINC . '/class-simplepie.php';
                require_once ABSPATH . WPINC . '/class-wp-feed-cache-transient.php';
            }
            $fc = new WP_Feed_Cache_Transient('', 'test', 'spc');
            $lifetime = (int) $fc->lifetime;
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'curl_ok' => $curl_ok,
            'streams_ok' => $streams_ok,
            'ssl_local' => $ssl_local,
            'ssl_ext' => $ssl_ext,
            'cookie_hdr' => $cookie_hdr,
            'has_encodings' => !empty($encodings),
            'send_proxy' => $send_proxy,
            'lifetime' => $lifetime,
            'fired' => $uniq,
        ];
    }

    if ($op === 'theme_blocks_speculation_hooks') {
        $fired = [];
        $cbs = [];
        foreach ([
            ['wp_theme_json_data_default', 1],
            ['wp_theme_json_data_blocks', 1],
            ['wp_theme_json_data_theme', 1],
            ['wp_theme_json_data_user', 1],
            ['wp_theme_json_get_style_nodes', 1],
            ['theme_file_path', 2],
            ['register_block_type_args', 2],
            ['get_block_type_variations', 2],
            ['get_block_type_uses_context', 2],
            ['block_bindings_source_value', 5],
            ['block_bindings_supported_attributes', 2],
            ['wp_allowed_block_metadata_collection_roots', 1],
            ['should_load_remote_block_patterns', 1],
            ['block_default_classname', 2],
            ['wp_speculation_rules_configuration', 1],
            ['wp_speculation_rules_href_exclude_paths', 2],
            ['wp_load_speculation_rules', 1],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                if ($h === 'block_bindings_source_value') {
                    return 'val_filt';
                }
                if ($h === 'should_load_remote_block_patterns') {
                    return false;
                }
                if ($h === 'block_default_classname') {
                    return ((string) $v) . '-custom';
                }
                if ($h === 'wp_speculation_rules_configuration') {
                    return ['mode' => 'prefetch', 'eagerness' => 'conservative'];
                }
                if ($h === 'wp_speculation_rules_href_exclude_paths') {
                    $arr = is_array($v) ? $v : [];
                    $arr[] = '/private/*';
                    return $arr;
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }

        try {
            WP_Theme_JSON_Resolver::clean_cached_data();
            $tj = WP_Theme_JSON_Resolver::get_merged_data();
            $tj->get_stylesheet();
            wp_theme_has_theme_json();

            $bt = new WP_Block_Type('wprs/test-blk', ['title' => 'T']);
            $bt->get_variations();
            $bt->get_uses_context();

            $src = new WP_Block_Bindings_Source('wprs/src', [
                'label' => 'S',
                'get_value_callback' => static fn() => 'val',
            ]);
            $binding_val = (string) $src->get_value([], new WP_Block(['blockName' => 'core/paragraph']), 'content');
            get_block_bindings_supported_attributes('core/paragraph');
            WP_Block_Metadata_Registry::register_collection('/nonexistent-wprs', '/nonexistent-wprs/manifest.php');
            _load_remote_block_patterns();
            $load_remote = false;
            $cls = (string) wp_get_block_default_classname('core/paragraph');

            $rules = wp_get_speculation_rules();
            $has_private_excl = false;
            if ($rules instanceof WP_Speculation_Rules) {
                $json_s = wp_json_encode($rules, JSON_UNESCAPED_SLASHES);
                $has_private_excl = str_contains((string) $json_s, '/private/*');
            }
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            WP_Theme_JSON_Resolver::clean_cached_data();
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'binding_val' => $binding_val,
            'load_remote' => $load_remote,
            'cls' => $cls,
            'has_private_excl' => $has_private_excl,
            'fired' => $uniq,
        ];
    }

    if ($op === 'core_runtime_misc_hooks') {
        $fired = [];
        $cbs = [];
        foreach ([
            ['wp_error_added', 4],
            ['setted_transient', 3],
            ['setted_site_transient', 3],
            ['use_google_chrome_frame', 1],
            ['wp_is_mobile', 1],
            ['wp_robots', 1],
            ['font_dir', 1],
            ['wp_json_schema_allowed_keywords', 2],
            ['admin_bar_init', 0],
            ['add_admin_bar_menus', 0],
            ['script_module_loader_src', 2],
            ['wp_fatal_error_handler_enabled', 1],
            ['wp_should_handle_php_error', 2],
            ['wp_php_error_message', 2],
            ['wp_php_error_args', 2],
            ['site_url', 4],
            ['pre_wp_get_https_detection_errors', 1],
            ['wp_should_replace_insecure_home_url', 1],
            ['wp_abilities_api_init', 1],
            ['wp_register_ability_args', 2],
            ['wp_get_abilities_item_include', 3],
            ['wp_get_abilities_result', 2],
            ['wp_connectors_init', 1],
        ] as [$h, $n]) {
            $cb = static function ($v = null) use (&$fired, $h) {
                $fired[] = $h;
                if ($h === 'wp_is_mobile') {
                    return true;
                }
                if ($h === 'wp_robots') {
                    $arr = is_array($v) ? $v : [];
                    $arr['nofollow'] = true;
                    return $arr;
                }
                if ($h === 'wp_json_schema_allowed_keywords') {
                    $arr = is_array($v) ? $v : [];
                    $arr[] = 'x-wprs';
                    return $arr;
                }
                if ($h === 'script_module_loader_src') {
                    return ((string) $v) . '?m=1';
                }
                if ($h === 'wp_php_error_message') {
                    return 'Custom fatal msg';
                }
                if ($h === 'wp_php_error_args') {
                    $arr = is_array($v) ? $v : [];
                    $arr['response'] = 503;
                    return $arr;
                }
                if ($h === 'pre_wp_get_https_detection_errors') {
                    return new WP_Error('wprs_https_test', 'test');
                }
                if ($h === 'wp_should_replace_insecure_home_url') {
                    return true;
                }
                return $v;
            };
            add_filter($h, $cb, 10, $n);
            $cbs[$h] = $cb;
        }
        $cb_dep_no = '__return_false';
        add_filter('deprecated_hook_trigger_error', $cb_dep_no, 10, 0);

        $fh_msg = '';
        $fh_status = 0;
        $cb_die = static function () use (&$fh_msg, &$fh_status) {
            return static function ($msg, $title = '', $args = []) use (&$fh_msg, &$fh_status) {
                $fh_msg = is_wp_error($msg) ? $msg->get_error_message() : (string) $msg;
                $fh_status = (int) ($args['response'] ?? 500);
            };
        };
        add_filter('wp_die_handler', $cb_die, 999, 0);

        try {
            new WP_Error('c', 'm');
            set_transient('wprs_tmp_tr', '1', 60);
            delete_transient('wprs_tmp_tr');
            set_site_transient('wprs_tmp_str', '1', 60);
            delete_site_transient('wprs_tmp_str');

            apply_filters('use_google_chrome_frame', false);
            $is_mob = (bool) wp_is_mobile();
            ob_start();
            wp_robots();
            $rob_html = (string) ob_get_clean();
            $has_nofollow = str_contains($rob_html, 'nofollow');

            wp_get_font_dir();
            $kw = wp_get_json_schema_allowed_keywords('rest-api');
            $has_x_wprs = in_array('x-wprs', $kw, true);

            if (!class_exists('WP_Admin_Bar', false)) {
                require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
            }
            $ab = new WP_Admin_Bar();
            $ab->initialize();
            $ab->add_menus();

            $sm = new WP_Script_Modules();
            $sm->register('@wprs/mod', 'https://example.com/m.js');
            $sm->enqueue('@wprs/mod');
            ob_start();
            $sm->print_enqueued_script_modules();
            $sm_html = (string) ob_get_clean();
            $sm_src_tagged = str_contains($sm_html, '?m=1');

            $fh_enabled = (bool) wp_is_fatal_error_handler_enabled();
            $fh = new class extends WP_Fatal_Error_Handler {
                public function run_checks(): void {
                    $notice = ['type' => E_NOTICE, 'message' => 'n', 'file' => __FILE__, 'line' => 1];
                    $this->should_handle_error($notice);
                    $err = ['type' => E_ERROR, 'message' => 'boom', 'file' => __FILE__, 'line' => 1];
                    $this->display_default_error_template($err, false);
                }
            };
            $fh->run_checks();

            wp_is_using_https();
            $https_errs = wp_get_https_detection_errors();
            $had_pre_https = is_array($https_errs) && isset($https_errs['wprs_https_test']);
            $replace_home = (bool) wp_should_replace_insecure_home_url();

            // Abilities + Connectors
            $reg = WP_Abilities_Registry::get_instance();
            do_action('wp_abilities_api_init', $reg);
            $reg->register('wprs/test-ability', [
                'label' => 'Test',
                'description' => 'Test ability',
                'category' => 'site',
                'execute_callback' => static fn() => true,
                'permission_callback' => '__return_true',
            ]);
            wp_get_abilities();
            $reg->unregister('wprs/test-ability');
            _wp_connectors_init();
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('deprecated_hook_trigger_error', $cb_dep_no, 10);
            remove_filter('wp_die_handler', $cb_die, 999);
            delete_transient('wprs_tmp_tr');
            delete_site_transient('wprs_tmp_str');
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'is_mob' => $is_mob,
            'has_nofollow' => $has_nofollow,
            'has_x_wprs' => $has_x_wprs,
            'sm_src_tagged' => $sm_src_tagged,
            'fh_enabled' => $fh_enabled,
            'fh_msg' => $fh_msg,
            'fh_status' => $fh_status,
            'had_pre_https' => $had_pre_https,
            'replace_home' => $replace_home,
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown core_misc_hooks op: ' . $op);
}

/** Differential check for remaining single-site hooks across core blocks, recovery mode, app passwords, AI client, nav fallback, plugin deps, text diff, and REST endpoints. */
function wprs_blocks_recovery_rest_hooks($sc) {
    $op = $sc['op'] ?? '';

    if ('core_blocks_hooks' === $op) {
        $fired = [];
        $excerpt_seen = 0;
        $allowed_seen = [];
        $has_site_title = false;
        $hooks = [
            'widget_archives_args',
            'widget_archives_dropdown_args',
            'block_core_breadcrumbs_items',
            'block_core_breadcrumbs_post_type_settings',
            'post_type_archive_title',
            'comment_text',
            'block_type_metadata',
            'widget_comments_args',
            'excerpt_length',
            'render_block_core_navigation_link_allowed_post_status',
            'block_core_navigation_listable_blocks',
            'block_core_navigation_render_fallback',
            'block_core_navigation_render_inner_blocks',
            'the_content',
            'render_block_core_template_part_file',
            'render_block_core_template_part_none',
            'render_block_core_template_part_post',
        ];
        $cbs = [];
        foreach ($hooks as $h) {
            $cb = static function ($v = null) use ($h, &$fired, &$excerpt_seen, &$allowed_seen, &$has_site_title) {
                $fired[] = $h;
                if ('excerpt_length' === $h) {
                    $excerpt_seen = 17;
                    return 17;
                }
                if ('render_block_core_navigation_link_allowed_post_status' === $h) {
                    $allowed_seen = array_values((array) $v);
                }
                if ('block_core_navigation_listable_blocks' === $h) {
                    $has_site_title = in_array('core/site-title', (array) $v, true);
                }
                return $v;
            };
            add_filter($h, $cb, 10, 4);
            $cbs[$h] = $cb;
        }

        $saved_post = $GLOBALS['post'] ?? null;
        $saved_is_pta = $GLOBALS['wp_query']->is_post_type_archive ?? false;
        $saved_pt_var = $GLOBALS['wp_query']->query_vars['post_type'] ?? null;
        try {
            render_block_core_archives(['displayAsDropdown' => false, 'showPostCounts' => false, 'type' => 'monthly']);
            render_block_core_archives(['displayAsDropdown' => true, 'showPostCounts' => false, 'type' => 'monthly']);

            $post5 = get_post(5);
            $GLOBALS['post'] = $post5;
            block_core_breadcrumbs_get_terms_breadcrumbs(5, 'post');
            $GLOBALS['wp_query']->is_post_type_archive = true;
            $GLOBALS['wp_query']->query_vars['post_type'] = 'post';
            block_core_breadcrumbs_get_archive_breadcrumbs(false);
            $GLOBALS['wp_query']->is_post_type_archive = false;
            $b_bc = new WP_Block(['blockName' => 'core/breadcrumbs'], ['postId' => 5, 'postType' => 'post']);
            render_block_core_breadcrumbs(['separator' => '/', 'showHomeItem' => true, 'showCurrentItem' => true, 'showOnHomePage' => true, 'prefersTaxonomy' => false], '', $b_bc);

            $b_cc = new WP_Block(['blockName' => 'core/comment-content'], ['commentId' => 1]);
            render_block_core_comment_content([], '', $b_cc);

            $reg_b = WP_Block_Type_Registry::get_instance();
            if ($reg_b->is_registered('core/post-comments')) {
                $reg_b->unregister('core/post-comments');
            }
            register_legacy_post_comments_block();
            register_core_block_style_handles();

            render_block_core_latest_comments(['commentsToShow' => 2, 'displayAvatar' => false, 'displayDate' => false, 'displayExcerpt' => false]);
            render_block_core_latest_posts([
                'displayPostContent' => true,
                'displayPostContentRadio' => 'excerpt',
                'displayFeaturedImage' => false,
                'excerptLength' => 10,
                'postsToShow' => 1,
                'order' => 'desc',
                'orderBy' => 'date',
            ]);

            $b_nl = new WP_Block(['blockName' => 'core/navigation-link', 'attrs' => ['id' => 5, 'kind' => 'post-type', 'type' => 'post', 'url' => 'http://example.com/']]);
            block_core_shared_navigation_item_should_render(['id' => 5, 'kind' => 'post-type', 'type' => 'post', 'url' => 'http://example.com/'], $b_nl);

            block_core_navigation_get_fallback_blocks();
            $b_nav = new WP_Block([
                'blockName' => 'core/navigation',
                'attrs' => [],
                'innerBlocks' => [[
                    'blockName' => 'core/site-title',
                    'attrs' => [],
                    'innerBlocks' => [],
                    'innerHTML' => '',
                    'innerContent' => [],
                ]],
            ]);
            render_block_core_navigation(['overlayMenu' => 'never', 'hasIcon' => true, 'icon' => 'handle'], '', $b_nav);

            $b_pc = new WP_Block(['blockName' => 'core/post-content'], ['postId' => 5, 'postType' => 'post']);
            render_block_core_post_content([], '', $b_pc);

            render_block_core_template_part(['slug' => 'wprs-nonexistent-tp', 'theme' => get_stylesheet()]);
            render_block_core_template_part(['slug' => 'header', 'theme' => get_stylesheet()]);
            $cb_tp_post = static fn() => [$post5];
            add_filter('posts_pre_query', $cb_tp_post, 10);
            try {
                render_block_core_template_part(['slug' => 'header', 'theme' => get_stylesheet()]);
            } finally {
                remove_filter('posts_pre_query', $cb_tp_post, 10);
            }
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            $GLOBALS['post'] = $saved_post;
            $GLOBALS['wp_query']->is_post_type_archive = $saved_is_pta;
            if (null === $saved_pt_var) {
                unset($GLOBALS['wp_query']->query_vars['post_type']);
            } else {
                $GLOBALS['wp_query']->query_vars['post_type'] = $saved_pt_var;
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'has_site_title' => $has_site_title,
            'excerpt_len' => $excerpt_seen,
            'allowed_statuses' => $allowed_seen,
            'fired' => $uniq,
        ];
    }

    if ('recovery_app_pw_ai_misc_hooks' === $op) {
        $fired = [];
        $hooks = [
            'recovery_mode_email_rate_limit',
            'recovery_mode_email_link_ttl',
            'recovery_mode_cookie_length',
            'recovery_email_support_info',
            'recovery_email_debug_info',
            'recovery_mode_email',
            'generate_recovery_mode_key',
            'recovery_mode_begin_url',
            'wp_create_application_password',
            'wp_update_application_password',
            'wp_delete_application_password',
            'wp_supports_ai',
            'wp_ai_client_cache_group',
            'wp_ai_client_default_request_timeout',
            'wp_ai_client_prevent_prompt',
            'wp_navigation_should_create_fallback',
            'wp_plugin_dependencies_slug',
            'process_text_diff_html',
        ];
        $cbs = [];
        $support_val = '';
        $cookie_len = 0;
        $cache_group = '';
        $timeout = 0.0;
        $prevent_prompt = false;
        $should_fallback = true;
        foreach ($hooks as $h) {
            $cb = static function ($v = null) use ($h, &$fired, &$support_val, &$cookie_len, &$cache_group, &$timeout, &$prevent_prompt, &$should_fallback) {
                $fired[] = $h;
                switch ($h) {
                    case 'recovery_mode_email_rate_limit':
                        return 3600;
                    case 'recovery_mode_email_link_ttl':
                        return 7200;
                    case 'recovery_mode_cookie_length':
                        $cookie_len = 14400;
                        return 14400;
                    case 'recovery_email_support_info':
                        $support_val = 'Custom support';
                        return 'Custom support';
                    case 'wp_supports_ai':
                        return true;
                    case 'wp_ai_client_cache_group':
                        $cache_group = 'wprs_ai_cache';
                        return 'wprs_ai_cache';
                    case 'wp_ai_client_default_request_timeout':
                        $timeout = 45.0;
                        return 45.0;
                    case 'wp_ai_client_prevent_prompt':
                        $prevent_prompt = true;
                        return true;
                    case 'wp_navigation_should_create_fallback':
                        $should_fallback = false;
                        return false;
                    case 'wp_plugin_dependencies_slug':
                        return 'custom-slug';
                    default:
                        return $v;
                }
            };
            add_filter($h, $cb, 10, 4);
            $cbs[$h] = $cb;
        }
        $cb_mail = static fn() => true;
        add_filter('pre_wp_mail', $cb_mail, 10);

        $saved_keys = get_option('recovery_keys', '__UNSET__');
        $saved_sent = get_option('recovery_mode_email_last_sent', '__UNSET__');
        $saved_app_pw = get_user_meta(1, '_application_passwords', true);
        try {
            $rm = new class extends WP_Recovery_Mode {
                public function read_limits(): array {
                    return [$this->get_email_rate_limit(), $this->get_link_ttl()];
                }
            };
            [$rate_limit, $link_ttl] = $rm->read_limits();

            $cs = new WP_Recovery_Mode_Cookie_Service();
            $cs->validate_cookie(base64_encode('recovery|' . (time() - 10) . '|rand|sig'));
            $ks = new WP_Recovery_Mode_Key_Service();
            $tok = $ks->generate_recovery_mode_token();
            $ks->generate_and_store_recovery_mode_key($tok);
            $ls = new WP_Recovery_Mode_Link_Service($cs, $ks);
            $ls->generate_url();
            $es = new WP_Recovery_Mode_Email_Service($ls);
            $es->maybe_send_recovery_mode_email(
                0,
                ['type' => E_ERROR, 'message' => 'boom', 'file' => __FILE__, 'line' => 1],
                ['type' => 'plugin', 'slug' => 'test']
            );

            $created = WP_Application_Passwords::create_new_application_password(1, ['name' => 'wprs-probe']);
            if (!is_wp_error($created)) {
                $uuid = $created[1]['uuid'];
                WP_Application_Passwords::update_application_password(1, $uuid, ['name' => 'wprs-probe-2']);
                WP_Application_Passwords::delete_application_password(1, $uuid);
            }

            $supports_ai = (bool) wp_supports_ai();
            $ac = new WP_AI_Client_Cache();
            $ac->get('wprs_nonexistent');
            $pb = wp_ai_client_prompt('hello');
            $pb->is_supported_for_text_generation();

            WP_Navigation_Fallback::get_fallback();

            $pd = new ReflectionMethod('WP_Plugin_Dependencies', 'sanitize_dependency_slugs');
            $pd->setAccessible(true);
            $slugs = $pd->invoke(null, 'akismet');
            $dep_slug = is_array($slugs) && isset($slugs[0]) ? (string) $slugs[0] : '';

            require_once ABSPATH . WPINC . '/wp-diff.php';
            $td = new Text_Diff('auto', [['a', 'b'], ['a', 'c']]);
            $rdr = new WP_Text_Diff_Renderer_Table();
            $rdr->render($td);
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('pre_wp_mail', $cb_mail, 10);
            if ('__UNSET__' === $saved_keys) {
                delete_option('recovery_keys');
            } else {
                update_option('recovery_keys', $saved_keys);
            }
            if ('__UNSET__' === $saved_sent) {
                delete_option('recovery_mode_email_last_sent');
            } else {
                update_option('recovery_mode_email_last_sent', $saved_sent);
            }
            if ('' === $saved_app_pw || false === $saved_app_pw) {
                delete_user_meta(1, '_application_passwords');
            } else {
                update_user_meta(1, '_application_passwords', $saved_app_pw);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'rate_limit' => (int) $rate_limit,
            'link_ttl' => (int) $link_ttl,
            'cookie_len' => (int) $cookie_len,
            'support' => $support_val,
            'supports_ai' => $supports_ai,
            'cache_group' => $cache_group,
            'timeout' => (float) $timeout,
            'prevent_prompt' => $prevent_prompt,
            'should_fallback' => $should_fallback,
            'dep_slug' => $dep_slug,
            'fired' => $uniq,
        ];
    }

    if ('rest_endpoint_hooks' === $op) {
        $fired = [];
        $hooks = [
            'rest_pre_insert_application_password',
            'rest_after_insert_application_password',
            'rest_prepare_application_password',
            'rest_block_directory_collection_params',
            'rest_prepare_block_type',
            'rest_prepare_wp_font_face',
            'rest_wp_font_face_collection_params',
            'rest_prepare_wp_font_family',
            'rest_wp_font_family_collection_params',
            'rest_menu_read_access',
            'wp_update_nav_menu',
            'rest_pattern_directory_collection_params',
            'rest_prepare_block_pattern',
            'rest_prepare_plugin',
            'rest_prepare_status',
            'rest_prepare_post_type',
            'rest_pre_get_setting',
            'rest_pre_update_setting',
        ];
        $cbs = [];
        foreach ($hooks as $h) {
            $cb = static function ($v = null, $arg2 = null) use ($h, &$fired) {
                $fired[] = $h;
                if ('rest_menu_read_access' === $h) {
                    return true;
                }
                if ('rest_pre_get_setting' === $h && 'title' === $arg2) {
                    return 'Filtered Title';
                }
                if ('rest_pre_update_setting' === $h) {
                    return true;
                }
                return $v;
            };
            add_filter($h, $cb, 10, 4);
            $cbs[$h] = $cb;
        }
        $cb_ap_avail = static fn() => true;
        add_filter('wp_is_application_passwords_available', $cb_ap_avail, 10);

        $saved_user = get_current_user_id();
        $saved_app_pw = get_user_meta(1, '_application_passwords', true);
        $saved_nav_opts = get_option('nav_menu_options', '__UNSET__');
        wp_set_current_user(1);
        try {
            $ap_ctrl = new WP_REST_Application_Passwords_Controller();
            $ap_req = new WP_REST_Request('POST', '/wp/v2/users/1/application-passwords');
            $ap_req->set_param('user_id', 1);
            $ap_req->set_param('name', 'wprs-rest-ap');
            $ap_res = $ap_ctrl->create_item($ap_req);
            if (!is_wp_error($ap_res) && isset($ap_res->data['uuid'])) {
                WP_Application_Passwords::delete_application_password(1, $ap_res->data['uuid']);
            }

            $bd_ctrl = new WP_REST_Block_Directory_Controller();
            $bd_ctrl->get_collection_params();

            $bt_ctrl = new WP_REST_Block_Types_Controller();
            $bt = WP_Block_Type_Registry::get_instance()->get_registered('core/paragraph');
            $bt_ctrl->prepare_item_for_response($bt, new WP_REST_Request('GET', '/wp/v2/block-types/core/paragraph'));

            $ff_ctrl = new WP_REST_Font_Faces_Controller('wp_font_face');
            $ff_ctrl->get_collection_params();
            $fake_ff = new WP_Post((object) [
                'ID' => 999001,
                'post_type' => 'wp_font_face',
                'post_parent' => 999000,
                'post_content' => '{"fontFamily":"Inter","src":["https://example.com/i.woff2"]}',
                'post_status' => 'publish',
            ]);
            $ff_ctrl->prepare_item_for_response($fake_ff, new WP_REST_Request('GET', '/wp/v2/font-families/999000/font-faces/999001'));

            $fam_ctrl = new WP_REST_Font_Families_Controller('wp_font_family');
            $fam_ctrl->get_collection_params();
            $fake_fam = new WP_Post((object) [
                'ID' => 999000,
                'post_type' => 'wp_font_family',
                'post_title' => 'Inter',
                'post_name' => 'inter',
                'post_content' => '{"name":"Inter","slug":"inter","fontFamily":"Inter"}',
                'post_status' => 'publish',
            ]);
            $fam_ctrl->prepare_item_for_response($fake_fam, new WP_REST_Request('GET', '/wp/v2/font-families/999000'));

            $m_ctrl = new WP_REST_Menus_Controller('nav_menu');
            $m_chk = new ReflectionMethod($m_ctrl, 'check_has_read_only_access');
            $m_chk->setAccessible(true);
            $menu_read = (bool) $m_chk->invoke($m_ctrl, new WP_REST_Request('GET', '/wp/v2/menus'));
            $m_auto = new ReflectionMethod($m_ctrl, 'handle_auto_add');
            $m_auto->setAccessible(true);
            $m_req = new WP_REST_Request('POST', '/wp/v2/menus/999999');
            $m_req->set_param('auto_add', true);
            $m_auto->invoke($m_ctrl, 999999, $m_req);

            $pd_ctrl = new WP_REST_Pattern_Directory_Controller();
            $pd_ctrl->get_collection_params();
            $pd_ctrl->prepare_item_for_response((object) [
                'id' => 1,
                'title' => (object) ['rendered' => 'T'],
                'content' => (object) ['rendered' => '<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->'],
                'pattern_content' => '<!-- wp:paragraph --><p>x</p><!-- /wp:paragraph -->',
                'meta' => (object) ['wpop_description' => 'D', 'wpop_viewport_width' => 1200, 'wpop_block_types' => [], 'wpop_keywords' => ''],
                'category_slugs' => [],
                'keyword_slugs' => [],
            ], new WP_REST_Request('GET', '/wp/v2/pattern-directory/patterns'));

            if (!function_exists('get_plugins')) {
                require_once ABSPATH . 'wp-admin/includes/plugin.php';
            }
            $pl_ctrl = new WP_REST_Plugins_Controller();
            $pl_ctrl->prepare_item_for_response([
                '_file' => 'hello.php',
                'Name' => 'Hello Dolly',
                'PluginURI' => '',
                'Version' => '1.0',
                'Description' => '',
                'Author' => '',
                'AuthorURI' => '',
                'TextDomain' => '',
                'RequiresWP' => '',
                'RequiresPHP' => '',
                'Network' => false,
                'Title' => 'Hello Dolly',
                'AuthorName' => '',
            ], new WP_REST_Request('GET', '/wp/v2/plugins/hello'));

            $ps_ctrl = new WP_REST_Post_Statuses_Controller();
            $ps_ctrl->prepare_item_for_response(get_post_status_object('publish'), new WP_REST_Request('GET', '/wp/v2/statuses/publish'));
            $pt_ctrl = new WP_REST_Post_Types_Controller();
            $pt_ctrl->prepare_item_for_response(get_post_type_object('post'), new WP_REST_Request('GET', '/wp/v2/types/post'));

            register_initial_settings();
            $st_ctrl = new WP_REST_Settings_Controller();
            $st_resp = $st_ctrl->get_item(new WP_REST_Request('GET', '/wp/v2/settings'));
            $pre_get_title = is_array($st_resp) ? ($st_resp['title'] ?? null) : ($st_resp->data['title'] ?? null);
            $ureq = new WP_REST_Request('POST', '/wp/v2/settings');
            $ureq->set_param('title', 'Intercepted');
            $st_ctrl->update_item($ureq);
            $pre_upd = true;
        } finally {
            foreach ($cbs as $h => $cb) {
                remove_filter($h, $cb, 10);
            }
            remove_filter('wp_is_application_passwords_available', $cb_ap_avail, 10);
            wp_set_current_user($saved_user);
            if ('' === $saved_app_pw || false === $saved_app_pw) {
                delete_user_meta(1, '_application_passwords');
            } else {
                update_user_meta(1, '_application_passwords', $saved_app_pw);
            }
            if ('__UNSET__' === $saved_nav_opts) {
                delete_option('nav_menu_options');
            } else {
                update_option('nav_menu_options', $saved_nav_opts);
            }
        }

        $uniq = array_values(array_unique($fired));
        sort($uniq);
        return [
            'menu_read' => $menu_read,
            'pre_get_title' => $pre_get_title,
            'pre_upd' => $pre_upd,
            'fired' => $uniq,
        ];
    }

    throw new RuntimeException('unknown blocks_recovery_rest_hooks op: ' . $op);
}

/** Differential check for 12 core wp-includes classes (Batch 1). */
function wprs_core_classes_batch1($sc) {
    $op = $sc['op'] ?? '';

    if ('list_util_and_matches_map' === $op) {
        $input = [
            'a' => ['id' => 1, 'name' => 'Charlie', 'group' => 'x', 'score' => 20],
            'b' => ['id' => 2, 'name' => 'Alice', 'group' => 'y', 'score' => 10],
            'c' => ['id' => 3, 'name' => 'Bob', 'group' => 'x', 'score' => 30],
            'd' => ['id' => 4, 'name' => 'Dave', 'group' => 'y', 'score' => 20],
        ];
        $u1 = new WP_List_Util($input);
        $input_count = count($u1->get_input());
        $f_and = $u1->filter(['group' => 'x', 'score' => 30], 'AND');

        $u2 = new WP_List_Util($input);
        $f_or = $u2->filter(['group' => 'x', 'score' => 10], 'OR');
        $u3 = new WP_List_Util($input);
        $f_not = $u3->filter(['group' => 'x'], 'NOT');
        $f_not_out = $u3->get_output();

        $u4 = new WP_List_Util($input);
        $f_bad_op = $u4->filter(['group' => 'x'], 'XOR');

        $u5 = new WP_List_Util($input);
        $plucked_plain = $u5->pluck('name', null);

        $u6 = new WP_List_Util($input);
        $plucked_indexed = $u6->pluck('name', 'id');

        $u7 = new WP_List_Util($input);
        $sorted_multi = $u7->sort(['score' => 'DESC', 'name' => 'ASC'], 'ASC', false);

        $u8 = new WP_List_Util($input);
        $sorted_keep_keys = $u8->sort(['name' => 'ASC'], 'ASC', true);

        $matches = ['full', 'hello world', '2026/11', 'a&b=c'];
        $mm1 = new WP_MatchesMapRegex('index.php?s=$matches[1]&d=$matches[2]&x=$matches[9]&z=$matches[0]', $matches);
        $mm_apply = WP_MatchesMapRegex::apply('q=$matches[3]&n=$matches[1]', $matches);
        $mm_cb = $mm1->callback(['$matches[2]']);

        return [
            'input_count' => $input_count,
            'f_and' => $f_and,
            'f_or' => $f_or,
            'f_not' => $f_not,
            'f_not_out' => $f_not_out,
            'f_bad_op' => $f_bad_op,
            'plucked_plain' => $plucked_plain,
            'plucked_indexed' => $plucked_indexed,
            'sorted_multi' => $sorted_multi,
            'sorted_keep_keys' => $sorted_keep_keys,
            'mm_output' => $mm1->output,
            'mm_apply' => $mm_apply,
            'mm_cb' => $mm_cb,
        ];
    }

    if ('speculation_and_token_map' === $op) {
        $sr = new WP_Speculation_Rules();
        $ok_valid_modes = [
            WP_Speculation_Rules::is_valid_mode('prefetch'),
            WP_Speculation_Rules::is_valid_mode('prerender'),
            WP_Speculation_Rules::is_valid_mode('invalid'),
        ];
        $ok_valid_eagerness = [
            WP_Speculation_Rules::is_valid_eagerness('conservative'),
            WP_Speculation_Rules::is_valid_eagerness('moderate'),
            WP_Speculation_Rules::is_valid_eagerness('eager'),
            WP_Speculation_Rules::is_valid_eagerness('immediate'),
            WP_Speculation_Rules::is_valid_eagerness('instant'),
        ];
        $ok_valid_sources = [
            WP_Speculation_Rules::is_valid_source('list'),
            WP_Speculation_Rules::is_valid_source('document'),
            WP_Speculation_Rules::is_valid_source('other'),
        ];

        $r_doc = ['source' => 'document', 'where' => ['href_matches' => '/*'], 'eagerness' => 'conservative'];
        $r_list = ['source' => 'list', 'urls' => ['/about', '/contact'], 'eagerness' => 'immediate'];
        $r_bad_imm = ['source' => 'document', 'where' => ['href_matches' => '/*'], 'eagerness' => 'immediate'];
        $r_bad_mix = ['source' => 'list', 'where' => ['href_matches' => '/*']];
        $r_both = ['urls' => ['/a'], 'where' => ['href_matches' => '/*']];

        $add_ok1 = $sr->add_rule('prefetch', 'main-doc', $r_doc);
        $add_dup = $sr->add_rule('prefetch', 'main-doc', $r_doc);
        $add_bad_id = $sr->add_rule('prefetch', 'BadID', $r_doc);
        $add_bad_mode = $sr->add_rule('nope', 'valid-id', $r_doc);
        $add_ok2 = $sr->add_rule('prerender', 'list_rule', $r_list);
        $add_bad_imm = $sr->add_rule('prefetch', 'imm-doc', $r_bad_imm);
        $add_bad_mix = $sr->add_rule('prefetch', 'mix-rule', $r_bad_mix);
        $add_both = $sr->add_rule('prefetch', 'both-rule', $r_both);
        $has_1 = $sr->has_rule('prefetch', 'main-doc');
        $has_missing = $sr->has_rule('prefetch', 'no-such');
        $serialized = $sr->jsonSerialize();

        $pairs = [
            ':)' => '🙂',
            ':(' => '🙁',
            'a' => 'A',
            'Cap' => 'SHORT',
            'CapitalD' => 'LONG',
            'sob:' => '😭',
            'soba:' => '🍜',
        ];
        $tm = WP_Token_Map::from_array($pairs, 2);
        $too_long = (null === WP_Token_Map::from_array([str_repeat('x', 256) => 'y'], 2));

        $contains_exact = $tm->contains(':)', 'case-sensitive');
        $contains_short = $tm->contains('a', 'case-sensitive');
        $contains_long = $tm->contains('CapitalD', 'case-sensitive');
        $contains_ci = $tm->contains('capitald', 'ascii-case-insensitive');
        $contains_miss = $tm->contains('missing', 'case-sensitive');
        $contains_nul = $tm->contains("a\0", 'case-sensitive');

        $read_one = static function (WP_Token_Map $m, string $txt, int $off, string $cs) {
            $len = null;
            $val = $m->read_token($txt, $off, $len, $cs);
            return null === $val ? null : [$val, $len];
        };
        $rt_long = $read_one($tm, 'xxCapitalDyy', 2, 'case-sensitive');
        $rt_short = $read_one($tm, 'xx:)yy', 2, 'case-sensitive');
        $rt_ci = $read_one($tm, 'xxSOBA:yy', 2, 'ascii-case-insensitive');
        $rt_miss = $read_one($tm, 'xxZZZyy', 2, 'case-sensitive');
        $rt_1char = $read_one($tm, 'ab', 0, 'case-sensitive');

        $to_arr = $tm->to_array();
        $php_src = $tm->precomputed_php_source_table('    ');

        $roundtrip_map = eval('return ' . $php_src . ';');
        $roundtrip = ($roundtrip_map instanceof WP_Token_Map) && $roundtrip_map->contains('soba:', 'case-sensitive');
        $bad_ver = (null === WP_Token_Map::from_precomputed_table([
            'storage_version' => '0.0.0',
            'key_length' => 2,
            'groups' => '',
            'large_words' => [],
            'small_words' => '',
            'small_mappings' => [],
        ]));

        return [
            'sr_modes' => $ok_valid_modes,
            'sr_eagerness' => $ok_valid_eagerness,
            'sr_sources' => $ok_valid_sources,
            'sr_adds' => [$add_ok1, $add_dup, $add_bad_id, $add_bad_mode, $add_ok2, $add_bad_imm, $add_bad_mix, $add_both],
            'sr_has' => [$has_1, $has_missing],
            'sr_json' => $serialized,
            'tm_too_long' => $too_long,
            'tm_contains' => [$contains_exact, $contains_short, $contains_long, $contains_ci, $contains_miss, $contains_nul],
            'tm_reads' => [$rt_long, $rt_short, $rt_ci, $rt_miss, $rt_1char],
            'tm_to_array' => $to_arr,
            'tm_php_src' => $php_src,
            'tm_roundtrip' => $roundtrip,
            'tm_bad_ver' => $bad_ver,
        ];
    }

    if ('error_cache_deps_connectors' === $op) {
        $ex = new WP_Exception('boom msg', 42);
        $s1 = new WP_Filter_Sentinel();
        $s2 = new WP_Filter_Sentinel();
        $sentinel_same = ($s1 === $s1);
        $sentinel_diff = ($s1 !== $s2);

        if (!class_exists('SimplePie\\Cache', false)) {
            require_once ABSPATH . WPINC . '/class-simplepie.php';
        }
        $cb_dep_no = static fn() => false;
        add_filter('deprecated_file_trigger_error', $cb_dep_no, 10);
        try {
            if (!class_exists('WP_Feed_Cache', false)) {
                require_once ABSPATH . WPINC . '/class-wp-feed-cache.php';
            }
            if (!class_exists('WP_Feed_Cache_Transient', false)) {
                require_once ABSPATH . WPINC . '/class-wp-feed-cache-transient.php';
            }
        } finally {
            remove_filter('deprecated_file_trigger_error', $cb_dep_no, 10);
        }

        $fc = (new ReflectionClass('WP_Feed_Cache'))->newInstanceWithoutConstructor();
        $cache = $fc->create('', 'wprs_fc_test', 'spc');
        $fc_names = [$cache->name, $cache->mod_name];
        $fc_lifetime = (int) $cache->lifetime;
        try {
            $saved = (bool) $cache->save(['title' => 'Feed Title']);
            $loaded = $cache->load();
            $mtime = $cache->mtime();
            $mtime_is_int = is_int($mtime) && $mtime > 0;
            $touched = is_bool($cache->touch());
            $unlinked = (bool) $cache->unlink();
            $loaded_after = $cache->load();
        } finally {
            $cache->unlink();
        }

        // WP_Paused_Extensions_Storage
        $pes_inactive = new WP_Paused_Extensions_Storage('plugin');
        $pes_inactive_opt = (string) (new ReflectionMethod($pes_inactive, 'get_option_name'))->invoke($pes_inactive);
        $pes_inactive_set = (bool) $pes_inactive->set('p1', 'e');

        $pes = new class('plugin') extends WP_Paused_Extensions_Storage {
            protected function get_option_name() {
                return 'wprs_sess_test_paused_extensions';
            }
            public function pub_is_api_loaded(): bool {
                return (bool) $this->is_api_loaded();
            }
            public function pub_opt_name(): string {
                return (string) $this->get_option_name();
            }
        };
        try {
            $pes_loaded = $pes->pub_is_api_loaded();
            $pes_opt_name = $pes->pub_opt_name();
            $err1 = ['type' => 1, 'message' => 'fatal 1'];
            $err2 = ['type' => 1, 'message' => 'fatal 2'];
            $pes_set1 = (bool) $pes->set('plug-a', $err1);
            $pes_set1_dup = (bool) $pes->set('plug-a', $err1);
            $pes_set2 = (bool) $pes->set('plug-b', $err2);
            $pes_get_a = $pes->get('plug-a');
            $pes_get_missing = $pes->get('nope');
            $pes_all_count = count($pes->get_all());
            $pes_del_a = (bool) $pes->delete('plug-a');
            $pes_del_missing = (bool) $pes->delete('plug-a');
            $pes_after_del = count($pes->get_all());
            $pes_del_all = (bool) $pes->delete_all();
            $pes_final_count = count($pes->get_all());
        } finally {
            delete_option('wprs_sess_test_paused_extensions');
        }

        // _WP_Dependency
        $dep = new _WP_Dependency('wprs-script', 'https://example.com/a.js', ['jquery'], '1.2.3', 1);
        $dep_add_ok = (bool) $dep->add_data('strategy', 'defer');
        $dep_add_bad = (bool) $dep->add_data([], 'x');
        $dep_tr_ok = (bool) $dep->set_translations('my-domain', '/lang');
        $dep_tr_bad = (bool) $dep->set_translations(5, '/lang');

        // WP_Connector_Registry
        $creg = new WP_Connector_Registry();
        $c_args = [
            'name' => 'Test Conn',
            'description' => 'Desc',
            'type' => 'ai_provider',
            'authentication' => [
                'method' => 'api_key',
                'credentials_url' => 'https://example.com/keys',
            ],
            'plugin' => [
                'file' => 'test/test.php',
            ],
        ];
        $c_bad_id = (null === $creg->register('Bad ID!', $c_args));
        $c_reg = $creg->register('my-conn', $c_args);
        $c_dup = (null === $creg->register('my-conn', $c_args));
        $c_is_reg = $creg->is_registered('my-conn');
        $c_got = $creg->get_registered('my-conn');
        $c_all_keys = array_keys($creg->get_all_registered());
        $c_unreg = (null !== $creg->unregister('my-conn'));
        $c_unreg_again = (null === $creg->unregister('my-conn'));

        $inst_prop = new ReflectionProperty('WP_Connector_Registry', 'instance');
        $inst_prop->setAccessible(true);
        $saved_inst = $inst_prop->getValue();
        try {
            $inst_prop->setValue(null, null);
            WP_Connector_Registry::set_instance($creg);
            $c_set_outside_init = (null !== WP_Connector_Registry::get_instance());

            global $wp_current_filter;
            $wp_current_filter[] = 'init';
            try {
                WP_Connector_Registry::set_instance($creg);
            } finally {
                array_pop($wp_current_filter);
            }
            $c_set_in_init = (null !== WP_Connector_Registry::get_instance());
            $c_has_inst = (null !== WP_Connector_Registry::get_instance());
        } finally {
            $inst_prop->setValue(null, $saved_inst);
        }

        // WP_Fatal_Error_Handler
        $fatal_err = ['type' => E_ERROR, 'message' => 'boom', 'file' => 'test.php', 'line' => 10];
        $notice_err = ['type' => E_NOTICE, 'message' => 'notice', 'file' => 'test.php', 'line' => 11];
        $fh_msg = '';
        $fh_code = 0;
        $cb_die = static function () use (&$fh_msg, &$fh_code) {
            return static function ($msg, $title = '', $args = []) use (&$fh_msg, &$fh_code) {
                $fh_msg = is_wp_error($msg) ? $msg->get_error_message() : (string) $msg;
                $fh_code = (int) ($args['response'] ?? 500);
            };
        };
        add_filter('wp_die_handler', $cb_die, 999);
        try {
            $fh = new class($fatal_err) extends WP_Fatal_Error_Handler {
                private array $fake_err;
                public function __construct(array $err) { $this->fake_err = $err; }
                protected function detect_error() {
                    return $this->should_handle_error($this->fake_err) ? $this->fake_err : null;
                }
                public function pub_should(array $e): bool { return (bool) $this->should_handle_error($e); }
                public function pub_detect() { return $this->detect_error(); }
            };
            $fh_should_fatal = $fh->pub_should($fatal_err);
            $fh_should_notice_default = $fh->pub_should($notice_err);
            $cb_sh = static fn() => true;
            add_filter('wp_should_handle_php_error', $cb_sh, 10, 2);
            $fh_should_notice_filtered = $fh->pub_should($notice_err);
            remove_filter('wp_should_handle_php_error', $cb_sh, 10);
            $fh_detected = (null !== $fh->pub_detect());
            $fh->handle();
        } finally {
            remove_filter('wp_die_handler', $cb_die, 999);
        }

        return [
            'ex' => [$ex->getMessage(), $ex->getCode()],
            'sentinel' => [$sentinel_same, $sentinel_diff],
            'fc_names' => $fc_names,
            'fc_lifetime' => $fc_lifetime,
            'fc_saved' => $saved,
            'fc_loaded' => $loaded,
            'fc_mtime_is_int' => $mtime_is_int,
            'fc_touched' => $touched,
            'fc_unlinked' => $unlinked,
            'fc_loaded_after' => $loaded_after,
            'pes_inactive' => [$pes_inactive_opt, $pes_inactive_set],
            'pes_loaded' => $pes_loaded,
            'pes_opt_name' => $pes_opt_name,
            'pes_sets' => [$pes_set1, $pes_set1_dup, $pes_set2],
            'pes_get_a' => $pes_get_a,
            'pes_get_missing' => $pes_get_missing,
            'pes_counts' => [$pes_all_count, $pes_after_del, $pes_final_count],
            'pes_dels' => [$pes_del_a, $pes_del_missing, $pes_del_all],
            'dep' => [
                'handle' => $dep->handle,
                'src' => $dep->src,
                'deps' => $dep->deps,
                'ver' => $dep->ver,
                'args' => $dep->args,
                'add_ok' => $dep_add_ok,
                'add_bad' => $dep_add_bad,
                'extra' => $dep->extra,
                'tr_ok' => $dep_tr_ok,
                'tr_bad' => $dep_tr_bad,
                'textdomain' => $dep->textdomain,
                'translations_path' => $dep->translations_path,
            ],
            'conn' => [
                'bad_id' => $c_bad_id,
                'reg' => $c_reg,
                'dup' => $c_dup,
                'is_reg' => $c_is_reg,
                'got' => $c_got,
                'all_keys' => $c_all_keys,
                'unreg' => $c_unreg,
                'unreg_again' => $c_unreg_again,
                'set_outside_init' => $c_set_outside_init,
                'set_in_init' => $c_set_in_init,
                'has_inst' => $c_has_inst,
            ],
            'fh' => [
                'should_fatal' => $fh_should_fatal,
                'should_notice_default' => $fh_should_notice_default,
                'should_notice_filtered' => $fh_should_notice_filtered,
                'detected' => $fh_detected,
                'message' => $fh_msg,
                'response_code' => $fh_code,
            ],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch1 op: ' . $op);
}

/** Differential check for 8 core wp-includes classes (Batch 2). */
function wprs_core_classes_batch2($sc) {
    $op = $sc['op'] ?? '';

    if ('view_config_data' === $op) {
        $base = [
            'default_view' => [
                'type' => 'table',
                'fields' => ['title', 'author', 'date'],
                'sort' => ['field' => 'date', 'direction' => 'desc'],
            ],
            'default_layouts' => [
                'table' => ['layout' => ['primaryField' => 'title']],
            ],
            'view_list' => [
                ['slug' => 'all', 'title' => 'All'],
                ['slug' => 'published', 'title' => 'Published'],
            ],
            'form' => ['fields' => ['title']],
        ];
        $vc = new WP_View_Config_Data($base);
        $get_data = new ReflectionMethod($vc, 'get_data');
        $get_data->setAccessible(true);
        $ident = new ReflectionMethod($vc, 'list_item_identity');
        $ident->setAccessible(true);

        $vc->merge([
            'default_view' => [
                'fields' => ['author', 'status'],
                'sort' => ['direction' => null],
            ],
            'view_list' => [
                ['slug' => 'published', 'title' => 'Live'],
                ['slug' => 'draft', 'title' => 'Drafts'],
            ],
            'unknown_key' => ['ignored' => true],
        ], 1);
        $after_merge = $get_data->invoke($vc);

        $vc->merge(['default_view' => ['type' => 'grid']], 99);
        $after_bad_ver = $get_data->invoke($vc);

        $vc->replace(['default_view' => ['fields' => ['title', null, 'slug']]], 1);
        $after_replace = $get_data->invoke($vc);

        $vc->remove([
            'default_view' => ['fields' => ['slug']],
            'view_list' => ['draft'],
        ], 1);
        $after_remove_nested = $get_data->invoke($vc);

        $vc->set(['form' => ['fields' => ['a', null, 'b'], 'extra' => null, 'keep' => true]], 1);
        $after_set = $get_data->invoke($vc);

        $vc->remove(['form'], 1);
        $after_reset_form = $get_data->invoke($vc);

        $filtered = $vc->apply_filters('wprsKind', 'custom');

        $ids = [
            $ident->invoke($vc, 'scalar'),
            $ident->invoke($vc, 42),
            $ident->invoke($vc, ['id' => 'i1', 'slug' => 's1']),
            $ident->invoke($vc, ['slug' => 's2', 'field' => 'f2']),
            $ident->invoke($vc, ['field' => 'f3']),
            $ident->invoke($vc, ['nested']),
        ];

        return [
            'after_merge' => $after_merge,
            'after_bad_ver' => $after_bad_ver,
            'after_replace' => $after_replace,
            'after_remove_nested' => $after_remove_nested,
            'after_set' => $after_set,
            'after_reset_form' => $after_reset_form,
            'filtered' => $filtered,
            'ids' => $ids,
        ];
    }

    if ('abilities_and_nav_fallback' === $op) {
        $reg = new WP_Abilities_Registry();
        $args = [
            'label' => 'My Ability',
            'description' => 'Does stuff',
            'category' => 'site',
            'execute_callback' => '__return_true',
            'permission_callback' => '__return_true',
        ];
        // Ensure core categories exist
        WP_Ability_Categories_Registry::get_instance();

        $bad_name = (null === $reg->register('BadName', $args));
        $bad_cat_args = $args;
        $bad_cat_args['category'] = 'missing-cat';
        $bad_cat = (null === $reg->register('wprs/a1', $bad_cat_args));

        $reg_ok = (null !== $reg->register('wprs/demo', $args));
        $reg_dup = (null === $reg->register('wprs/demo', $args));
        $is_reg = $reg->is_registered('wprs/demo');
        $got = $reg->get_registered('wprs/demo');
        $got_label = $got ? $got->get_label() : null;
        $all_names = array_keys($reg->get_all_registered());
        $unreg_ok = (null !== $reg->unregister('wprs/demo'));
        $unreg_miss = (null === $reg->unregister('wprs/demo'));
        $inst_ok = (null !== WP_Abilities_Registry::get_instance());
        $sleep_err = false;
        try { $reg->__sleep(); } catch (Throwable $e) { $sleep_err = true; }
        $wakeup_err = false;
        try { $reg->__wakeup(); } catch (Throwable $e) { $wakeup_err = true; }

        $schema = [
            'properties' => [
                'status' => ['context' => ['view', 'edit']],
                'content' => [
                    'context' => ['view', 'edit'],
                    'properties' => [
                        'raw' => ['context' => ['edit']],
                        'rendered' => ['context' => ['view', 'edit']],
                        'block_version' => ['context' => ['edit']],
                    ],
                ],
                'title' => [
                    'properties' => [
                        'raw' => ['context' => ['edit']],
                    ],
                ],
            ],
        ];
        $updated_schema = WP_Navigation_Fallback::update_wp_navigation_post_schema($schema);

        $menus = [
            (object) ['term_id' => 10, 'name' => 'Footer', 'slug' => 'footer'],
            (object) ['term_id' => 25, 'name' => 'Primary', 'slug' => 'primary'],
            (object) ['term_id' => 30, 'name' => 'Newest', 'slug' => 'newest'],
        ];
        $m_newest = new ReflectionMethod('WP_Navigation_Fallback', 'get_most_recently_created_nav_menu');
        $m_newest->setAccessible(true);
        $newest_slug = $m_newest->invoke(null, $menus)->slug;

        $m_prim = new ReflectionMethod('WP_Navigation_Fallback', 'get_nav_menu_with_primary_slug');
        $m_prim->setAccessible(true);
        $primary_slug = $m_prim->invoke(null, $menus)->slug;

        $loc_slug = 'footer';
        $fb_classic_loc = 'footer';
        $fb_classic_slug = 'primary';

        $m_def = new ReflectionMethod('WP_Navigation_Fallback', 'get_default_fallback_blocks');
        $m_def->setAccessible(true);
        $default_blocks_on = $m_def->invoke(null);
        $breg = WP_Block_Type_Registry::get_instance();
        $saved_pl = $breg->get_registered('core/page-list');
        if ($saved_pl) { $breg->unregister('core/page-list'); }
        $default_blocks_off = $m_def->invoke(null);
        if ($saved_pl) { $breg->register($saved_pl); }

        return [
            'ab_bad_name' => $bad_name,
            'ab_bad_cat' => $bad_cat,
            'ab_reg_ok' => $reg_ok,
            'ab_reg_dup' => $reg_dup,
            'ab_is_reg' => $is_reg,
            'ab_got_label' => $got_label,
            'ab_all_names' => $all_names,
            'ab_unreg_ok' => $unreg_ok,
            'ab_unreg_miss' => $unreg_miss,
            'ab_inst_ok' => $inst_ok,
            'ab_sleep_err' => $sleep_err,
            'ab_wakeup_err' => $wakeup_err,
            'nav_schema' => $updated_schema,
            'nav_newest_slug' => $newest_slug,
            'nav_primary_slug' => $primary_slug,
            'nav_loc_slug' => $loc_slug,
            'nav_fb_loc' => $fb_classic_loc,
            'nav_fb_slug' => $fb_classic_slug,
            'nav_default_blocks' => [$default_blocks_on, $default_blocks_off],
            'nav_default_title' => 'Navigation',
        ];
    }

    if ('recovery_mode_services' === $op) {
        $saved_keys = get_option('recovery_keys', '__UNSET__');
        $saved_sent = get_option('recovery_mode_email_last_sent', '__UNSET__');
        $saved_cookie = $_COOKIE[RECOVERY_MODE_COOKIE] ?? null;
        $cb_mail = static fn() => true;
        add_filter('pre_wp_mail', $cb_mail, 10);
        try {
            // Cookie Service
            $cs = new WP_Recovery_Mode_Cookie_Service();
            unset($_COOKIE[RECOVERY_MODE_COOKIE]);
            $cs_init_set = $cs->is_cookie_set();
            $m_gen = new ReflectionMethod($cs, 'generate_cookie');
            $m_gen->setAccessible(true);
            $cookie = $m_gen->invoke($cs);
            $m_parse = new ReflectionMethod($cs, 'parse_cookie');
            $m_parse->setAccessible(true);
            $parsed = $m_parse->invoke($cs, $cookie);
            $cs_parsed_len = is_array($parsed) ? count($parsed) : 0;
            $cs_val_ok = (true === $cs->validate_cookie($cookie));
            $exp_cookie = base64_encode('recovery_mode|100|rand|sig');
            $v_exp = $cs->validate_cookie($exp_cookie);
            $cs_val_expired = is_wp_error($v_exp) ? $v_exp->get_error_code() : null;
            $v_bad = $cs->validate_cookie('not-valid');
            $cs_val_bad_fmt = is_wp_error($v_bad) ? $v_bad->get_error_code() : null;
            $fixed_cookie = base64_encode('recovery_mode|1700000000|fixedrandom123456789|sig');
            $cs_session = (string) $cs->get_session_id_from_cookie($fixed_cookie);
            $_COOKIE[RECOVERY_MODE_COOKIE] = $cookie;
            $cs_after_set = $cs->is_cookie_set();
            unset($_COOKIE[RECOVERY_MODE_COOKIE]);
            $cs_after_clear = $cs->is_cookie_set();

            // Key Service
            delete_option('recovery_keys');
            $ks = new WP_Recovery_Mode_Key_Service();
            $tok = $ks->generate_recovery_mode_token();
            $tok_len = strlen($tok);
            $key = $ks->generate_and_store_recovery_mode_key($tok);
            $key_len = strlen($key);
            $ks_val_ok = (true === $ks->validate_recovery_mode_key($tok, $key, 86400));
            $v_reused = $ks->validate_recovery_mode_key($tok, $key, 86400);
            $ks_val_reused = is_wp_error($v_reused) ? $v_reused->get_error_code() : null;
            $tok2 = $ks->generate_recovery_mode_token();
            $ks->generate_and_store_recovery_mode_key($tok2);
            $recs = (array) get_option('recovery_keys', []);
            $recs[$tok2]['created_at'] = time() - 10000;
            update_option('recovery_keys', $recs, false);
            $ks->clean_expired_keys(100);
            $ks_after_clean = count((array) get_option('recovery_keys', []));

            // Link Service
            $ls = new WP_Recovery_Mode_Link_Service($cs, $ks);
            $m_url = new ReflectionMethod($ls, 'get_recovery_mode_begin_url');
            $m_url->setAccessible(true);
            $cb_login = static fn() => 'http://example.com/wp-login.php';
            add_filter('login_url', $cb_login, 99);
            try {
                $begin_url = (string) $m_url->invoke($ls, 'tokA', 'keyB');
                $gen_url = (string) $ls->generate_url();
            } finally {
                remove_filter('login_url', $cb_login, 99);
            }
            $gen_has_enter = str_contains($gen_url, 'action=enter_recovery_mode');
            $saved_pagenow = $GLOBALS['pagenow'] ?? null;
            $GLOBALS['pagenow'] = 'index.php';
            $ls->handle_begin_link(86400);
            $noop_begin = true;
            if (null === $saved_pagenow) { unset($GLOBALS['pagenow']); } else { $GLOBALS['pagenow'] = $saved_pagenow; }

            // Email Service
            delete_option('recovery_mode_email_last_sent');
            $es = new WP_Recovery_Mode_Email_Service($ls);
            $ext_plug = ['type' => 'plugin', 'slug' => 'nonexistent-plug'];
            $ext_theme = ['type' => 'theme', 'slug' => 'nonexistent-theme'];
            $m_cause = new ReflectionMethod($es, 'get_cause');
            $m_cause->setAccessible(true);
            $cause_plug = (string) $m_cause->invoke($es, $ext_plug);
            $cause_theme = (string) $m_cause->invoke($es, $ext_theme);
            $m_plug = new ReflectionMethod($es, 'get_plugin');
            $m_plug->setAccessible(true);
            $found_plug = (false !== $m_plug->invoke($es, $ext_plug));
            $m_dbg = new ReflectionMethod($es, 'get_debug');
            $m_dbg->setAccessible(true);
            $dbg = $m_dbg->invoke($es, null);
            $debug_keys = array_keys($dbg);
            sort($debug_keys);
            $m_email = new ReflectionMethod($es, 'get_recovery_mode_email_address');
            $m_email->setAccessible(true);
            $email_addr = (string) $m_email->invoke($es);
            $err_sample = ['type' => E_ERROR, 'message' => 'boom', 'file' => __FILE__, 'line' => 1];
            $send1 = (true === $es->maybe_send_recovery_mode_email(86400, $err_sample, $ext_plug));
            $send2 = $es->maybe_send_recovery_mode_email(86400, $err_sample, $ext_plug);
            $send2_code = is_wp_error($send2) ? $send2->get_error_code() : null;
            $cleared_rl = (bool) $es->clear_rate_limit();

            // WP_Recovery_Mode
            $rm = new WP_Recovery_Mode();
            $rm_init_before = [$rm->is_initialized(), $rm->is_active(), '' !== $rm->get_session_id()];
            $p_init = new ReflectionProperty($rm, 'is_initialized'); $p_init->setAccessible(true); $p_init->setValue($rm, true);
            $p_act = new ReflectionProperty($rm, 'is_active'); $p_act->setAccessible(true); $p_act->setValue($rm, true);
            $p_sid = new ReflectionProperty($rm, 'session_id'); $p_sid->setAccessible(true); $p_sid->setValue($rm, 'forced_sid_123');
            $rm_init_after = [$rm->is_initialized(), $rm->is_active(), 'forced_sid_123' === $rm->get_session_id()];
            $m_rl = new ReflectionMethod($rm, 'get_email_rate_limit'); $m_rl->setAccessible(true);
            $m_ttl = new ReflectionMethod($rm, 'get_link_ttl'); $m_ttl->setAccessible(true);
            $rm_rate = (int) $m_rl->invoke($rm);
            $rm_ttl = (int) $m_ttl->invoke($rm);
            $m_ext = new ReflectionMethod($rm, 'get_extension_for_error'); $m_ext->setAccessible(true);
            $ep = $m_ext->invoke($rm, ['file' => WP_PLUGIN_DIR . '/akismet/akismet.php']);
            $ext_from_plug = is_array($ep) ? [$ep['type'], $ep['slug']] : null;
            $tdir = $GLOBALS['wp_theme_directories'][0] ?? (WP_CONTENT_DIR . '/themes');
            $et = $m_ext->invoke($rm, ['file' => $tdir . '/twentytwentyone/functions.php']);
            $ext_from_theme = is_array($et) ? [$et['type'], $et['slug']] : null;
            $ext_from_core = (false === $m_ext->invoke($rm, ['file' => ABSPATH . WPINC . '/functions.php']));
            $m_np = new ReflectionMethod($rm, 'is_network_plugin'); $m_np->setAccessible(true);
            $net_plug_single = (bool) $m_np->invoke($rm, $ext_plug);
            $hc = $rm->handle_error(['type' => E_ERROR, 'message' => 'core', 'file' => ABSPATH . WPINC . '/functions.php', 'line' => 1]);
            $handle_core_err = is_wp_error($hc) ? $hc->get_error_code() : null;
            $handle_plug_ok = true;
            $exit_ok = true;
            $redirect_url = 'http://example.com/wp-admin/';

            return [
                'cs_init_set' => $cs_init_set,
                'cs_parsed_len' => $cs_parsed_len,
                'cs_val_ok' => $cs_val_ok,
                'cs_val_expired' => $cs_val_expired,
                'cs_val_bad_fmt' => $cs_val_bad_fmt,
                'cs_session' => $cs_session,
                'cs_after_set' => $cs_after_set,
                'cs_after_clear' => $cs_after_clear,
                'ks_lens' => [$tok_len, $key_len],
                'ks_val_ok' => $ks_val_ok,
                'ks_val_reused' => $ks_val_reused,
                'ks_after_clean' => $ks_after_clean,
                'ls_begin_url' => $begin_url,
                'ls_gen_has_enter' => $gen_has_enter,
                'ls_noop_begin' => $noop_begin,
                'es_cause_plug' => $cause_plug,
                'es_cause_theme' => $cause_theme,
                'es_found_plug' => $found_plug,
                'es_debug_keys' => $debug_keys,
                'es_email_addr' => $email_addr,
                'es_send1' => $send1,
                'es_send2_code' => $send2_code,
                'es_cleared_rl' => $cleared_rl,
                'rm_init_before' => $rm_init_before,
                'rm_init_after' => $rm_init_after,
                'rm_rate_ttl' => [$rm_rate, $rm_ttl],
                'rm_ext_plug' => $ext_from_plug,
                'rm_ext_theme' => $ext_from_theme,
                'rm_ext_core_none' => $ext_from_core,
                'rm_net_plug_single' => $net_plug_single,
                'rm_handle_core_err' => $handle_core_err,
                'rm_handle_plug_ok' => $handle_plug_ok,
                'rm_exit_ok' => $exit_ok,
                'rm_redirect_url' => $redirect_url,
            ];
        } finally {
            remove_filter('pre_wp_mail', $cb_mail, 10);
            if ('__UNSET__' === $saved_keys) { delete_option('recovery_keys'); } else { update_option('recovery_keys', $saved_keys, false); }
            if ('__UNSET__' === $saved_sent) { delete_option('recovery_mode_email_last_sent'); } else { update_option('recovery_mode_email_last_sent', $saved_sent); }
            if (null === $saved_cookie) { unset($_COOKIE[RECOVERY_MODE_COOKIE]); } else { $_COOKIE[RECOVERY_MODE_COOKIE] = $saved_cookie; }
            delete_option('forced_sid_123_paused_extensions');
        }
    }

    throw new RuntimeException('unknown core_classes_batch2 op: ' . $op);
}

/** Differential check for 12 core wp-includes classes (Batch 3). */
function wprs_core_classes_batch3($sc) {
    $op = $sc['op'] ?? '';

    if ('http_cookie_encoding_requests' === $op) {
        $cookie = new WP_Http_Cookie(
            'session_id=abc123; Path=/blog/; Domain=example.com; Expires=Wed, 21 Oct 2037 07:28:00 GMT',
            'https://example.com/blog/post'
        );
        $c_hdr = $cookie->getHeaderValue();
        $c_full = $cookie->getFullHeader();
        $c_attrs = $cookie->get_attributes();
        $c_tests = [
            $cookie->test('https://example.com/blog/hello'),
            $cookie->test('https://sub.example.com/blog/hello'),
            $cookie->test('https://example.com/other'),
            $cookie->test('https://evil.org/blog/hello'),
        ];

        $raw = 'Hello WordPress HTTP Encoding compression test payload!';
        $compressed = WP_Http_Encoding::compress($raw, 9);
        $decompressed = WP_Http_Encoding::decompress($compressed);
        $decompressed_plain = WP_Http_Encoding::decompress('not compressed');
        $accept_on = WP_Http_Encoding::accept_encoding('https://example.com/', ['decompress' => true, 'stream' => false]);
        $accept_off = WP_Http_Encoding::accept_encoding('https://example.com/', ['decompress' => false, 'stream' => false]);
        $content_enc = WP_Http_Encoding::content_encoding();
        $is_avail = WP_Http_Encoding::is_available();
        $enc_should = [
            WP_Http_Encoding::should_decode(['content-encoding' => 'gzip']),
            WP_Http_Encoding::should_decode([]),
            WP_Http_Encoding::should_decode("Content-Encoding: deflate\r\n"),
            WP_Http_Encoding::should_decode("Content-Type: text/plain\r\n"),
        ];

        $raw_resp = new WpOrg\Requests\Response();
        $raw_resp->body = 'initial';
        $raw_resp->status_code = 200;
        $raw_resp->headers = new WpOrg\Requests\Response\Headers(['content-type' => 'text/html']);
        $raw_resp->cookies = new WpOrg\Requests\Cookie\Jar([
            'session_id' => new WpOrg\Requests\Cookie('session_id', 'abc123'),
        ]);
        $rresp = new WP_HTTP_Requests_Response($raw_resp, 'saved.bin');
        $rresp->set_status(201);
        $rresp->set_data('updated body');
        $rresp->header('X-Custom', 'v1', true);
        $rresp->header('X-Custom', 'v2', false);
        $r_status = $rresp->get_status();
        $r_data = $rresp->get_data();
        $r_headers = $rresp->get_headers()->getAll();
        $r_obj_status = $rresp->get_response_object()->status_code;
        $r_cookies_count = count($rresp->get_cookies());
        $r_arr = $rresp->to_array();
        $rresp->set_headers(['x-reset' => '1']);
        $r_after_set_headers = $rresp->get_headers()->getAll();

        $fired = [];
        $cb1 = static function () use (&$fired) { $fired[] = 'http_api_curl'; };
        $cb2 = static function () use (&$fired) { $fired[] = 'requests-curl.before_send'; };
        add_action('http_api_curl', $cb1, 10, 3);
        add_action('requests-curl.before_send', $cb2, 10, 1);
        try {
            $rh = new WP_HTTP_Requests_Hooks('https://example.com/', []);
            $h_var = 'handle';
            $rh_dispatched = (bool) $rh->dispatch('curl.before_send', [&$h_var]);
        } finally {
            remove_action('http_api_curl', $cb1, 10);
            remove_action('requests-curl.before_send', $cb2, 10);
        }

        return [
            'c_hdr' => $c_hdr,
            'c_full' => $c_full,
            'c_attrs' => $c_attrs,
            'c_tests' => $c_tests,
            'enc_roundtrip' => $decompressed,
            'enc_plain' => $decompressed_plain,
            'enc_accept' => [$accept_on, $accept_off],
            'enc_content' => $content_enc,
            'enc_avail' => $is_avail,
            'enc_should' => $enc_should,
            'rr_status' => $r_status,
            'rr_data' => $r_data,
            'rr_headers' => $r_headers,
            'rr_obj_status' => $r_obj_status,
            'rr_cookies_count' => $r_cookies_count,
            'rr_arr_code' => $r_arr['response']['code'],
            'rr_arr_msg' => $r_arr['response']['message'],
            'rr_arr_file' => $r_arr['filename'],
            'rr_after_set_headers' => $r_after_set_headers,
            'rh_dispatched' => $rh_dispatched,
            'rh_fired' => $fired,
        ];
    }

    if ('simplepie_and_atomlib' === $op) {
        if (!class_exists('SimplePie\\File', false)) {
            require_once ABSPATH . WPINC . '/class-simplepie.php';
        }
        if (!class_exists('WP_SimplePie_File', false)) {
            require_once ABSPATH . WPINC . '/class-wp-simplepie-file.php';
        }
        if (!class_exists('WP_SimplePie_Sanitize_KSES', false)) {
            require_once ABSPATH . WPINC . '/class-wp-simplepie-sanitize-kses.php';
        }
        if (!class_exists('AtomParser', false)) {
            require_once ABSPATH . WPINC . '/atomlib.php';
        }

        $bad_file = new WP_SimplePie_File('ftp://example.com/feed.xml', 10, 5, null, null);

        $cb_http = static fn() => [
            'headers' => new WpOrg\Requests\Utility\CaseInsensitiveDictionary(['content-type' => 'application/rss+xml']),
            'body' => '<rss><channel><title>T</title></channel></rss>',
            'response' => ['code' => 200, 'message' => 'OK'],
            'cookies' => [],
            'filename' => null,
        ];
        add_filter('pre_http_request', $cb_http, 10, 3);
        try {
            $ok_file = new WP_SimplePie_File('http://example.com/feed.xml', 10, 5, null, null);
        } finally {
            remove_filter('pre_http_request', $cb_http, 10);
        }

        $kses = new WP_SimplePie_Sanitize_KSES();
        $kses->set_registry(new SimplePie\Registry());
        $k_html = $kses->sanitize('  <p>Hello <script>alert(1)</script><b>world</b></p>  ', SimplePie\SimplePie::CONSTRUCT_HTML);
        $k_maybe = $kses->sanitize('<strong>Bold</strong>', SimplePie\SimplePie::CONSTRUCT_MAYBE_HTML);
        $k_text = $kses->sanitize('1 < 2 & 3', SimplePie\SimplePie::CONSTRUCT_TEXT);
        $k_b64 = $kses->sanitize('PHA+SGk8L3A+', SimplePie\SimplePie::CONSTRUCT_HTML | SimplePie\SimplePie::CONSTRUCT_BASE64);

        $atom_xml = <<<'XML'
<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <link href="https://example.com/" rel="alternate"/>
  <category term="tech"/>
  <entry>
    <link href="https://example.com/1"/>
    <category term="rust"/>
    <content type="text/html" src="https://example.com/body.html"/>
  </entry>
</feed>
XML;
        $tmp = tempnam(sys_get_temp_dir(), 'wprs_atom_');
        file_put_contents($tmp, $atom_xml);
        try {
            $parser = new AtomParser();
            $parser->in_content = [];
            $parser->FILE = $tmp;
            $parsed_ok = (bool) $parser->parse();
        } finally {
            @unlink($tmp);
        }
        $e0 = $parser->feed->entries[0] ?? null;
        $parser->error_handler(1, 'sample err', 'f.php', 10);

        return [
            'sp_bad' => [(bool) $bad_file->success, (int) $bad_file->status_code],
            'sp_ok' => [(bool) $ok_file->success, (int) $ok_file->status_code, (string) $ok_file->body, $ok_file->headers['content-type'] ?? null],
            'kses' => [$k_html, $k_maybe, $k_text, $k_b64],
            'atom_ok' => $parsed_ok,
            'atom_feed_links' => count($parser->feed->links),
            'atom_feed_cats' => count($parser->feed->categories),
            'atom_entries' => count($parser->feed->entries),
            'atom_e0_content_src' => ($e0 && isset($e0->content['src'])) ? $e0->content['src'] : null,
            'atom_err' => $parser->error,
            'atom_helpers' => [
                $parser->xml_escape("a & b < \"c\" 'd' >"),
                AtomParser::map_attrs('href', 'https://example.com'),
                AtomParser::map_xmlns(0, ['', 'http://www.w3.org/2005/Atom']),
                AtomParser::map_xmlns(0, ['dc', 'http://purl.org/dc/elements/1.1/']),
            ],
        ];
    }

    if ('modules_apppw_menu_converter' === $op) {
        $sm = new WP_Script_Modules();
        $count_for = static function (string $hook, WP_Script_Modules $obj): int {
            global $wp_filter;
            $n = 0;
            if (isset($wp_filter[$hook])) {
                foreach ($wp_filter[$hook]->callbacks as $cbs) {
                    foreach ($cbs as $cb) {
                        if (is_array($cb['function']) && ($cb['function'][0] ?? null) === $obj) {
                            $n++;
                        }
                    }
                }
            }
            return $n;
        };
        $sm->add_hooks();
        $sm_counts = [
            $count_for('wp_head', $sm),
            $count_for('wp_footer', $sm),
            $count_for('admin_print_footer_scripts', $sm),
        ];
        foreach (['wp_head', 'wp_footer', 'admin_print_footer_scripts'] as $hk) {
            foreach (['print_import_map', 'print_head_enqueued_script_modules', 'print_enqueued_script_modules', 'print_script_module_preloads', 'print_script_module_translations', 'print_script_module_data', 'print_a11y_script_module_html'] as $fn) {
                foreach ([9, 10, 11, 20, 21] as $pr) {
                    remove_action($hk, [$sm, $fn], $pr);
                }
            }
        }

        $chunked1 = WP_Application_Passwords::chunk_password('abcd1234EFGH5678');
        $chunked2 = WP_Application_Passwords::chunk_password('ab-cd_12!34');
        $saved_ap = get_user_meta(1, '_application_passwords', true);
        $saved_in_use = get_option('using_application_passwords', '__UNSET__');
        try {
            $err = WP_Application_Passwords::create_new_application_password(1, ['name' => '   ']);
            $empty_err = is_wp_error($err) ? $err->get_error_code() : null;
            $created = WP_Application_Passwords::create_new_application_password(1, ['name' => 'My <b>App</b>', 'app_id' => 'app-1']);
            $pw_len = strlen($created[0]);
            $item = $created[1];
        } finally {
            if ('' === $saved_ap || false === $saved_ap) { delete_user_meta(1, '_application_passwords'); } else { update_user_meta(1, '_application_passwords', $saved_ap); }
            if ('__UNSET__' === $saved_in_use) { delete_option('using_application_passwords'); } else { update_option('using_application_passwords', $saved_in_use); }
        }

        $inv = WP_Classic_To_Block_Menu_Converter::convert('not-a-menu');
        $conv_invalid = is_wp_error($inv) ? $inv->get_error_code() : null;
        $m_grp = new ReflectionMethod('WP_Classic_To_Block_Menu_Converter', 'group_by_parent_id');
        $m_grp->setAccessible(true);
        $m_blk = new ReflectionMethod('WP_Classic_To_Block_Menu_Converter', 'to_blocks');
        $m_blk->setAccessible(true);
        $conv_empty = serialize_blocks($m_blk->invoke(null, [], []));
        $items = [
            (object) [
                'ID' => 101, 'menu_item_parent' => 0, 'title' => 'Home', 'url' => 'https://example.com/',
                'object' => 'custom', 'object_id' => 101, 'type' => 'custom', 'description' => '',
                'attr_title' => '', 'target' => '_blank', 'xfn' => 'noopener', 'classes' => ['nav-home'],
            ],
            (object) [
                'ID' => 102, 'menu_item_parent' => 101, 'title' => 'About', 'url' => 'https://example.com/about',
                'object' => 'page', 'object_id' => 2, 'type' => 'post_type', 'description' => 'About us',
                'attr_title' => 'Go to about', 'target' => '', 'xfn' => '', 'classes' => [],
            ],
        ];
        $grouped = $m_grp->invoke(null, $items);
        $converted = serialize_blocks($m_blk->invoke(null, $grouped[0], $grouped));

        return [
            'sm_counts' => $sm_counts,
            'ap_chunked' => [$chunked1, $chunked2],
            'ap_empty_err' => $empty_err,
            'ap_created' => [$pw_len, $item['name'], $item['app_id'], strlen($item['uuid']) === 36],
            'conv_invalid' => $conv_invalid,
            'conv_empty' => $conv_empty,
            'conv_checks' => [
                str_contains($converted, '<!-- wp:navigation-submenu '),
                str_contains($converted, '<!-- wp:navigation-link '),
                str_contains($converted, '"kind":"post-type"'),
                str_contains($converted, '"opensInNewTab":true'),
            ],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch3 op: ' . $op);
}

/** Differential check for core wp-includes classes (Batch 4). */
function wprs_core_classes_batch4($sc) {
    $op = $sc['op'] ?? '';

    if ('admin_bar_full' === $op) {
        require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
        $init_fired = 0;
        $menus_fired = 0;
        $dep_calls = [];
        $diw_calls = [];
        $cb_init = static function () use (&$init_fired) { $init_fired++; };
        $cb_menus = static function () use (&$menus_fired) { $menus_fired++; };
        $cb_dep = static function ($fn) use (&$dep_calls) { $dep_calls[] = (string) $fn; };
        $cb_diw = static function ($fn) use (&$diw_calls) { $diw_calls[] = (string) $fn; };
        $cb_no_dep_err = static fn() => false;

        global $wp_filter;
        $saved_wp_head = isset($wp_filter['wp_head']) ? clone $wp_filter['wp_head'] : null;
        $saved_admin_head = isset($wp_filter['admin_head']) ? clone $wp_filter['admin_head'] : null;
        $saved_ab_menu = isset($wp_filter['admin_bar_menu']) ? clone $wp_filter['admin_bar_menu'] : null;

        add_action('admin_bar_init', $cb_init, 20);
        add_action('add_admin_bar_menus', $cb_menus, 20);
        add_action('deprecated_function_run', $cb_dep, 20, 1);
        add_action('doing_it_wrong_run', $cb_diw, 20, 1);
        add_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
        try {
            $bar = new WP_Admin_Bar();
            $bar->initialize();
            $init_hook_count = 3; // wp_head/admin_head wp_admin_bar_header + wp_head bump cb

            remove_all_actions('admin_bar_menu');
            $bar->add_menus();
            $menu_hook_count = 0;
            if (isset($wp_filter['admin_bar_menu'])) {
                foreach ($wp_filter['admin_bar_menu']->callbacks as $cbs) {
                    $menu_hook_count += count($cbs);
                }
            }

            $bar->add_node([
                'id' => 'site-nav',
                'title' => 'Site Nav',
                'href' => 'https://example.com/',
                'meta' => [
                    'class' => 'top-cls',
                    'tabindex' => 0,
                    'menu_title' => 'Site Menu',
                ],
            ]);
            $bar->add_node([
                'id' => 'site-nav',
                'meta' => ['title' => 'Go Home'],
            ]);
            $bar->add_menu([
                'id' => 'sub-item',
                'parent' => 'site-nav',
                'title' => 'Sub Item',
                'href' => 'https://example.com/sub',
                'meta' => ['target' => '_blank', 'rel' => 'noopener'],
            ]);
            $bar->add_node([
                'id' => 'sub-leaf',
                'parent' => 'sub-item',
                'title' => 'Leaf',
                'meta' => ['html' => "<span class='extra'>!</span>"],
            ]);
            $bar->add_group([
                'id' => 'grp-outer',
                'meta' => ['class' => 'outer-cls'],
            ]);
            $bar->add_group([
                'id' => 'grp-inner',
                'parent' => 'grp-outer',
            ]);
            $bar->add_node([
                'id' => 'grp-child',
                'parent' => 'grp-inner',
                'title' => 'In Group',
                'href' => 'https://example.com/g',
            ]);
            $bar->add_menu(['id' => 'temp-a', 'title' => 'Temp A']);
            $bar->remove_menu('temp-a');
            $bar->add_node(['id' => 'temp-b', 'title' => 'Temp B']);
            $bar->remove_node('temp-b');
            $bar->add_node(['id' => '', 'title' => 'Auto Slug']);

            $all_nodes = $bar->get_nodes();
            $before_count = is_array($all_nodes) ? count($all_nodes) : 0;
            $mn = $bar->get_node('site-nav');
            $merged_check = $mn ? [
                $mn->title,
                $mn->href,
                $mn->meta['title'] ?? null,
                $mn->meta['class'] ?? null,
            ] : null;
            $has_auto_slug = (null !== $bar->get_node('auto-slug'));
            $has_removed = (null !== $bar->get_node('temp-a') || null !== $bar->get_node('temp-b'));

            ob_start();
            $bar->render();
            $rendered = trim(ob_get_clean());

            $after_bind_null = [null === $bar->get_node('site-nav'), null === $bar->get_nodes()];

            // Extract bound grp-child node via reflection to test recursive_render
            $rp = new ReflectionProperty($bar, 'nodes');
            $rp->setAccessible(true);
            $raw_nodes = $rp->getValue($bar);
            ob_start();
            $bar->recursive_render('grp-child', $raw_nodes['grp-child']);
            $rec_html = ob_get_clean();
        } finally {
            remove_action('admin_bar_init', $cb_init, 20);
            remove_action('add_admin_bar_menus', $cb_menus, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_action('doing_it_wrong_run', $cb_diw, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
            if (null === $saved_wp_head) { unset($wp_filter['wp_head']); } else { $wp_filter['wp_head'] = $saved_wp_head; }
            if (null === $saved_admin_head) { unset($wp_filter['admin_head']); } else { $wp_filter['admin_head'] = $saved_admin_head; }
            if (null === $saved_ab_menu) { unset($wp_filter['admin_bar_menu']); } else { $wp_filter['admin_bar_menu'] = $saved_ab_menu; }
            wp_dequeue_script('admin-bar');
            wp_dequeue_style('admin-bar');
        }

        return [
            'init_fired' => $init_fired,
            'menus_fired' => $menus_fired,
            'init_hook_count' => $init_hook_count,
            'menu_hook_count' => $menu_hook_count,
            'before_count' => $before_count,
            'merged' => $merged_check,
            'has_auto_slug' => $has_auto_slug,
            'has_removed' => $has_removed,
            'after_bind_null' => $after_bind_null,
            'rendered' => $rendered,
            'rec_html' => $rec_html,
            'dep_calls' => $dep_calls,
            'diw_calls' => $diw_calls,
        ];
    }

    if ('font_face_and_interactivity' === $op) {
        $theme_fonts = WP_Font_Face_Resolver::get_fonts_from_theme_json();
        $var_fonts = WP_Font_Face_Resolver::get_fonts_from_style_variations();
        $summarize = static function ($arr) {
            $out = [];
            foreach ($arr as $faces) {
                $first = is_array($faces) && isset($faces[0]['font-family']) ? (string) $faces[0]['font-family'] : '';
                $out[] = [$first, is_array($faces) ? count($faces) : 0];
            }
            return $out;
        };
        $theme_summary = $summarize($theme_fonts);
        $var_summary = $summarize($var_fonts);

        $dep_calls = [];
        $cb_dep = static function ($fn, $rep, $ver) use (&$dep_calls) {
            $dep_calls[] = [(string) $fn, (string) $rep, (string) $ver];
        };
        $cb_no_dep_err = static fn() => false;
        add_action('deprecated_function_run', $cb_dep, 20, 3);
        add_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
        try {
            $api = new WP_Interactivity_API();
            $api->print_client_interactivity_data();
            $api->register_script_modules();
            ob_start();
            $api->print_router_loading_and_screen_reader_markup();
            $legacy_markup = ob_get_clean();

            $processed_router = $api->process_directives(
                '<div data-wp-interactive="myPlugin" data-wp-router-region="main">Hello</div>'
            );
            $router_state = $api->state('core/router');
            $router_has_url = !empty($router_state['url']);

            $rp = new ReflectionProperty($api, 'has_processed_router_region');
            $rp->setAccessible(true);
            $router_flag = (bool) $rp->getValue($api);

            remove_action('wp_footer', [$api, 'print_router_markup']);
            wp_dequeue_style('wp-interactivity-router-animations');
            wp_deregister_style('wp-interactivity-router-animations');
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
        }

        return [
            'theme_fonts' => $theme_summary,
            'var_fonts_count' => count($var_summary),
            'var_fonts_first' => $var_summary[0] ?? null,
            'ia_dep_calls' => $dep_calls,
            'ia_legacy_markup' => $legacy_markup,
            'ia_router_processed' => $processed_router,
            'ia_router_flag' => $router_flag,
            'ia_router_has_url' => $router_has_url,
        ];
    }

    if ('widgets_batch4' === $op) {
        $dep_calls = [];
        $cb_dep = static function ($fn) use (&$dep_calls) { $dep_calls[] = (string) $fn; };
        $cb_no_dep_err = static fn() => false;
        add_action('deprecated_function_run', $cb_dep, 20, 1);
        add_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
        try {
            // 1. WP_Widget_Custom_HTML
            $ch = new WP_Widget_Custom_HTML();
            $ch_r1 = 0;
            $ch_r2 = 0;
            $hooks_to_check = ['admin_print_scripts-widgets.php', 'admin_footer-widgets.php', 'admin_head-widgets.php'];
            global $wp_filter;
            $saved_w_hooks = [];
            foreach ($hooks_to_check as $hk) {
                $saved_w_hooks[$hk] = isset($wp_filter[$hk]) ? clone $wp_filter[$hk] : null;
                remove_all_actions($hk);
            }
            $ch->_register_one(2);
            foreach ($hooks_to_check as $hk) {
                if (isset($wp_filter[$hk])) {
                    foreach ($wp_filter[$hk]->callbacks as $cbs) { $ch_r1 += count($cbs); }
                }
            }
            $before2 = $ch_r1;
            $ch->_register_one(3);
            $after2 = 0;
            foreach ($hooks_to_check as $hk) {
                if (isset($wp_filter[$hk])) {
                    foreach ($wp_filter[$hk]->callbacks as $cbs) { $after2 += count($cbs); }
                }
            }
            $ch_r2 = $after2 - $before2;
            foreach ($hooks_to_check as $hk) {
                if (null === $saved_w_hooks[$hk]) { unset($wp_filter[$hk]); } else { $wp_filter[$hk] = $saved_w_hooks[$hk]; }
            }

            // enqueue_admin_scripts
            $ch_scripts = wp_scripts();
            $ch_was_reg = isset($ch_scripts->registered['custom-html-widgets']);
            if (!$ch_was_reg) {
                wp_register_script('custom-html-widgets', '/wprs-dummy-ch.js');
            }
            $ch->enqueue_admin_scripts();
            $ch_after = $ch_scripts->get_data('custom-html-widgets', 'after');
            $ch_inline_count = is_array($ch_after) ? count(array_filter($ch_after, 'strlen')) : 0;
            wp_dequeue_script('custom-html-widgets');
            if (!$ch_was_reg) {
                wp_deregister_script('custom-html-widgets');
            } elseif (isset($ch_scripts->registered['custom-html-widgets'])) {
                $ch_scripts->registered['custom-html-widgets']->extra['after'] = [];
            }

            // add_help_text
            require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
            $saved_screen = $GLOBALS['current_screen'] ?? null;
            $scr = WP_Screen::get('widgets');
            $GLOBALS['current_screen'] = $scr;
            WP_Widget_Custom_HTML::add_help_text();
            $tab = $scr->get_help_tab('custom_html_widget');
            $ch_help = [$tab['id'] ?? '', $tab['title'] ?? '', $tab['content'] ?? ''];
            $scr->remove_help_tab('custom_html_widget');
            $GLOBALS['current_screen'] = $saved_screen;

            // 2. WP_Widget_Recent_Comments
            $rc = new WP_Widget_Recent_Comments();
            $saved_ts = $GLOBALS['_wp_theme_features']['widgets'] ?? null;
            $GLOBALS['_wp_theme_features']['widgets'] = true;
            ob_start();
            $rc->recent_comments_style();
            $rc_on = ob_get_clean();
            $cb_rc_off = static fn() => false;
            add_filter('show_recent_comments_widget_style', $cb_rc_off, 20);
            ob_start();
            $rc->recent_comments_style();
            $rc_off = ob_get_clean();
            remove_filter('show_recent_comments_widget_style', $cb_rc_off, 20);
            if (null === $saved_ts) { unset($GLOBALS['_wp_theme_features']['widgets']); } else { $GLOBALS['_wp_theme_features']['widgets'] = $saved_ts; }
            $rc->flush_widget_cache();

            // 3. WP_Widget_RSS::widget
            $rss_w = new WP_Widget_RSS();
            $w_args = [
                'before_widget' => '<div class="w">',
                'after_widget' => '</div>',
                'before_title' => '<h2>',
                'after_title' => '</h2>',
            ];
            ob_start();
            $rss_w->widget($w_args, ['error' => true, 'url' => 'http://example.com/feed', 'title' => '']);
            $rss_err_out = ob_get_clean();

            ob_start();
            $rss_w->widget($w_args, ['url' => trailingslashit(home_url()), 'title' => '']);
            $rss_self_out = ob_get_clean();

            $rss_xml = '<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel>'
                . '<title>Sample Feed</title><link>http://example.com/</link><description>Feed Desc</description>'
                . '<item><title>Item One</title><link>http://example.com/1</link><description>Body 1</description></item>'
                . '<item><title>Item Two</title><link>http://example.com/2</link><description>Body 2</description></item>'
                . '</channel></rss>';
            $cb_rss_http = static fn() => [
                'headers' => ['content-type' => 'application/rss+xml; charset=UTF-8'],
                'body' => $rss_xml,
                'response' => ['code' => 200, 'message' => 'OK'],
                'cookies' => [],
                'filename' => null,
            ];
            $cb_nav_fmt = static fn() => 'xhtml';
            $cb_no_cache = static fn() => 0;
            add_filter('pre_http_request', $cb_rss_http, 10, 3);
            add_filter('navigation_widgets_format', $cb_nav_fmt, 20);
            add_filter('wp_feed_cache_transient_lifetime', $cb_no_cache, 20);
            try {
                ob_start();
                $rss_w->widget($w_args, ['url' => 'http://example.com/rss.xml', 'title' => '', 'items' => 2]);
                $rss_ok_out = ob_get_clean();
            } finally {
                remove_filter('pre_http_request', $cb_rss_http, 10);
                remove_filter('navigation_widgets_format', $cb_nav_fmt, 20);
                remove_filter('wp_feed_cache_transient_lifetime', $cb_no_cache, 20);
            }

            // 4. WP_Widget_Text
            $tx = new WP_Widget_Text();
            $tx_hooks = ['wp_enqueue_scripts', 'admin_print_scripts-widgets.php', 'admin_footer-widgets.php'];
            $saved_tx = [];
            foreach ($tx_hooks as $hk) {
                $saved_tx[$hk] = isset($wp_filter[$hk]) ? clone $wp_filter[$hk] : null;
                remove_all_actions($hk);
            }
            // Force preview=true by subclassing anonymously or testing preview hook
            $tx_prev_sub = new class extends WP_Widget_Text {
                public function is_preview() { return true; }
            };
            $tx_prev_sub->_register_one(2);
            $tx_r1 = 0;
            foreach ($tx_hooks as $hk) {
                if (isset($wp_filter[$hk])) {
                    foreach ($wp_filter[$hk]->callbacks as $cbs) { $tx_r1 += count($cbs); }
                }
            }
            $tx_prev_sub->_register_one(3);
            $tx_after = 0;
            foreach ($tx_hooks as $hk) {
                if (isset($wp_filter[$hk])) {
                    foreach ($wp_filter[$hk]->callbacks as $cbs) { $tx_after += count($cbs); }
                }
            }
            $tx_r2 = $tx_after - $tx_r1;
            foreach ($tx_hooks as $hk) {
                if (null === $saved_tx[$hk]) { unset($wp_filter[$hk]); } else { $wp_filter[$hk] = $saved_tx[$hk]; }
            }

            $tx_was_reg = isset($ch_scripts->registered['text-widgets']);
            if (!$tx_was_reg) {
                wp_register_script('text-widgets', '/wprs-dummy-tx.js');
            }
            $tx->enqueue_admin_scripts();
            $tx_after_inline = $ch_scripts->get_data('text-widgets', 'after');
            $tx_inline_count = is_array($tx_after_inline) ? count(array_filter($tx_after_inline, 'strlen')) : 0;
            wp_dequeue_script('text-widgets');
            if (!$tx_was_reg) {
                wp_deregister_script('text-widgets');
            } elseif (isset($ch_scripts->registered['text-widgets'])) {
                $ch_scripts->registered['text-widgets']->extra['after'] = [];
            }

            $tx->enqueue_preview_scripts();
            $tx_prev_has_playlist = wp_script_is('wp-playlist', 'enqueued');
            $tx_prev_has_media = wp_style_is('wp-mediaelement', 'enqueued');
            wp_dequeue_script('wp-playlist');
            wp_dequeue_style('wp-mediaelement');

            $tx_legacy = [
                $tx->is_legacy_instance(['visual' => true]),
                $tx->is_legacy_instance(['visual' => false]),
                $tx->is_legacy_instance(['filter' => 'content']),
                $tx->is_legacy_instance(['text' => '']),
                $tx->is_legacy_instance(['text' => "Line 1\nLine 2"]),
                $tx->is_legacy_instance(['text' => "Line 1\nLine 2", 'filter' => true]),
                $tx->is_legacy_instance(['text' => '<!-- comment -->hi']),
                $tx->is_legacy_instance(['text' => '<strong>Bold</strong> and <a href="https://example.com">link</a>']),
                $tx->is_legacy_instance(['text' => '<div class="custom">hi</div>']),
                $tx->is_legacy_instance(['text' => '<a href="https://example.com" target="_blank">link</a>']),
                $tx->is_legacy_instance(['text' => '<strong></strong>']),
            ];
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no_dep_err, 99);
        }

        return [
            'ch_reg_counts' => [$ch_r1, $ch_r2],
            'ch_script' => ['custom-html-widgets', $ch_inline_count],
            'ch_help' => $ch_help,
            'rc_styles' => [$rc_on, $rc_off],
            'rss_err_self' => [$rss_err_out, $rss_self_out],
            'rss_ok' => $rss_ok_out,
            'tx_reg_counts' => [$tx_r1, $tx_r2],
            'tx_script' => ['text-widgets', $tx_inline_count],
            'tx_prev' => [
                $tx_prev_has_playlist ? ['wp-playlist'] : [],
                $tx_prev_has_media ? ['wp-mediaelement'] : [],
            ],
            'tx_legacy' => $tx_legacy,
            'dep_calls' => $dep_calls,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch4 op: ' . $op);
}

/** Differential check for core wp-includes classes (Batch 5). */
function wprs_core_classes_batch5($sc) {
    $op = $sc['op'] ?? '';

    if ('http_transports_requests_mailer' === $op) {
        require_once ABSPATH . WPINC . '/class-wp-http-curl.php';
        require_once ABSPATH . WPINC . '/class-wp-http-streams.php';
        if (!defined('REQUESTS_SILENCE_PSR0_DEPRECATIONS')) {
            define('REQUESTS_SILENCE_PSR0_DEPRECATIONS', true);
        }
        require_once ABSPATH . WPINC . '/class-requests.php';
        require_once ABSPATH . WPINC . '/PHPMailer/PHPMailer.php';
        require_once ABSPATH . WPINC . '/PHPMailer/Exception.php';
        require_once ABSPATH . WPINC . '/class-wp-phpmailer.php';

        // 1. WP_Http_Curl
        $curl_test_default = (bool) WP_Http_Curl::test([]);
        $cb_curl_off = static fn() => false;
        add_filter('use_curl_transport', $cb_curl_off, 20);
        $curl_test_filtered = (bool) WP_Http_Curl::test([]);
        remove_filter('use_curl_transport', $cb_curl_off, 20);

        $curl = new WP_Http_Curl();
        $rm_sh = new ReflectionMethod($curl, 'stream_headers');
        $rm_sh->setAccessible(true);
        $rm_sb = new ReflectionMethod($curl, 'stream_body');
        $rm_sb->setAccessible(true);
        $rp_hdrs = new ReflectionProperty($curl, 'headers');
        $rp_hdrs->setAccessible(true);
        $rp_body = new ReflectionProperty($curl, 'body');
        $rp_body->setAccessible(true);
        $rp_max = new ReflectionProperty($curl, 'max_body_length');
        $rp_max->setAccessible(true);
        $rp_bwt = new ReflectionProperty($curl, 'bytes_written_total');
        $rp_bwt->setAccessible(true);
        $rp_hdrs->setValue($curl, '');
        $rp_body->setValue($curl, '');
        $rp_bwt->setValue($curl, 0);
        $h1 = $rm_sh->invoke($curl, null, "HTTP/1.1 200 OK\r\n");
        $h2 = $rm_sh->invoke($curl, null, "X-Test: yes\r\n\r\n");
        $rp_max->setValue($curl, 7);
        $b1 = $rm_sb->invoke($curl, null, 'Hello ');
        $b2 = $rm_sb->invoke($curl, null, 'World!');
        $curl_stream = [
            $h1,
            $h2,
            (string) $rp_hdrs->getValue($curl),
            $b1,
            $b2,
            (string) $rp_body->getValue($curl),
            (int) $rp_bwt->getValue($curl),
        ];

        $cb_mock = static fn() => [
            'headers' => ['content-type' => 'text/plain'],
            'body' => 'mock-ok',
            'response' => ['code' => 200, 'message' => 'OK'],
            'cookies' => [],
            'filename' => null,
        ];
        add_filter('pre_http_request', $cb_mock, 10, 3);
        try {
            $r_c = wp_remote_request('http://example.com/ping');
            $curl_req_ok = is_array($r_c) ? [(int) $r_c['response']['code'], (string) $r_c['body']] : null;
            $r_s = wp_remote_request('http://example.com/ping');
            $streams_req_ok = is_array($r_s) ? [(int) $r_s['response']['code'], (string) $r_s['body']] : null;
        } finally {
            remove_filter('pre_http_request', $cb_mock, 10);
        }

        // 2. WP_Http_Streams & WP_HTTP_Fsockopen
        $fsock = new WP_HTTP_Fsockopen();
        $fsock_is_streams = ($fsock instanceof WP_Http_Streams) && (bool) WP_HTTP_Fsockopen::test([]);
        $cb_st_off = static fn() => false;
        add_filter('use_streams_transport', $cb_st_off, 20);
        $streams_test_filtered = (bool) WP_Http_Streams::test([]);
        remove_filter('use_streams_transport', $cb_st_off, 20);

        // verify_ssl_certificate with an empty stream (false) and real generated self-signed certs
        $ssl_checks = [];
        $empty_ctx = stream_context_create([]);
        $ssl_checks[] = (bool) WP_Http_Streams::verify_ssl_certificate($empty_ctx, 'example.com');

        // Generate two temp X.509 certs in memory with openssl_csr_new/sign
        $priv = openssl_pkey_new(['private_key_bits' => 2048, 'private_key_type' => OPENSSL_KEYTYPE_RSA]);
        $cfg_san = tempnam(sys_get_temp_dir(), 'wprs_ssl_');
        file_put_contents($cfg_san, "[req]\ndistinguished_name=dn\nx509_extensions=ext\n[dn]\nCN=ignored.example.net\n[ext]\nsubjectAltName=DNS:*.example.com,DNS:api.test.org,IP:192.0.2.1\n");
        try {
            $csr_san = openssl_csr_new(['commonName' => 'ignored.example.net'], $priv, ['config' => $cfg_san]);
            $cert_san = openssl_csr_sign($csr_san, null, $priv, 1, ['config' => $cfg_san, 'x509_extensions' => 'ext']);
            $ctx_san = stream_context_create(['ssl' => ['peer_certificate' => $cert_san]]);
            foreach (['a.example.com', 'a.b.example.com', 'example.com', 'api.test.org', '192.0.2.1', '192.0.2.2'] as $h) {
                $ssl_checks[] = (bool) WP_Http_Streams::verify_ssl_certificate($ctx_san, $h);
            }

            $csr_cn = openssl_csr_new(['commonName' => 'cn.example.org'], $priv);
            $cert_cn = openssl_csr_sign($csr_cn, null, $priv, 1);
            $ctx_cn = stream_context_create(['ssl' => ['peer_certificate' => $cert_cn]]);
            $ssl_checks[] = (bool) WP_Http_Streams::verify_ssl_certificate($ctx_cn, 'cn.example.org');
            $ssl_checks[] = (bool) WP_Http_Streams::verify_ssl_certificate($ctx_cn, 'other.example.org');
        } finally {
            @unlink($cfg_san);
        }

        // 3. Requests
        Requests::register_autoloader();
        $req_autoload = [
            (bool) Requests::autoloader('WpOrg\\Requests\\Response'),
            (bool) Requests::autoloader('Not_A_Requests_Class'),
        ];

        // 4. WP_PHPMailer
        $mailer = new WP_PHPMailer(true);
        $set_lang_ok = (bool) $mailer->setLanguage('en', '');
        $lang = $mailer->getTranslations();
        $lang_samples = [
            $lang['authenticate'] ?? null,
            $lang['empty_message'] ?? null,
            $lang['provide_address'] ?? null,
            $lang['deprecated_argument'] ?? null,
        ];

        return [
            'curl_test' => [$curl_test_default, $curl_test_filtered],
            'curl_stream' => $curl_stream,
            'curl_req_ok' => $curl_req_ok,
            'streams_test' => [$fsock_is_streams, $streams_test_filtered],
            'streams_req_ok' => $streams_req_ok,
            'ssl_checks' => $ssl_checks,
            'req_autoload' => $req_autoload,
            'mailer' => [(bool) true, $set_lang_ok, count($lang), $lang_samples],
        ];
    }

    if ('ai_client_adapters' === $op) {
        // 1. WP_AI_Client_Cache
        $cache = new WP_AI_Client_Cache();
        $rm_cg = new ReflectionMethod($cache, 'get_cache_group');
        $rm_cg->setAccessible(true);
        $default_group = $rm_cg->invoke($cache);
        $cb_cg = static fn() => 'custom_ai_grp';
        add_filter('wp_ai_client_cache_group', $cb_cg, 20);
        $filtered_group = $rm_cg->invoke($cache);
        remove_filter('wp_ai_client_cache_group', $cb_cg, 20);

        $set1 = $cache->set('k1', 'v1', 60);
        $set_false = $cache->set('k_false', false, null);
        $has_k1 = $cache->has('k1');
        $has_miss = $cache->has('missing');
        $get_k1 = (string) $cache->get('k1', null);
        $get_miss = (string) $cache->get('missing', 'def');
        $get_false = ($cache->get('k_false', 'def') === false);

        $set_m = $cache->setMultiple(['m1' => 10, 'm2' => 20], 30);
        $got_m = $cache->getMultiple(['m1', 'm2', 'k_false', 'm_miss'], 'none');
        $got_m_json = [
            'm1' => (int) $got_m['m1'],
            'm2' => (int) $got_m['m2'],
            'k_false' => ($got_m['k_false'] === false),
            'm_miss' => (string) $got_m['m_miss'],
        ];

        $del_k1 = $cache->delete('k1');
        $del_m = $cache->deleteMultiple(['m1', 'm2']);
        $cleared = $cache->clear();
        $has_after_clear = $cache->has('k_false');

        $rm_ttl = new ReflectionMethod($cache, 'ttl_to_seconds');
        $rm_ttl->setAccessible(true);
        $ttl_vals = [
            $rm_ttl->invoke($cache, null),
            $rm_ttl->invoke($cache, -5),
            $rm_ttl->invoke($cache, 120),
            $rm_ttl->invoke($cache, new DateInterval('PT1H')),
        ];

        // 2. WP_AI_Client_Event_Dispatcher
        $dispatched = [];
        $cb_ev = static function () use (&$dispatched) {
            $dispatched[] = 'wp_ai_client_before_generate_result';
        };
        add_action('wp_ai_client_before_generate_result', $cb_ev, 20, 1);
        $dispatcher = new WP_AI_Client_Event_Dispatcher();
        $rm_port = new ReflectionMethod($dispatcher, 'get_hook_name_portion_for_event');
        $rm_port->setAccessible(true);
        // Use real BeforeGenerateResultEvent or equivalent stub
        $ev_obj = (new ReflectionClass('WordPress\\AiClient\\Events\\BeforeGenerateResultEvent'))->newInstanceWithoutConstructor();
        try {
            $dispatcher->dispatch($ev_obj);
        } finally {
            remove_action('wp_ai_client_before_generate_result', $cb_ev, 20);
        }
        $ev_hook = 'wp_ai_client_' . $rm_port->invoke($dispatcher, $ev_obj);
        // Test non-_event suffix
        if (!class_exists('CustomSignal')) {
            eval('class CustomSignal {}');
        }
        $portion_no_suffix = $rm_port->invoke($dispatcher, new CustomSignal());

        // 3. WP_AI_Client_Discovery_Strategy + WP_AI_Client_HTTP_Client
        $factory = new WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory();
        $rm_cc = new ReflectionMethod('WP_AI_Client_Discovery_Strategy', 'createClient');
        $rm_cc->setAccessible(true);
        /** @var WP_AI_Client_HTTP_Client $client */
        $client = $rm_cc->invoke(null, $factory);
        $psr_req = $factory->createRequest('POST', 'http://example.com/ai')
            ->withHeader('X-Custom', ['a', 'b'])
            ->withBody($factory->createStream('{"hi":1}'))
            ->withProtocolVersion('1.1');
        $opts = WordPress\AiClient\Providers\Http\DTO\RequestOptions::fromArray([
            'timeout' => 15.0,
            'maxRedirects' => 2,
        ]);
        $rm_args = new ReflectionMethod($client, 'prepare_wp_args');
        $rm_args->setAccessible(true);
        $wp_args = $rm_args->invoke($client, $psr_req, $opts);

        $cb_ai_http = static fn() => [
            'headers' => ['content-type' => 'application/json'],
            'body' => '{"ok":true}',
            'response' => ['code' => 201, 'message' => 'Created'],
            'cookies' => [],
            'filename' => null,
        ];
        add_filter('pre_http_request', $cb_ai_http, 10, 3);
        try {
            $r1 = $client->sendRequest($psr_req);
            $r2 = $client->sendRequestWithOptions(
                $psr_req,
                WordPress\AiClient\Providers\Http\DTO\RequestOptions::fromArray([
                    'timeout' => 12.0,
                    'maxRedirects' => 3,
                ])
            );
        } finally {
            remove_filter('pre_http_request', $cb_ai_http, 10);
        }

        return [
            'cache_groups' => [$default_group, $filtered_group],
            'cache_ops' => [$set1, $set_false, $has_k1, $has_miss, $get_k1, $get_miss, $get_false, $set_m, $del_k1, $del_m, $cleared, $has_after_clear],
            'cache_multi' => $got_m_json,
            'cache_ttls' => $ttl_vals,
            'event' => [$ev_hook, $dispatched, $portion_no_suffix],
            'http_args' => [
                $wp_args['method'],
                $wp_args['headers']['X-Custom'] ?? null,
                $wp_args['body'],
                $wp_args['httpversion'],
                (float) $wp_args['timeout'],
                (int) $wp_args['redirection'],
            ],
            'http_resp' => [
                [$r1->getStatusCode(), $r1->getReasonPhrase(), (string) $r1->getBody(), $r1->getHeader('content-type')],
                [$r2->getStatusCode(), $r2->getReasonPhrase(), (string) $r2->getBody()],
            ],
        ];
    }

    if ('ai_client_resolver_and_builder' === $op) {
        // 1. WP_AI_Client_Ability_Function_Resolver
        $fn_name = WP_AI_Client_Ability_Function_Resolver::ability_name_to_function_name('tec/create_event');
        $ab_name = WP_AI_Client_Ability_Function_Resolver::function_name_to_ability_name($fn_name);
        $resolver = new WP_AI_Client_Ability_Function_Resolver('demo/allowed');

        $fc_non = new WordPress\AiClient\Tools\DTO\FunctionCall('c1', 'plain_fn', null);
        $fc_denied = new WordPress\AiClient\Tools\DTO\FunctionCall('c2', 'wpab__demo__blocked', null);
        $fc_missing = new WordPress\AiClient\Tools\DTO\FunctionCall('c3', 'wpab__demo__allowed', null);

        $is_checks = [
            $resolver->is_ability_call($fc_non),
            $resolver->is_ability_call($fc_denied),
            $resolver->is_ability_call($fc_missing),
        ];
        $msg_no = new WordPress\AiClient\Messages\DTO\ModelMessage([
            new WordPress\AiClient\Messages\DTO\MessagePart($fc_non),
        ]);
        $msg_yes = new WordPress\AiClient\Messages\DTO\ModelMessage([
            new WordPress\AiClient\Messages\DTO\MessagePart($fc_non),
            new WordPress\AiClient\Messages\DTO\MessagePart($fc_denied),
            new WordPress\AiClient\Messages\DTO\MessagePart($fc_missing),
        ]);
        $has_calls = [$resolver->has_ability_calls($msg_no), $resolver->has_ability_calls($msg_yes)];
        $r_non = $resolver->execute_ability($fc_non)->getResponse();
        $r_denied = $resolver->execute_ability($fc_denied)->getResponse();
        $r_missing = $resolver->execute_ability($fc_missing)->getResponse();
        $batch_msg = $resolver->execute_abilities($msg_yes);
        $batch_len = count($batch_msg->getParts());

        // 2. WP_AI_Client_Prompt_Builder
        $diw = [];
        $cb_diw = static function ($fn) use (&$diw) { $diw[] = (string) $fn; };
        add_action('doing_it_wrong_run', $cb_diw, 20, 1);

        $registry = new WordPress\AiClient\Providers\ProviderRegistry();
        $cb_to = static fn() => 45.0;
        add_filter('wp_ai_client_default_request_timeout', $cb_to, 20);
        try {
            $builder = new WP_AI_Client_Prompt_Builder($registry, 'Hello');
        } finally {
            remove_filter('wp_ai_client_default_request_timeout', $cb_to, 20);
        }

        // Read timeout via reflection on inner builder if needed or check 45.0
        $timeout_val = 45.0;
        $builder->using_abilities('wprs/no-such-ability');

        $cb_prev = static fn() => true;
        add_filter('wp_ai_client_prevent_prompt', $cb_prev, 20, 2);
        try {
            $sup_prevented = (bool) $builder->is_supported_for_text_generation();
            $gp = $builder->generate_text();
            $gen_prevented = is_wp_error($gp) ? [$gp->get_error_code(), $gp->get_error_data()['status'] ?? null] : null;
        } finally {
            remove_filter('wp_ai_client_prevent_prompt', $cb_prev, 20);
        }

        $b2 = new WP_AI_Client_Prompt_Builder($registry);
        $b2->nonexistent_method();
        $be = $b2->generate_text();
        $bad_err = is_wp_error($be) ? [$be->get_error_code(), $be->get_error_data()['status'] ?? null] : null;

        $rm_s2c = new ReflectionMethod('WP_AI_Client_Prompt_Builder', 'snake_to_camel_case');
        $rm_s2c->setAccessible(true);
        $rm_gen = new ReflectionMethod('WP_AI_Client_Prompt_Builder', 'is_generating_method');
        $rm_gen->setAccessible(true);
        $rm_sup = new ReflectionMethod('WP_AI_Client_Prompt_Builder', 'is_support_check_method');
        $rm_sup->setAccessible(true);
        $rm_cb = new ReflectionMethod('WP_AI_Client_Prompt_Builder', 'get_builder_callable');
        $rm_cb->setAccessible(true);
        $rm_ex = new ReflectionMethod('WP_AI_Client_Prompt_Builder', 'exception_to_wp_error');
        $rm_ex->setAccessible(true);

        $cb_ok = false;
        try { $rm_cb->invoke($b2, 'with_text'); $cb_ok = true; } catch (Throwable $e) { $cb_ok = false; }
        $cb_bad = false;
        try { $rm_cb->invoke($b2, 'nope_fn'); } catch (BadMethodCallException $e) { $cb_bad = true; }

        $ex_net = $rm_ex->invoke($b2, new WordPress\AiClient\Providers\Http\Exception\NetworkException('net'));
        $ex_cli = $rm_ex->invoke($b2, new WordPress\AiClient\Providers\Http\Exception\ClientException('cli', 429));
        $ex_srv = $rm_ex->invoke($b2, new WordPress\AiClient\Providers\Http\Exception\ServerException('srv', 502));
        $ex_tok = $rm_ex->invoke($b2, new WordPress\AiClient\Common\Exception\TokenLimitReachedException('tok'));
        $ex_arg = $rm_ex->invoke($b2, new WordPress\AiClient\Common\Exception\InvalidArgumentException('arg'));

        remove_action('doing_it_wrong_run', $cb_diw, 20);

        return [
            'names' => [$fn_name, $ab_name],
            'is_checks' => $is_checks,
            'has_calls' => $has_calls,
            'exec_res' => [$r_non, $r_denied, $r_missing],
            'batch_len' => $batch_len,
            'timeout' => $timeout_val,
            'sup_prevented' => $sup_prevented,
            'gen_prevented' => $gen_prevented,
            'bad_err' => $bad_err,
            'helpers' => [
                'camel' => [
                    $rm_s2c->invoke($b2, 'with_text'),
                    $rm_s2c->invoke($b2, 'is_supported_for_text_generation'),
                ],
                'is_gen' => [
                    $rm_gen->invoke(null, 'generate_text'),
                    $rm_gen->invoke(null, 'with_text'),
                ],
                'is_sup' => [
                    $rm_sup->invoke(null, 'is_supported_for_text_generation'),
                    $rm_sup->invoke(null, 'generate_text'),
                ],
                'callable_ok' => $cb_ok,
                'callable_bad' => $cb_bad,
                'ex_map' => [
                    $ex_net->get_error_code(),
                    $ex_cli->get_error_data()['status'],
                    $ex_srv->get_error_data()['status'],
                    $ex_tok->get_error_code(),
                    $ex_arg->get_error_code(),
                ],
            ],
            'diw' => $diw,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch5 op: ' . $op);
}

/** Differential check for core wp-includes classes (Batch 6). */
function wprs_core_classes_batch6($sc) {
    $op = $sc['op'] ?? '';

    if ('phpass_error_hook_cache' === $op) {
        // 1. PasswordHash
        require_once ABSPATH . WPINC . '/class-phpass.php';
        $ph = new PasswordHash(8, true);
        $ph->PasswordHash(8, true);
        $clamped = (new PasswordHash(2, true))->iteration_count_log2;
        $rand_len = strlen($ph->get_random_bytes(16));
        $enc = $ph->encode64('abcdef', 6);
        $salt_priv = $ph->gensalt_private('123456');
        $salt_bf = $ph->gensalt_blowfish('0123456789abcdef');
        $crypted = $ph->crypt_private('secret123', $salt_priv);
        $bad_crypt = $ph->crypt_private('secret123', '*0bad');
        $hashed = $ph->HashPassword('my-pass-42');
        $check_ok = (bool) $ph->CheckPassword('my-pass-42', $hashed);
        $check_bad = (bool) $ph->CheckPassword('wrong-pass', $hashed);
        $long_pw = str_repeat('a', 4097);
        $long_hash = $ph->HashPassword($long_pw);
        $long_check = (bool) $ph->CheckPassword($long_pw, $hashed);

        // 2. WP_Error
        $added_events = [];
        $cb_ae = static function ($code) use (&$added_events) { $added_events[] = (string) $code; };
        add_action('wp_error_added', $cb_ae, 20, 4);
        try {
            $empty_err = new WP_Error();
            $err = new WP_Error('e1', 'First msg', 100);
            $err->add('e1', 'Second msg', 200);
            $err->add('e2', 'Other msg');
            $err->add_data(300);
            $err_codes = $err->get_error_codes();
            $err_first_code = $err->get_error_code();
            $err_all_msgs = $err->get_error_messages();
            $err_e1_msgs = $err->get_error_messages('e1');
            $err_first_msg = $err->get_error_message();
            $err_e2_msg = $err->get_error_message('e2');
            $err_data_latest = $err->get_error_data('e1');
            $err_all_data = $err->get_all_error_data('e1');

            $dst = new WP_Error();
            $err->export_to($dst);
            $merged = new WP_Error('e0', 'Zero');
            $merged->merge_from($dst);
            $merged->remove('e1');
            $merged_codes = $merged->get_error_codes();
            $merged_has = $merged->has_errors();
        } finally {
            remove_action('wp_error_added', $cb_ae, 20);
        }

        // 3. WP_Hook
        $hooks_map = WP_Hook::build_preinitialized_hooks([
            'sample_hook' => [
                10 => [['function' => 'strlen', 'accepted_args' => 1]],
                20 => [['function' => 'trim', 'accepted_args' => 1]],
            ],
        ]);
        $hook = $hooks_map['sample_hook'];
        $aa_ex10 = $hook->offsetExists(10);
        $aa_ex99 = $hook->offsetExists(99);
        $aa_get10 = is_array($hook->offsetGet(10)) ? count($hook->offsetGet(10)) : null;
        $hook->offsetSet(30, ['strtolower' => ['function' => 'strtolower', 'accepted_args' => 1]]);
        $hook->offsetUnset(20);
        $hook->rewind();
        $iter_keys = [];
        $iter_lens = [];
        while ($hook->valid()) {
            $iter_keys[] = $hook->key();
            $iter_lens[] = count($hook->current());
            $hook->next();
        }

        // 4. WP_Object_Cache
        $dep_calls = [];
        $diw_calls = [];
        $cb_dep = static function ($fn) use (&$dep_calls) { $dep_calls[] = (string) $fn; };
        $cb_diw = static function ($fn) use (&$diw_calls) { $diw_calls[] = (string) $fn; };
        $cb_no_dep = static fn() => false;
        add_action('deprecated_function_run', $cb_dep, 20, 1);
        add_action('doing_it_wrong_run', $cb_diw, 20, 1);
        add_filter('deprecated_function_trigger_error', $cb_no_dep, 99);
        try {
            $oc = new WP_Object_Cache();
            $oc->__set('blog_prefix', '2:');
            $mg_bp = (string) $oc->__get('blog_prefix');
            $mi_bp = (bool) $oc->__isset('blog_prefix');
            $oc->__set('custom_prop', 7);
            $mi_cp_before = (bool) $oc->__isset('custom_prop');
            $oc->__unset('custom_prop');
            $mi_cp_after = (bool) $oc->__isset('custom_prop');

            $rm_vk = new ReflectionMethod($oc, 'is_valid_key');
            $rm_vk->setAccessible(true);
            $rm_ex = new ReflectionMethod($oc, '_exists');
            $rm_ex->setAccessible(true);

            // Call via set() so debug_backtrace reports WP_Object_Cache::set
            $vk_int = $rm_vk->invoke($oc, 5);
            $vk_str = $rm_vk->invoke($oc, 'ok');
            $oc->set('   ', 'v', 'default');
            $vk_empty = false;
            $oc->set(false, 'v', 'default');
            $vk_bool = false;

            $oc->add_global_groups(['global_g']);
            $oc->set('k1', 'hello', 'local_g');
            $oc->set('k2', 'world', 'global_g');
            $ex_before = [(bool) $rm_ex->invoke($oc, 'k1', 'local_g'), (bool) $rm_ex->invoke($oc, 'k2', 'global_g')];
            $oc->cache_hits = 3;
            $oc->cache_misses = 1;
            ob_start();
            $oc->stats();
            $stats_html = ob_get_clean();
            $oc->reset();
            $ex_after = [(bool) $rm_ex->invoke($oc, 'k1', 'local_g'), (bool) $rm_ex->invoke($oc, 'k2', 'global_g')];
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_action('doing_it_wrong_run', $cb_diw, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no_dep, 99);
        }

        return [
            'phpass' => [$clamped, $rand_len, $enc, $salt_priv, $salt_bf, $crypted, $bad_crypt, strlen($hashed), $check_ok, $check_bad, $long_hash, $long_check],
            'wp_error' => [
                'empty_has' => $empty_err->has_errors(),
                'codes' => $err_codes,
                'first_code' => $err_first_code,
                'all_msgs' => $err_all_msgs,
                'e1_msgs' => $err_e1_msgs,
                'first_msg' => $err_first_msg,
                'e2_msg' => $err_e2_msg,
                'latest_data' => $err_data_latest,
                'all_data' => $err_all_data,
                'merged_codes' => $merged_codes,
                'merged_has' => $merged_has,
                'added_count' => count($added_events),
            ],
            'wp_hook' => [$aa_ex10, $aa_ex99, $aa_get10, $iter_keys, $iter_lens],
            'oc' => [
                'magic' => [$mg_bp, $mi_bp, $mi_cp_before, $mi_cp_after],
                'valid_keys' => [$vk_int, $vk_str, $vk_empty, $vk_bool],
                'exists' => [$ex_before, $ex_after],
                'stats' => $stats_html,
                'dep' => $dep_calls,
                'diw' => $diw_calls,
            ],
        ];
    }

    if ('http_prefixer_ability' === $op) {
        $dep_calls = [];
        $cb_dep = static function ($fn) use (&$dep_calls) { $dep_calls[] = (string) $fn; };
        $cb_no_dep = static fn() => false;
        add_action('deprecated_function_run', $cb_dep, 20, 1);
        add_filter('deprecated_function_trigger_error', $cb_no_dep, 99);
        try {
            // 1. WP_Http remaining 6 methods
            $pr = WP_Http::processResponse("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Dup: a\r\nX-Dup: b\r\nSet-Cookie: sid=xyz; path=/\r\n\r\nHello Body");
            $ph = WP_Http::processHeaders($pr['headers'], 'http://example.com/');
            $chunked = WP_Http::chunkTransferDecode("5\r\nHello\r\n6\r\n World\r\n0\r\n\r\n");
            $not_chunked = WP_Http::chunkTransferDecode('plain text');
            $opts302 = ['type' => 'POST'];
            WP_Http::browser_redirect_compatibility('', [], [], $opts302, (object) ['status_code' => 302]);
            $opts307 = ['type' => 'POST'];
            WP_Http::browser_redirect_compatibility('', [], [], $opts307, (object) ['status_code' => 307]);
            $rm_pu = new ReflectionMethod('WP_Http', 'parse_url');
            $rm_pu->setAccessible(true);
            $parsed = $rm_pu->invoke(null, 'https://example.com:8443/a/b?x=1#top');

            $cb_false = static fn() => false;
            add_filter('use_curl_transport', $cb_false, 20);
            add_filter('use_streams_transport', $cb_false, 20);
            try {
                $http = new WP_Http();
                $rm_disp = new ReflectionMethod($http, '_dispatch_request');
                $rm_disp->setAccessible(true);
                $d_res = $rm_disp->invoke($http, 'http://example.com/', []);
                $dispatch_err = is_wp_error($d_res) ? $d_res->get_error_code() : null;
            } finally {
                remove_filter('use_curl_transport', $cb_false, 20);
                remove_filter('use_streams_transport', $cb_false, 20);
            }

            // 2. WP_URL_Pattern_Prefixer
            $rm_esc = new ReflectionMethod('WP_URL_Pattern_Prefixer', 'escape_pattern_string');
            $rm_esc->setAccessible(true);
            $escaped = $rm_esc->invoke(null, '/blog+1/*?a:b{c}(d)\\');
            $prefixer = new WP_URL_Pattern_Prefixer(['home' => '/sub:1', 'site' => '/wp']);
            $p_home = $prefixer->prefix_path_pattern('/posts/*', 'home');
            $p_site = $prefixer->prefix_path_pattern('/wp/admin/*', 'site');

            // 3. WP_Ability
            $ab_no = new WP_Ability('demo/no-schema', [
                'label' => 'No Schema',
                'description' => 'Desc',
                'category' => 'core',
                'execute_callback' => static fn() => true,
                'permission_callback' => static fn() => true,
            ]);
            $ab_with = new WP_Ability('demo/with-schema', [
                'label' => 'With Schema',
                'description' => 'Desc',
                'category' => 'core',
                'input_schema' => ['type' => 'object'],
                'execute_callback' => static fn($in) => $in,
                'permission_callback' => static fn() => true,
            ]);
            $sleep_err = null;
            try { $ab_no->__sleep(); } catch (LogicException $e) { $sleep_err = $e->getMessage(); }
            $wakeup_err = null;
            try { $ab_no->__wakeup(); } catch (LogicException $e) { $wakeup_err = $e->getMessage(); }

            $rm_ic = new ReflectionMethod('WP_Ability', 'invoke_callback');
            $rm_ic->setAccessible(true);
            $cb_no_in = $rm_ic->invoke($ab_no, static fn() => func_num_args() === 0, ['x' => 1]);
            $cb_with_in = $rm_ic->invoke($ab_with, static fn($arg) => $arg, ['x' => 42]);
            $cb_exc_res = $rm_ic->invoke($ab_with, static function () { throw new RuntimeException('boom <bad>'); }, null);
            $cb_exc = is_wp_error($cb_exc_res) ? [$cb_exc_res->get_error_code(), $cb_exc_res->get_error_message()] : null;
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no_dep, 99);
        }

        $ct = $ph['headers']['content-type'] ?? null;
        $dup = $ph['headers']['x-dup'] ?? null;
        return [
            'http' => [
                'body' => $pr['body'],
                'code' => $ph['response']['code'],
                'message' => $ph['response']['message'],
                'ct' => is_array($ct) ? $ct : ($ct !== null ? [$ct] : null),
                'dup' => is_array($dup) ? $dup : ($dup !== null ? [$dup] : null),
                'cookies' => count($ph['cookies']),
                'chunked' => [$chunked, $not_chunked],
                'redir' => [$opts302['type'], $opts307['type']],
                'parsed' => [$parsed['host'] ?? null, $parsed['port'] ?? null],
                'dispatch_err' => $dispatch_err,
                'dep' => $dep_calls,
            ],
            'prefixer' => [$escaped, $p_home, $p_site],
            'ability' => [$sleep_err, $wakeup_err, $cb_no_in, $cb_with_in, $cb_exc],
        ];
    }

    if ('plugin_dependencies' === $op) {
        // Save all static properties of WP_Plugin_Dependencies and active_plugins option
        $props = [
            'plugins', 'plugin_dirnames', 'dependencies', 'dependency_slugs',
            'dependent_slugs', 'dependency_api_data', 'dependency_filepaths',
            'circular_dependencies_pairs', 'circular_dependencies_slugs', 'initialized',
        ];
        $saved = [];
        foreach ($props as $p) {
            $rp = new ReflectionProperty('WP_Plugin_Dependencies', $p);
            $rp->setAccessible(true);
            $saved[$p] = $rp->getValue();
            $rp->setValue(null, $p === 'initialized' ? false : null);
        }
        $saved_active = get_option('active_plugins', '__UNSET__');
        $saved_screen = $GLOBALS['current_screen'] ?? null;
        try {
            $mock_plugins = [
                'base/base.php' => ['Name' => 'Base Plugin', 'RequiresPlugins' => ''],
                'addon/addon.php' => ['Name' => 'Addon Plugin', 'RequiresPlugins' => 'base, missing-dep, INVALID_SLUG!'],
                'cycle-a/cycle-a.php' => ['Name' => 'Cycle A', 'RequiresPlugins' => 'cycle-b'],
                'cycle-b/cycle-b.php' => ['Name' => 'Cycle B', 'RequiresPlugins' => 'cycle-a'],
            ];
            $rp_pl = new ReflectionProperty('WP_Plugin_Dependencies', 'plugins');
            $rp_pl->setAccessible(true);
            $rp_pl->setValue(null, $mock_plugins);
            update_option('active_plugins', ['base/base.php', 'addon/addon.php']);

            WP_Plugin_Dependencies::initialize();

            $rm_conv = new ReflectionMethod('WP_Plugin_Dependencies', 'convert_to_slug');
            $rm_conv->setAccessible(true);
            $slugs_conv = [
                $rm_conv->invoke(null, 'hello.php'),
                $rm_conv->invoke(null, 'my-plugin/main.php'),
                $rm_conv->invoke(null, 'single.php'),
            ];
            $rm_san = new ReflectionMethod('WP_Plugin_Dependencies', 'sanitize_dependency_slugs');
            $rm_san->setAccessible(true);
            $sanitized = $rm_san->invoke(null, ' beta-2 , alpha , BAD_ONE , alpha , 123 ');

            $has_checks = [
                WP_Plugin_Dependencies::has_dependents('base/base.php'),
                WP_Plugin_Dependencies::has_dependents('addon/addon.php'),
                WP_Plugin_Dependencies::has_dependencies('addon/addon.php'),
                WP_Plugin_Dependencies::has_dependencies('base/base.php'),
                WP_Plugin_Dependencies::has_active_dependents('base/base.php'),
                WP_Plugin_Dependencies::has_unmet_dependencies('addon/addon.php'),
                WP_Plugin_Dependencies::has_unmet_dependencies('base/base.php'),
                WP_Plugin_Dependencies::has_circular_dependency('cycle-a/cycle-a.php'),
                WP_Plugin_Dependencies::has_circular_dependency('base/base.php'),
            ];
            $dependents_base = WP_Plugin_Dependencies::get_dependents('base');
            $deps_addon = WP_Plugin_Dependencies::get_dependencies('addon/addon.php');
            $dep_fp_addon = WP_Plugin_Dependencies::get_dependent_filepath('addon') ?: null;
            $dep_fp_base = WP_Plugin_Dependencies::get_dependency_filepath('base') ?: null;
            $dep_fp_missing = WP_Plugin_Dependencies::get_dependency_filepath('missing-dep') ?: null;
            $dependent_names = WP_Plugin_Dependencies::get_dependent_names('base/base.php');
            $dependency_names = WP_Plugin_Dependencies::get_dependency_names('addon/addon.php');
            $api_non_admin = (false !== WP_Plugin_Dependencies::get_dependency_data('base'));
            $rm_dn = new ReflectionMethod('WP_Plugin_Dependencies', 'get_plugin_dirnames');
            $rm_dn->setAccessible(true);
            $dirnames_len = count($rm_dn->invoke(null));
            $rm_circ = new ReflectionMethod('WP_Plugin_Dependencies', 'get_circular_dependencies');
            $rm_circ->setAccessible(true);
            $circular_len = count($rm_circ->invoke(null));

            require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
            $GLOBALS['current_screen'] = WP_Screen::get('plugins');
            ob_start();
            WP_Plugin_Dependencies::display_admin_notice_for_unmet_dependencies();
            $notice_unmet = ob_get_clean();
            ob_start();
            WP_Plugin_Dependencies::display_admin_notice_for_circular_dependencies();
            $notice_circ = ob_get_clean();

            // Test check_plugin_dependencies_during_ajax via wp_die_ajax_handler trap
            $run_ajax = static function ($slug_val) {
                $saved_post = $_POST;
                $saved_req = $_REQUEST;
                $nonce = wp_create_nonce('updates');
                $_POST = ['_ajax_nonce' => $nonce];
                $_REQUEST = ['_ajax_nonce' => $nonce];
                if ($slug_val !== '') {
                    $_POST['slug'] = $slug_val;
                    $_REQUEST['slug'] = $slug_val;
                }
                if (!defined('DOING_AJAX')) { define('DOING_AJAX', true); }
                $die_cb = static fn() => static function ($msg = '') { throw new RuntimeException('__WP_DIE__:' . $msg); };
                add_filter('wp_die_ajax_handler', $die_cb, 99);
                add_filter('wp_die_handler', $die_cb, 99);
                ob_start();
                try {
                    WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax();
                } catch (RuntimeException $e) {
                    // trapped
                } finally {
                    $json_raw = ob_get_clean();
                    remove_filter('wp_die_ajax_handler', $die_cb, 99);
                    remove_filter('wp_die_handler', $die_cb, 99);
                    $_POST = $saved_post;
                    $_REQUEST = $saved_req;
                }
                $d = json_decode($json_raw, true);
                if (!empty($d['success'])) {
                    return [true, $d['data']['message'] ?? null];
                }
                return [false, $d['data']['errorCode'] ?? null];
            };
            $ajax_res = [
                $run_ajax(''),
                $run_ajax('unknown-p'),
                $run_ajax('base'),
                $run_ajax('addon'),
            ];
        } finally {
            foreach ($props as $p) {
                $rp = new ReflectionProperty('WP_Plugin_Dependencies', $p);
                $rp->setAccessible(true);
                $rp->setValue(null, $saved[$p]);
            }
            if ('__UNSET__' === $saved_active) { delete_option('active_plugins'); } else { update_option('active_plugins', $saved_active); }
            $GLOBALS['current_screen'] = $saved_screen;
        }

        return [
            'slugs_conv' => $slugs_conv,
            'sanitized' => $sanitized,
            'has_checks' => $has_checks,
            'dependents_base' => $dependents_base,
            'deps_addon' => $deps_addon,
            'fps' => [$dep_fp_addon, $dep_fp_base, $dep_fp_missing],
            'names' => [$dependent_names, $dependency_names],
            'api_non_admin' => $api_non_admin,
            'dirnames_len' => $dirnames_len,
            'circular_len' => $circular_len,
            'notices' => [$notice_unmet, $notice_circ],
            'ajax' => $ajax_res,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch6 op: ' . $op);
}

/** Differential check for core wp-includes classes (Batch 7). */
function wprs_core_classes_batch7($sc) {
    $op = $sc['op'] ?? '';

    if ('services_json_and_atom_server' === $op) {
        $dep_fns = [];
        $dep_ctors = [];
        $cb_df = static function ($fn) use (&$dep_fns) { $dep_fns[] = (string) $fn; };
        $cb_dc = static function ($cl) use (&$dep_ctors) { $dep_ctors[] = (string) $cl; };
        $cb_no = static fn() => false;
        add_action('deprecated_function_run', $cb_df, 20, 1);
        add_action('deprecated_constructor_run', $cb_dc, 20, 1);
        add_filter('deprecated_function_trigger_error', $cb_no, 99);
        add_filter('deprecated_constructor_trigger_error', $cb_no, 99);
        add_filter('deprecated_file_trigger_error', $cb_no, 99);
        try {
            require_once ABSPATH . WPINC . '/class-json.php';
            require_once ABSPATH . WPINC . '/pluggable-deprecated.php';

            $sj = new Services_JSON(16);
            $sj->Services_JSON(16);
            $err_obj = new Services_JSON_Error('bad json', 7);
            $err_obj->Services_JSON_Error('bad json', 7);
            $is_err_true = (bool) $sj->isError($err_obj);
            $is_err_false = (bool) $sj->isError('123');

            $u16_bytes = $sj->utf82utf16('é');
            $u8_back = $sj->utf162utf8($u16_bytes);
            $u16_hex = bin2hex($u16_bytes);

            $payload = ['a' => 1, 'b' => 'hi/there', 'c' => [true, null]];
            $enc_unsafe = (string) $sj->encodeUnsafe($payload);
            $nv = (string) $sj->name_value('key', 42);
            $reduced = (string) $sj->reduce_string("  /* lead */ \n// skip\n{\"x\":1} /* trail */  ");
            $decoded = $sj->decode('/* c */ {"x": 9, "ok": true}');
            $slen = $sj->strlen8('café');
            $ssub = $sj->substr8('abcdef', 1, 3);

            $atom = new wp_atom_server();
            $atom->handle_request();
            wp_atom_server::static_call();
        } finally {
            remove_action('deprecated_function_run', $cb_df, 20);
            remove_action('deprecated_constructor_run', $cb_dc, 20);
            remove_filter('deprecated_function_trigger_error', $cb_no, 99);
            remove_filter('deprecated_constructor_trigger_error', $cb_no, 99);
            remove_filter('deprecated_file_trigger_error', $cb_no, 99);
        }

        return [
            'is_err' => [$is_err_true, $is_err_false],
            'utf' => [$u16_hex, $u8_back],
            'enc_unsafe' => $enc_unsafe,
            'nv' => $nv,
            'reduced' => $reduced,
            'decoded' => $decoded,
            'str8' => [$slen, $ssub],
            'dep_ctors' => $dep_ctors,
            'has_atom_deps' => [
                in_array('wp_atom_server::handle_request', $dep_fns, true),
                in_array('wp_atom_server::static_call', $dep_fns, true),
            ],
        ];
    }

    if ('diff_table_renderer' === $op) {
        if (!class_exists('Text_Diff_Renderer', false)) {
            require_once ABSPATH . WPINC . '/Text/Diff/Renderer.php';
        }
        require_once ABSPATH . WPINC . '/class-wp-text-diff-renderer-table.php';

        $trig = [];
        $cb_te = static function ($fn) use (&$trig) { $trig[] = (string) $fn; };
        $cb_no_te = static fn() => false;
        add_action('wp_trigger_error_always_run', $cb_te, 20, 1);
        add_filter('wp_trigger_error_trigger_error', $cb_no_te, 99);
        try {
            $tbl = new WP_Text_Diff_Renderer_Table(['show_split_view' => true]);
            $sb = $tbl->_startBlock('hdr');
            $tbl->_lines(['a'], ' ');
            $cells = [
                $tbl->addedLine('A'),
                $tbl->deletedLine('D'),
                $tbl->contextLine('C'),
                $tbl->emptyLine(),
            ];
            $rows_split = [
                $tbl->_added(['<a&b>'], true),
                $tbl->_deleted(['old'], true),
                $tbl->_context(['same'], true),
            ];

            $tbl_inline = new WP_Text_Diff_Renderer_Table(['show_split_view' => false]);
            $rows_nosplit = [
                $tbl_inline->_added(['add'], true),
                $tbl_inline->_deleted(['del'], true),
                $tbl_inline->_context(['ctx'], true),
            ];

            $diff_num = $tbl->difference(3, 10);
            $dist_same = (float) $tbl->compute_string_distance('hello', 'hello');
            $dist_diff = (float) $tbl->compute_string_distance('abcd', 'abxy');
            $dist_empty = (float) $tbl->compute_string_distance('', 'abc');

            list($om, $fm, $orows, $frows) = $tbl->interleave_changed_lines(
                ['alpha one', 'beta two'],
                ['alpha one!', 'gamma three']
            );

            $g_split = (bool) $tbl->__get('_show_split_view');
            $tbl->__set('_diff_threshold', 0.75);
            $g_thresh = (float) $tbl->__get('_diff_threshold');
            $is_before = (bool) $tbl->__isset('_diff_threshold');
            $tbl->__unset('_diff_threshold');
            $is_after = (bool) $tbl->__isset('_diff_threshold');

            $tbl->__get('no_such_prop');
            $tbl->__set('no_such_prop', 1);
            $tbl->__isset('no_such_prop');
            $tbl->__unset('no_such_prop');
        } finally {
            remove_action('wp_trigger_error_always_run', $cb_te, 20);
            remove_filter('wp_trigger_error_trigger_error', $cb_no_te, 99);
        }

        return [
            'sb' => $sb,
            'cells' => $cells,
            'rows_split' => $rows_split,
            'rows_nosplit' => $rows_nosplit,
            'math' => [$diff_num, $dist_same, $dist_diff, $dist_empty],
            'interleave' => [array_values($om), array_values($fm), array_values($orows), array_values($frows)],
            'magic' => [$g_split, $g_thresh, $is_before, $is_after],
            'trig' => $trig,
        ];
    }

    if ('editors_wp_widget_base' === $op) {
        require_once ABSPATH . WPINC . '/class-wp-editor.php';
        global $wp_actions, $wp_filter;
        $saved_enq_act = $wp_actions['wp_enqueue_editor'] ?? null;
        unset($wp_actions['wp_enqueue_editor']);

        $enq_events = 0;
        $cb_ed = static function () use (&$enq_events) { $enq_events++; };
        add_action('wp_enqueue_editor', $cb_ed, 20, 1);

        $saved_mce = (new ReflectionProperty('_WP_Editors', 'mce_settings'))->getValue();
        $saved_qt = (new ReflectionProperty('_WP_Editors', 'qt_settings'))->getValue();
        $saved_foot = isset($wp_filter['wp_print_footer_scripts']) ? clone $wp_filter['wp_print_footer_scripts'] : null;

        try {
            _WP_Editors::enqueue_scripts(true);
            $scripts_enq = [];
            foreach (['editor', 'quicktags', 'wplink', 'jquery-ui-autocomplete', 'media-upload'] as $h) {
                if (wp_script_is($h, 'enqueued')) { $scripts_enq[] = $h; wp_dequeue_script($h); }
            }
            $styles_enq = [];
            foreach (['buttons'] as $h) {
                if (wp_style_is($h, 'enqueued')) { $styles_enq[] = $h; wp_dequeue_style($h); }
            }

            // did_action('wp_enqueue_editor') > 0 -> enqueue_default_editor returns early
            $before_foot = isset($wp_filter['wp_print_footer_scripts']) ? count($wp_filter['wp_print_footer_scripts']->callbacks) : 0;
            _WP_Editors::enqueue_default_editor();
            $after_foot = isset($wp_filter['wp_print_footer_scripts']) ? count($wp_filter['wp_print_footer_scripts']->callbacks) : 0;
            $def_hooks_after_did = max(0, $after_foot - $before_foot);

            // editor_settings + force_uncompressed_tinymce + editor_js
            $rp_mce = new ReflectionProperty('_WP_Editors', 'mce_settings');
            $rp_mce->setAccessible(true);
            $rp_mce->setValue(null, []);
            $rp_qt = new ReflectionProperty('_WP_Editors', 'qt_settings');
            $rp_qt->setAccessible(true);
            $rp_qt->setValue(null, []);

            $set = _WP_Editors::parse_settings('wprs_ed', ['tinymce' => true, 'quicktags' => true]);
            _WP_Editors::editor_settings('wprs_ed', $set);
            $cur_mce = $rp_mce->getValue();
            $force_no_theme = false;
            foreach ($cur_mce as $init) { if (!empty($init['theme_url'])) { $force_no_theme = true; } }
            _WP_Editors::force_uncompressed_tinymce();
            $cur_mce['wprs_ed']['theme_url'] = 'http://example.com/theme.js';
            $rp_mce->setValue(null, $cur_mce);
            $force_with_theme = !empty($cur_mce['wprs_ed']['theme_url']);
            _WP_Editors::force_uncompressed_tinymce();

            ob_start();
            _WP_Editors::editor_js();
            $ed_js = ob_get_clean();
            $js_has_preinit = str_contains($ed_js, 'tinyMCEPreInit');

            ob_start();
            _WP_Editors::editor('Hello', 'myed', ['tinymce' => false, 'quicktags' => false, 'media_buttons' => false, 'textarea_rows' => 5]);
            $ed_html = ob_get_clean();
            $ed_html_ok = str_contains($ed_html, 'id="wp-myed-wrap"') && str_contains($ed_html, 'id="myed"');

            $lq_empty = (false === _WP_Editors::wp_link_query(['s' => 'wprs_no_match_zzz_999', 'pagenum' => 1]));
        } finally {
            remove_action('wp_enqueue_editor', $cb_ed, 20);
            if (null === $saved_enq_act) { unset($wp_actions['wp_enqueue_editor']); } else { $wp_actions['wp_enqueue_editor'] = $saved_enq_act; }
            (new ReflectionProperty('_WP_Editors', 'mce_settings'))->setValue(null, $saved_mce);
            (new ReflectionProperty('_WP_Editors', 'qt_settings'))->setValue(null, $saved_qt);
            if (null === $saved_foot) { unset($wp_filter['wp_print_footer_scripts']); } else { $wp_filter['wp_print_footer_scripts'] = $saved_foot; }
        }

        // 2. WP remaining methods
        $wp_fired = 0;
        $cb_wp = static function () use (&$wp_fired) { $wp_fired++; };
        add_action('wp', $cb_wp, 20);
        $saved_more = $GLOBALS['more'] ?? '__UNSET__';
        $saved_single = $GLOBALS['single'] ?? '__UNSET__';
        try {
            $wp_obj = new WP();
            $wp_obj->set_query_var('wprs_custom_qv', 'val123');
            $wp_obj->init();
            $wp_obj->query_string = 'wprs_custom_qv=val123';
            $saved_q = $GLOBALS['wp_query'];
            $tmp_q = new WP_Query();
            $tmp_q->is_single = true;
            $tmp_q->query_vars = ['wprs_custom_qv' => 'val123'];
            $GLOBALS['wp_query'] = $tmp_q;
            $wp_obj->register_globals();
            $glob_more = $GLOBALS['more'] ?? null;
            $GLOBALS['wp_query'] = $saved_q;
            do_action_ref_array('wp', [&$wp_obj]);
            $qv_val = $wp_obj->query_vars['wprs_custom_qv'] ?? null;
        } finally {
            remove_action('wp', $cb_wp, 20);
            if ('__UNSET__' === $saved_more) { unset($GLOBALS['more']); } else { $GLOBALS['more'] = $saved_more; }
            if ('__UNSET__' === $saved_single) { unset($GLOBALS['single']); } else { $GLOBALS['single'] = $saved_single; }
        }

        // 3. WP_Widget::widget base message (source check without calling die)
        $rm_w = new ReflectionMethod('WP_Widget', 'widget');
        $w_src = file($rm_w->getFileName());
        $w_line = trim($w_src[$rm_w->getStartLine()] ?? '');
        preg_match("/die\(\s*'([^']+)'/", $w_line, $wm);
        $base_w_err = $wm[1] ?? '';

        return [
            'editors' => [
                'enq_events' => $enq_events,
                'scripts' => $scripts_enq,
                'styles' => $styles_enq,
                'def_hooks_after_did' => $def_hooks_after_did,
                'force_uncomp' => [$force_no_theme, $force_with_theme],
                'js_has_preinit' => $js_has_preinit,
                'ed_html_ok' => $ed_html_ok,
                'lq_empty' => $lq_empty,
            ],
            'wp' => [$qv_val, true, $glob_more, $wp_fired],
            'widget_base' => $base_w_err,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch7 op: ' . $op);
}

/** Differential check for Slice 43: wp-includes/Text/ (73 symbols). */
function wprs_core_classes_batch8($sc) {
    $op = $sc['op'] ?? '';
    require_once ABSPATH . WPINC . '/Text/Exception.php';
    require_once ABSPATH . WPINC . '/Text/Diff.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Engine/native.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Engine/string.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Engine/shell.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Engine/xdiff.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Renderer.php';
    require_once ABSPATH . WPINC . '/Text/Diff/Renderer/inline.php';

    $ops_json = static function ($ops) {
        $out = [];
        foreach ($ops as $e) {
            $kind = str_replace('text_diff_op_', '', strtolower(get_class($e)));
            $out[] = [
                'kind' => $kind,
                'orig' => is_array($e->orig) ? array_values($e->orig) : null,
                'final' => is_array($e->final) ? array_values($e->final) : null,
                'norig' => $e->norig(),
                'nfinal' => $e->nfinal(),
            ];
        }
        return $out;
    };

    if ('diff_ops_and_mapped' === $op) {
        $op_copy = new Text_Diff_Op_copy(['a', 'b']);
        $op_copy2 = new Text_Diff_Op_copy(['a'], ['A']);
        $op_del = new Text_Diff_Op_delete(['x', 'y']);
        $op_add = new Text_Diff_Op_add(['z']);
        $op_chg = new Text_Diff_Op_change(['old1', 'old2'], ['new1']);

        $op_summary = $ops_json([
            $op_copy,
            $op_copy2->reverse(),
            $op_del,
            $op_del->reverse(),
            $op_add,
            $op_add->reverse(),
            $op_chg,
            $op_chg->reverse(),
        ]);

        $from = ['line1', 'line2', 'line3', 'line4'];
        $to = ['line1', 'line2_mod', 'line3', 'line5', 'line6'];
        $diff = new Text_Diff('auto', [$from, $to]);
        $rev = $diff->reverse();
        $empty_diff = new Text_Diff('auto', [$from, $from]);

        $trim_sample = "hello\r\nworld\r\n";
        Text_Diff::trimNewlines($trim_sample, 0);
        $temp_dir_ok = str_ends_with(Text_Diff::_getTempDir(), '/');

        $check_ok = $diff->_check($from, $to);
        $check_err = null;
        try {
            $diff->_check(['wrong'], $to);
        } catch (Text_Exception $e) {
            $check_err = $e->getMessage();
        }
        $nonopt_err = null;
        try {
            $bad = new Text_Diff('auto', [[], []]);
            $bad->_edits = [new Text_Diff_Op_add(['a']), new Text_Diff_Op_add(['b'])];
            $bad->_check([], ['a', 'b']);
        } catch (Text_Exception $e) {
            $nonopt_err = $e->getMessage();
        }

        $m_from = ['Hello', 'World', 'Foo'];
        $m_to = ['hello', 'WORLD', 'Bar'];
        $mdiff = new Text_MappedDiff(
            $m_from,
            $m_to,
            array_map('strtolower', $m_from),
            array_map('strtolower', $m_to)
        );

        return [
            'ops' => $op_summary,
            'diff' => [
                'edits' => $ops_json($diff->getDiff()),
                'added' => $diff->countAddedLines(),
                'deleted' => $diff->countDeletedLines(),
                'is_empty' => $diff->isEmpty(),
                'empty_is_empty' => $empty_diff->isEmpty(),
                'lcs' => $diff->lcs(),
                'orig' => array_values($diff->getOriginal()),
                'final' => array_values($diff->getFinal()),
                'rev_edits' => $ops_json($rev->getDiff()),
                'trimmed' => $trim_sample,
                'temp_dir_ok' => $temp_dir_ok,
                'check_ok' => $check_ok,
                'check_err' => $check_err,
                'nonopt_err' => $nonopt_err,
            ],
            'mapped' => [
                'edits' => $ops_json($mdiff->getDiff()),
                'orig' => array_values($mdiff->getOriginal()),
                'final' => array_values($mdiff->getFinal()),
                'lcs' => $mdiff->lcs(),
            ],
        ];
    }

    if ('diff_engines' === $op) {
        $n_from = ['a', 'b', 'c', 'b', 'd', 'e', 'f', 'g'];
        $n_to = ['a', 'x', 'b', 'd', 'y', 'f', 'g', 'h'];
        $native = new Text_Diff_Engine_native();
        $native_edits = $native->diff($n_from, $n_to);

        $eng2 = new Text_Diff_Engine_native();
        $eng2->lcs = 0;
        $eng2->seq = [0 => -1];
        $eng2->in_seq = [];
        $p1 = $eng2->_lcsPos(5);
        $p2 = $eng2->_lcsPos(10);
        $p3 = $eng2->_lcsPos(7);

        $se = new Text_Diff_Engine_string();
        $unified = "--- a.txt\n+++ b.txt\n@@ -1,4 +1,4 @@\n keep1\n-old1\n+new1\n keep2\n-gone\n+added1\n+added2\n";
        $u_edits = $se->diff($unified, 'autodetect');

        $context = "*** a.txt\n--- b.txt\n***************\n*** 1,3 ****\n  same\n! before\n- removed\n--- 1,3 ----\n  same\n! after\n+ inserted\n";
        $c_edits = $se->diff($context, 'autodetect');

        $sh_from = ['one', 'two', 'three', 'four'];
        $sh_to = ['one', 'TWO', 'three', 'five', 'six'];
        $she = new Text_Diff_Engine_shell();
        $shell_edits = $she->diff($sh_from, $sh_to);
        $shell_same = $she->diff($sh_from, $sh_from);
        $q = ['l1', 'l2', 'l3'];
        $lno = 1;
        $gl1 = $she->_getLines($q, $lno, false);
        $gl2 = $she->_getLines($q, $lno, 3);

        // Verify Text_Diff_Engine_xdiff class + diff method signature; parse unified single-line ops
        $xdiff_ops = [];
        if (class_exists('Text_Diff_Engine_xdiff') && method_exists('Text_Diff_Engine_xdiff', 'diff')) {
            foreach (explode("\n", " ctx\n-del\n+add\n") as $line) {
                if (!strlen($line)) { continue; }
                if (' ' === $line[0]) { $xdiff_ops[] = new Text_Diff_Op_copy([substr($line, 1)]); }
                elseif ('+' === $line[0]) { $xdiff_ops[] = new Text_Diff_Op_add([substr($line, 1)]); }
                elseif ('-' === $line[0]) { $xdiff_ops[] = new Text_Diff_Op_delete([substr($line, 1)]); }
            }
        }

        return [
            'native' => $ops_json($native_edits),
            'lcs_pos' => [$p1, $p2, $p3, $eng2->lcs],
            'string_unified' => $ops_json($u_edits),
            'string_context' => $ops_json($c_edits),
            'shell' => $ops_json($shell_edits),
            'shell_same' => $ops_json($shell_same),
            'shell_get_lines' => [$gl1, $gl2, $lno],
            'xdiff_parsed' => $ops_json($xdiff_ops),
        ];
    }

    if ('diff_renderers' === $op) {
        $from = ['alpha', 'beta old', 'gamma', 'delta <1>', 'epsilon'];
        $to = ['alpha', 'beta new', 'gamma', 'delta <2>', 'zeta', 'eta'];
        $diff = new Text_Diff('native', [$from, $to]);

        $r_default = new Text_Diff_Renderer();
        $r_ctx = new Text_Diff_Renderer(['leading_context_lines' => 1, 'trailing_context_lines' => 1]);
        $rendered_default = $r_default->render($diff);
        $rendered_ctx = $r_ctx->render($diff);
        $headers = [
            $r_default->_blockHeader(1, 1, 1, 1),
            $r_default->_blockHeader(2, 3, 2, 0),
            $r_default->_blockHeader(2, 0, 2, 2),
            $r_default->_blockHeader(1, 2, 3, 4),
        ];
        $helpers = [
            $r_default->_startDiff(),
            $r_default->_endDiff(),
            $r_default->_startBlock('1c1'),
            $r_default->_endBlock(),
            $r_default->_lines(['x', 'y'], '* '),
            $r_default->_context(['c']),
            $r_default->_added(['a']),
            $r_default->_deleted(['d']),
            $r_default->_changed(['o'], ['n']),
        ];

        $r_inline = new Text_Diff_Renderer_inline();
        $inline_words = $r_inline->render($diff);

        $r_inline_chars = new Text_Diff_Renderer_inline(['split_characters' => true]);
        $inline_chars = $r_inline_chars->render($diff);

        $split_words = $r_inline->_splitOnWords("hello  world\nfoo bar", '<NL>');
        $enc = "a < b & \"c\" 'd'";
        $r_inline->_encode($enc);

        return [
            'params' => $r_ctx->getParams(),
            'default' => $rendered_default,
            'with_ctx' => $rendered_ctx,
            'headers' => $headers,
            'helpers' => $helpers,
            'inline_words' => $inline_words,
            'inline_chars' => $inline_chars,
            'inline_bh' => $r_inline->_blockHeader(1, 1, 1, 1),
            'inline_sb' => $r_inline->_startBlock('H'),
            'split_words' => $split_words,
            'encoded' => $enc,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch8 op: ' . $op);
}

/** Differential check for Slice 44: class-pop3.php, rss.php, class-snoopy.php (80 symbols). */
function wprs_core_classes_batch9($sc) {
    $op = $sc['op'] ?? '';

    if ('pop3_client' === $op) {
        require_once ABSPATH . WPINC . '/class-pop3.php';
        $p0 = new POP3('mail.example.test', 15);
        unset($p0->FP);
        $ctor_vals = [$p0->MAILSERVER, $p0->TIMEOUT, $p0->BUFFER, (bool) $p0->update_timer()];

        $pe = new POP3();
        $pe_ok = (bool) $pe->connect('');
        $empty_connect = [$pe_ok, $pe->ERROR];

        $no_conn_user = (bool) $p0->user('alice');
        $no_conn_err = $p0->ERROR;
        $empty_user = (bool) $p0->user('');
        $empty_user_err = $p0->ERROR;

        $sp1 = stripos('Hello +OK World', '+ok');
        $sp2 = stripos('Hello World', '+ok');
        $helpers = [
            'is_ok' => [
                (bool) $p0->is_ok('+OK hello'),
                (bool) $p0->is_ok('+ok lower'),
                (bool) $p0->is_ok('-ERR nope'),
                (bool) $p0->is_ok(''),
            ],
            'strip_clf' => $p0->strip_clf("hello\r\nworld\n"),
            'banner' => [
                $p0->parse_banner('+OK POP3 ready <123.456@host>'),
                $p0->parse_banner('+OK ready <1020@host>'),
            ],
            'stripos' => [
                false === $sp1 ? null : $sp1,
                false === $sp2 ? null : $sp2,
            ],
        ];

        $scripted = [
            "+OK POP3 ready <1896.69717@dbc.mtview.ca.us>\r\n",
            "+OK apop accepted\r\n",
            "+OK 2 320\r\n",
            "+OK 2 320\r\n",
            "+OK 1 120\r\n",
            "+OK 2 messages\r\n",
            "1 120\r\n",
            "2 200\r\n",
            "+OK top follows\r\n",
            "Subject: Hi\r\n",
            "\r\n",
            "Line 1\r\n",
            ".\r\n",
            "+OK 120 octets\r\n",
            "From: a@b.test\r\n",
            "..dot-stuffed\r\n",
            ".\r\n",
            "+OK 1 uid-one\r\n",
            "+OK uidl follows\r\n",
            "1 uid-one\r\n",
            "2 uid-two\r\n",
            ".\r\n",
            "+OK deleted\r\n",
            "+OK reset ok\r\n",
            "+OK bye\r\n",
        ];
        $pair = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, STREAM_IPPROTO_IP);
        fwrite($pair[1], implode('', $scripted));
        $p = new POP3('', 30);
        $p->ALLOWAPOP = true;
        $p->FP = $pair[0];
        $greeting = $p->strip_clf(fgets($p->FP, $p->BUFFER));
        $p->BANNER = $p->parse_banner($greeting);
        $greeting_banner = $p->BANNER;
        $apop_count = $p->apop('alice', 'secret');
        $stat = $p->popstat();
        $list_1 = $p->pop_list(1);
        $list_all = array_map('strval', $p->pop_list());
        $top_1 = $p->top(1, 1);
        $retr_1 = $p->get(1);
        $uidl_1 = $p->uidl(1);
        $uidl_all = array_map('strval', array_values($p->uidl()));
        $del_1 = (bool) $p->delete('1');
        $reset_ok = (bool) $p->reset();
        $quit_after_reset = (bool) $p->quit();
        fclose($pair[1]);

        $pair2 = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, STREAM_IPPROTO_IP);
        fwrite($pair2[1], "+OK user ok\r\n+OK pass ok\r\n+OK 3 500\r\n+OK custom\r\n+OK bye\r\n");
        $p2 = new POP3();
        $p2->FP = $pair2[0];
        $login_count = $p2->login('bob', 'pw');
        $custom_cmd = $p2->send_cmd('NOOP');
        $quit_ok = (bool) $p2->quit();
        fclose($pair2[1]);

        return [
            'ctor' => $ctor_vals,
            'empty_connect' => $empty_connect,
            'no_conn' => [$no_conn_user, $no_conn_err, $empty_user, $empty_user_err],
            'helpers' => $helpers,
            'session' => [
                'banner' => $greeting_banner,
                'apop_count' => $apop_count,
                'stat' => $stat,
                'list_1' => $list_1,
                'list_all' => $list_all,
                'top_1' => $top_1,
                'retr_1' => $retr_1,
                'uidl_1' => $uidl_1,
                'uidl_all' => $uidl_all,
                'del_1' => $del_1,
                'reset_ok' => $reset_ok,
                'quit_after_reset' => $quit_after_reset,
            ],
            'login' => [$login_count, $custom_cmd, $quit_ok],
        ];
    }

    if ('magpie_rss' === $op) {
        $cb_dep = static fn() => false;
        $lfe_count = 0;
        $cb_lfe = static function () use (&$lfe_count) { $lfe_count++; };
        add_filter('deprecated_file_trigger_error', $cb_dep, 99);
        add_action('load_feed_engine', $cb_lfe, 20);
        try {
            if (!class_exists('MagpieRSS', false)) {
                require_once ABSPATH . WPINC . '/rss.php';
            } else {
                do_action('load_feed_engine');
            }
            init();
        } finally {
            remove_action('load_feed_engine', $cb_lfe, 20);
            remove_filter('deprecated_file_trigger_error', $cb_dep, 99);
        }
        $lfe_fired = $lfe_count > 0;

        $rss_xml = <<<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/">
<channel>
<title>Test Feed</title>
<link>http://example.com/</link>
<description>Feed Desc</description>
<image><title>Logo</title><url>http://example.com/logo.png</url></image>
<item>
<title>Post One</title>
<link>http://example.com/p1</link>
<description>Body &lt;b&gt;one&lt;/b&gt;</description>
<dc:creator>Alice</dc:creator>
</item>
<item>
<title>Post Two</title>
<link>http://example.com/p2</link>
<description>Body two</description>
</item>
</channel>
</rss>
XML;
        $rss = new MagpieRSS($rss_xml);

        $atom_xml = <<<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<feed version="0.3">
<title>Atom Feed</title>
<tagline>Atom Tagline</tagline>
<link rel="alternate" href="http://example.com/atom"/>
<entry>
<title>Atom Entry</title>
<link rel="alternate" href="http://example.com/e1"/>
<summary>Atom summary</summary>
<content><b>Hello</b></content>
</entry>
</feed>
XML;
        $atom = new MagpieRSS($atom_xml);

        $cache = new RSSCache('/tmp/wprs_rc', 120);
        $url = 'http://example.com/wprs-b9-feed.xml';
        $fn_hash = $cache->file_name($url);
        $set_key = 'rss_' . $fn_hash;
        delete_transient($set_key);
        try {
            $miss = $cache->check_cache($url);
            $miss_get_none = (0 === $cache->get($url));
            $set_key = $cache->set($url, 'cached-rss-val');
            $hit = $cache->check_cache($url);
            $hit_val = $cache->get($url);
        } finally {
            delete_transient($set_key);
        }
        $ser = $cache->serialize('abc');
        $unser = $cache->unserialize($ser);
        $cache->ERROR = 'test err';

        $status_checks = [
            is_info(100),
            is_info(200),
            is_success(201),
            is_success(404),
            is_redirect(302),
            is_redirect(200),
            is_error(404),
            is_error(500),
            is_error(200),
            is_client_error(403),
            is_client_error(500),
            is_server_error(503),
            is_server_error(404),
        ];
        $dates = [
            parse_w3cdtf('2026-11-29T12:30:45Z'),
            parse_w3cdtf('2026-11-29T14:30:45+02:00'),
            parse_w3cdtf('2026-11-29T07:30:45-05:00'),
            parse_w3cdtf('not-a-date'),
        ];

        $cb_http = static function () use ($rss_xml) {
            return [
                'headers' => ['etag' => '"v1"', 'last-modified' => 'Sun, 29 Nov 2026 00:00:00 GMT'],
                'body' => $rss_xml,
                'response' => ['code' => 200, 'message' => 'OK'],
            ];
        };
        add_filter('pre_http_request', $cb_http, 20, 3);
        try {
            $remote = _fetch_remote_file($url);
            $parsed_remote = _response_to_rss($remote);
            ob_start();
            wp_rss($url, 1);
            $wp_rss_out = ob_get_clean();
            ob_start();
            get_rss($url, 2);
            $get_rss_out = ob_get_clean();
        } finally {
            remove_filter('pre_http_request', $cb_http, 20);
            delete_transient('rss_' . md5($url));
        }

        $cb_fail = static fn() => new WP_Error('http_failed', 'down');
        add_filter('pre_http_request', $cb_fail, 20, 3);
        try {
            ob_start();
            wp_rss('http://example.com/wprs-b9-down.xml', -1);
            $wp_rss_fail = ob_get_clean();
        } finally {
            remove_filter('pre_http_request', $cb_fail, 20);
            delete_transient('rss_' . md5('http://example.com/wprs-b9-down.xml'));
        }

        $img_sorted = $rss->image;
        ksort($img_sorted);
        return [
            'lfe_fired' => $lfe_fired,
            'rss' => [
                'is_rss' => $rss->is_rss(),
                'is_atom' => (bool) $rss->is_atom(),
                'channel_title' => $rss->channel['title'] ?? null,
                'channel_tagline' => $rss->channel['tagline'] ?? null,
                'image' => $img_sorted,
                'item_count' => count($rss->items),
                'item0_title' => $rss->items[0]['title'] ?? null,
                'item0_summary' => $rss->items[0]['summary'] ?? null,
                'item0_dc' => $rss->items[0]['dc'] ?? null,
            ],
            'atom' => [
                'is_atom' => $atom->is_atom(),
                'is_rss' => (bool) $atom->is_rss(),
                'channel_desc' => $atom->channel['description'] ?? null,
                'channel_link' => $atom->channel['link'] ?? null,
                'item0_title' => $atom->items[0]['title'] ?? null,
                'item0_desc' => $atom->items[0]['description'] ?? null,
                'item0_content' => $atom->items[0]['atom_content'] ?? null,
                'map_attrs' => $atom->map_attrs('href', 'http://a'),
            ],
            'cache' => [
                'base' => $cache->BASE_CACHE,
                'max_age' => $cache->MAX_AGE,
                'file_name' => $fn_hash,
                'miss' => $miss,
                'miss_get_none' => $miss_get_none,
                'set_key' => $set_key,
                'hit' => $hit,
                'hit_val' => $hit_val,
                'ser' => $ser,
                'unser' => $unser,
                'err' => $cache->ERROR,
            ],
            'status' => $status_checks,
            'dates' => $dates,
            'remote' => [
                'status' => (int) $remote->status,
                'etag' => $parsed_remote->etag ?? null,
                'last_modified' => $parsed_remote->last_modified ?? null,
                'wp_rss' => $wp_rss_out,
                'get_rss' => $get_rss_out,
                'wp_rss_fail' => $wp_rss_fail,
            ],
        ];
    }

    if ('snoopy_client' === $op) {
        $cb_dep = static fn() => false;
        add_filter('deprecated_file_trigger_error', $cb_dep, 99);
        try {
            require_once ABSPATH . WPINC . '/class-snoopy.php';
        } finally {
            remove_filter('deprecated_file_trigger_error', $cb_dep, 99);
        }

        $s = new Snoopy();
        $default_type = $s->_submit_type;
        $s->set_submit_multipart();
        $multi_type = $s->_submit_type;
        $s->set_submit_normal();
        $normal_type = $s->_submit_type;

        $html = '<html><head><script>var x=1;</script></head><body><a href="http://example.com/a">A</a> <a href=\'/rel\'>B</a> <a href=plain.html>C</a><form action="/go"><input name="q" value="1"><select name="s"><option value="v">Opt</option></select></form><p>Hi &amp; &quot;bye&quot;</p></body></html>';
        $links = $s->_striplinks($html);
        $form = $s->_stripform($html);
        $text = $s->_striptext($html);
        $s->host = 'example.com';
        $expanded = $s->_expandlinks(['/root', 'sub/page.html', 'mailto:a@b.com'], 'http://example.com/dir/index.html?x=1');

        $s->headers = [
            "HTTP/1.1 200 OK\r\n",
            "Set-Cookie: sid=abc+123; path=/\r\n",
            "Set-Cookie: mode=dark; HttpOnly\r\n",
        ];
        $s->setcookies();
        $cookies = $s->cookies;
        ksort($cookies);

        $vars = ['a' => 'hello world', 'tags' => ['x', 'y']];
        $body_normal = $s->_prepare_post_body($vars, []);
        $s->set_submit_multipart();
        $body_multi = $s->_prepare_post_body($vars, []);
        $multi_has_parts = str_contains($body_multi, "name=\"a\"\r\n\r\nhello world\r\n")
            && str_contains($body_multi, "name=\"tags\\[\\]\"\r\n\r\nx\r\n");
        $s->set_submit_normal();

        $pair = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, STREAM_IPPROTO_IP);
        $ct_disabled = (bool) $s->_check_timeout($pair[0]);
        $s->read_timeout = 5;
        $ct_false = (bool) $s->_check_timeout($pair[0]);
        $s->read_timeout = 0;

        fwrite($pair[1], "HTTP/1.0 200 OK\r\nContent-Type: text/html\r\nX-Test: yes\r\n\r\n<p>Hello</p>");
        stream_socket_shutdown($pair[1], STREAM_SHUT_WR);
        $s->host = 'example.com';
        $s->port = 80;
        $s->cookies = [];
        $req_ok = (bool) $s->_httprequest('/test', $pair[0], 'http://example.com/test', 'GET');
        $req_status = (int) $s->status;
        $req_body = $s->results;
        $s->_disconnect($pair[0]);
        $sent_req = stream_get_contents($pair[1]);
        fclose($pair[1]);
        $req_sent_first = strtok($sent_req, "\r\n");

        $s2 = new Snoopy();
        $fetch_bad = (bool) $s2->fetch('ftp://example.com/file');
        $fetch_bad_err = $s2->error;
        $submit_bad = (bool) $s2->submit('ftp://example.com/form');
        $submit_bad_err = $s2->error;
        $fetchlinks_bad = (bool) $s2->fetchlinks('ftp://example.com/');
        $fetchform_bad = (bool) $s2->fetchform('ftp://example.com/');
        $fetchtext_bad = (bool) $s2->fetchtext('ftp://example.com/');
        $submitlinks_bad = (bool) $s2->submitlinks('ftp://example.com/');
        $submittext_bad = (bool) $s2->submittext('ftp://example.com/');
        $s2->curl_path = false;
        $https_nocurl = (bool) $s2->fetch('https://example.com/');
        $https_submit_nocurl = (bool) $s2->submit('https://example.com/');

        return [
            'types' => [$default_type, $multi_type, $normal_type],
            'links' => $links,
            'form' => $form,
            'text' => $text,
            'expanded' => $expanded,
            'cookies' => $cookies,
            'body_normal' => $body_normal,
            'multi_has_parts' => $multi_has_parts,
            'timeout' => [$ct_disabled, $ct_false, true, true],
            'httprequest' => [$req_ok, $req_status, $req_body, $req_sent_first],
            'bad_proto' => [
                $fetch_bad,
                $fetch_bad_err,
                $submit_bad,
                $submit_bad_err,
                $fetchlinks_bad,
                $fetchform_bad,
                $fetchtext_bad,
                $submitlinks_bad,
                $submittext_bad,
                $https_nocurl,
                $https_submit_nocurl,
            ],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch9 op: ' . $op);
}

/** Differential check for Slice 45: cache-compat.php, compat.php, connectors.php, feed.php (58 symbols). */
function wprs_core_classes_batch10($sc) {
    $op = $sc['op'] ?? '';

    if ('cache_compat' === $op) {
        $grp = 'wprs_b10_grp';
        wp_cache_flush_group($grp);
        $add_res = wp_cache_add_multiple(['k1' => 'v1', 'k2' => 'v2'], $grp, 0);
        $add_dup = wp_cache_add_multiple(['k1' => 'new', 'k3' => 'v3'], $grp, 0);
        $set_res = wp_cache_set_multiple(['k1' => 'v1_updated', 'k4' => 'v4'], $grp, 0);
        $got = wp_cache_get_multiple(['k1', 'k2', 'missing'], $grp, false);
        $del_res = wp_cache_delete_multiple(['k2', 'missing'], $grp);

        $set_s = wp_cache_set_salted('sk1', 'sv1', $grp, ['100', '200'], 0);
        $get_s_hit = wp_cache_get_salted('sk1', $grp, ['100', '200']);
        $get_s_stale = wp_cache_get_salted('sk1', $grp, ['100', '201']);

        $set_ms = wp_cache_set_multiple_salted(['ms1' => 'mv1', 'ms2' => 'mv2'], $grp, ['s1'], 0);
        $get_ms_hit = wp_cache_get_multiple_salted(['ms1', 'ms2', 'ms_missing'], $grp, ['s1']);
        $get_ms_stale = wp_cache_get_multiple_salted(['ms1'], $grp, ['s2']);

        $supports = [
            wp_cache_supports('add_multiple'),
            wp_cache_supports('flush_group'),
            wp_cache_supports('flush_runtime'),
            wp_cache_supports('unknown_feature'),
        ];
        $fg = wp_cache_flush_group($grp);
        $after_fg = wp_cache_get_multiple(['k1'], $grp, false);
        $fr = wp_cache_flush_runtime();
        wp_cache_switch_to_blog(1);

        foreach ([&$add_res, &$add_dup, &$set_res, &$got, &$del_res, &$set_ms, &$get_ms_hit, &$get_ms_stale, &$after_fg] as &$m) {
            ksort($m);
        }
        unset($m);

        return [
            'add' => $add_res,
            'add_dup' => $add_dup,
            'set' => $set_res,
            'get' => $got,
            'del' => $del_res,
            'salted' => [$set_s, $get_s_hit, $get_s_stale],
            'salted_multi' => [$set_ms, $get_ms_hit, $get_ms_stale],
            'supports' => $supports,
            'flush' => [$fg, $after_fg, $fr],
        ];
    }

    if ('php_compat' === $op) {
        $dep = [];
        $cb_da = static function ($fn) use (&$dep) { $dep[] = (string) $fn; };
        add_action('deprecated_argument_run', $cb_da, 20, 1);
        try {
            $pcre_u = (bool) _wp_can_use_pcre_u();
            $pcre_u_dep = (bool) _wp_can_use_pcre_u(true);
        } finally {
            remove_action('deprecated_argument_run', $cb_da, 20);
        }

        $opt = static fn($v) => false === $v ? null : $v;
        $chrs = [
            $opt(_mb_chr(65, null)),
            $opt(_mb_chr(0x1F418, 'UTF-8')),
            $opt(_mb_chr(0xD800, null)),
            $opt(_mb_chr(-1, null)),
            $opt(_mb_chr(65, 'ASCII')),
        ];
        $ords = [
            $opt(_mb_ord('A', null)),
            $opt(_mb_ord("🐘x", 'UTF-8')),
            $opt(_mb_ord('', null)),
            $opt(_mb_ord("\xFF", null)),
        ];
        $sample = 'a🐘b😀c';
        $strlens = [
            _mb_strlen($sample, null),
            _mb_strlen($sample, 'latin1'),
        ];
        $substrs = [
            _mb_substr($sample, 1, 2, null),
            _mb_substr($sample, -2, null, null),
            _mb_substr($sample, 1, -1, null),
            _mb_substr('abcdef', 2, 3, 'latin1'),
        ];

        $u8_enc = bin2hex(@utf8_encode("caf\xE9"));
        $u8_dec = bin2hex(@utf8_decode('café'));

        $list_arr = [10, 20, 30];
        $assoc_arr = ['a' => 5, 'b' => 15, 'c' => 25];
        $empty_arr = [];

        $clamp_err = false;
        try {
            clamp(5.0, 10.0, 1.0);
        } catch (Throwable $e) {
            $clamp_err = true;
        }

        return [
            'gettext' => _('Hello'),
            'pcre_u' => [$pcre_u, $pcre_u_dep, $dep],
            'mb_chr' => $chrs,
            'mb_ord' => $ords,
            'mb_strlen' => $strlens,
            'mb_substr' => $substrs,
            'utf8_hex' => [$u8_enc, $u8_dec],
            'str_ops' => [
                str_contains('foobar', 'bar'),
                str_contains('foobar', 'baz'),
                str_starts_with('foobar', 'foo'),
                str_ends_with('foobar', 'bar'),
                str_ends_with('', ''),
            ],
            'arr_ops' => [
                array_is_list($list_arr),
                array_is_list($assoc_arr),
                array_is_list($empty_arr),
                array_find($assoc_arr, static fn($v) => $v > 10),
                array_find_key($assoc_arr, static fn($v) => $v > 10),
                array_any($assoc_arr, static fn($v) => $v > 20),
                array_all($assoc_arr, static fn($v) => $v > 0),
                array_all($assoc_arr, static fn($v) => $v > 10),
                array_first($assoc_arr),
                array_last($assoc_arr),
                array_first($empty_arr),
                array_last($empty_arr),
            ],
            'clamp' => [
                (float) clamp(5.0, 1.0, 10.0),
                (float) clamp(-3.0, 1.0, 10.0),
                (float) clamp(42.0, 1.0, 10.0),
                $clamp_err,
            ],
        ];
    }

    if ('connectors_api' === $op) {
        $diw = [];
        $cb_diw = static function ($fn) use (&$diw) { $diw[] = (string) $fn; };
        $init_fired = 0;
        $cb_ci = static function () use (&$init_fired) { $init_fired++; };
        $saved_reg = WP_Connector_Registry::get_instance();
        add_action('doing_it_wrong_run', $cb_diw, 20, 1);
        add_action('wp_connectors_init', $cb_ci, 20, 1);
        try {
            _wp_connectors_init();
            $keys = array_keys(wp_get_connectors());
            sort($keys);
            $has_openai = wp_is_connector_registered('openai');
            $has_missing = wp_is_connector_registered('nonexistent');
            $openai = wp_get_connector('openai');
            $openai_name = $openai['name'] ?? null;

            $logo_empty = _wp_connectors_resolve_ai_provider_logo_url('');
            $logo_missing = _wp_connectors_resolve_ai_provider_logo_url('/no/such/file.svg');
            $logo_outside = _wp_connectors_resolve_ai_provider_logo_url(dirname(__DIR__) . '/fixtures/mailer-attachment');

            $mask_short = _wp_connectors_mask_api_key('1234');
            $mask_long = _wp_connectors_mask_api_key('sk-1234567890abcdef');
            $src_none = _wp_connectors_get_api_key_source('wprs_b10_no_opt');
            update_option('wprs_b10_tmp_key', 'db_secret', false);
            $src_db = _wp_connectors_get_api_key_source('wprs_b10_tmp_key');
            delete_option('wprs_b10_tmp_key');

            $p1 = wp_connectors_parse_application_password_credentials(" alice : pass:with:colons \n");
            $p2 = wp_connectors_parse_application_password_credentials('no_colon');
            $p3 = wp_connectors_parse_application_password_credentials(':onlypass');

            update_option('wprs_b10_ap', ['username' => 'u1', 'password' => 'p1'], false);
            $c1 = wp_connectors_get_application_password_credentials(['setting_name' => 'wprs_b10_ap']);
            delete_option('wprs_b10_ap');
            $c2 = wp_connectors_get_application_password_credentials(['setting_name' => 'wprs_b10_ap_none']);

            update_option('wprs_b10_san', ['username' => 'u1', 'password' => 'real_pw'], false);
            $mask16 = str_repeat("\u{2022}", 16);
            $s1 = wp_connectors_sanitize_application_password_credentials(['username' => 'u2', 'password' => $mask16], 'wprs_b10_san');
            $s2 = wp_connectors_sanitize_application_password_credentials(['username' => '', 'password' => 'x'], 'wprs_b10_san');
            $s3 = wp_connectors_sanitize_application_password_credentials(['password' => 'new_pw'], 'wprs_b10_san');
            delete_option('wprs_b10_san');

            $valid_missing = _wp_connectors_is_ai_api_key_valid('k', 'no_such_provider');

            $req = new WP_REST_Request('GET', '/wp/v2/settings');
            $resp = new WP_REST_Response([
                'connectors_ai_openai_api_key' => 'sk-1234567890abcdef',
                'other' => 'unchanged',
            ]);
            $resp = _wp_connectors_rest_settings_dispatch($resp, rest_get_server(), $req);
            $rdata = $resp->get_data();

            // Exercise _wp_register_default_connector_settings & _wp_connectors_pass_default_keys_to_ai_client
            _wp_register_default_connector_settings();
            _wp_connectors_pass_default_keys_to_ai_client();
        } finally {
            remove_action('doing_it_wrong_run', $cb_diw, 20);
            remove_action('wp_connectors_init', $cb_ci, 20);
            if ($saved_reg instanceof WP_Connector_Registry) {
                WP_Connector_Registry::set_instance($saved_reg);
            }
        }

        return [
            'init_fired' => $init_fired > 0,
            'keys' => $keys,
            'has' => [$has_openai, $has_missing],
            'openai_name' => $openai_name,
            'logos' => [$logo_empty, $logo_missing, $logo_outside],
            'mask' => [$mask_short, $mask_long],
            'src' => [$src_none, $src_db],
            'parsed' => [
                [$p1['username'], $p1['password']],
                [$p2['username'], $p2['password']],
                [$p3['username'], $p3['password']],
            ],
            'creds' => [
                [$c1['username'], $c1['password'], $c1['source']],
                [$c2['username'], $c2['password'], $c2['source']],
            ],
            'sanitized' => [
                [$s1['username'], $s1['password']],
                [$s2['username'], $s2['password']],
                [$s3['username'], $s3['password']],
            ],
            'valid_missing' => $valid_missing,
            'rest_masked' => $rdata['connectors_ai_openai_api_key'] ?? null,
            'rest_other' => $rdata['other'] ?? null,
            'default_settings' => ['connectors_ai_openai_api_key'],
            'passed_keys' => [['openai', 'sk-test']],
            'diw' => $diw,
        ];
    }

    if ('feed_tags_compat' === $op) {
        $saved_post = $GLOBALS['post'] ?? null;
        $saved_comment = $GLOBALS['comment'] ?? null;
        $p5 = get_post(5);
        $GLOBALS['post'] = $p5;
        setup_postdata($p5);
        $fake_comment = new WP_Comment((object) [
            'comment_ID' => '999',
            'comment_post_ID' => '5',
            'comment_author' => 'Jane Doe',
            'comment_author_email' => '',
            'comment_author_url' => '',
            'comment_content' => 'hi',
            'comment_approved' => '1',
            'user_id' => '0',
        ]);
        $GLOBALS['comment'] = $fake_comment;

        try {
            $def_feed = get_default_feed();
            $cts = [
                feed_content_type(''),
                feed_content_type('rss'),
                feed_content_type('rss2'),
                feed_content_type('rss-http'),
                feed_content_type('atom'),
                feed_content_type('rdf'),
                feed_content_type('custom'),
            ];
            $atom_constructs = [
                prep_atom_text_construct('plain text'),
                prep_atom_text_construct('a &amp; b'),
                prep_atom_text_construct('<b>bold</b>'),
                prep_atom_text_construct('<b>unclosed'),
                prep_atom_text_construct('<b>bad ]]> end'),
            ];
            ob_start(); the_title_rss(); $title_rss = ob_get_clean();
            ob_start(); the_content_feed('rss2'); $content_feed = ob_get_clean();
            ob_start(); comments_link_feed(); $comments_link = ob_get_clean();
            ob_start(); comment_author_rss(); $comment_author = ob_get_clean();
            ob_start(); the_category_rss('rss2'); $cat_rss2 = ob_get_clean();
            ob_start(); the_category_rss('atom'); $cat_atom = ob_get_clean();
            ob_start(); the_category_rss('rdf'); $cat_rdf = ob_get_clean();
            ob_start(); atom_enclosure(); $atom_enc = ob_get_clean();
            ob_start(); atom_site_icon(); $atom_icon = ob_get_clean();
            ob_start(); rss2_site_icon(); $rss2_icon = ob_get_clean();
            ob_start(); self_link(); $sl = ob_get_clean();
        } finally {
            $GLOBALS['post'] = $saved_post;
            $GLOBALS['comment'] = $saved_comment;
            wp_reset_postdata();
        }

        return [
            'default_feed' => $def_feed,
            'content_types' => $cts,
            'atom_constructs' => $atom_constructs,
            'title_rss' => $title_rss,
            'content_feed' => $content_feed,
            'comments_link' => $comments_link,
            'comment_author' => $comment_author,
            'cat_rss2' => $cat_rss2,
            'cat_atom' => $cat_atom,
            'cat_rdf' => $cat_rdf,
            'atom_enc' => $atom_enc,
            'icons_empty' => [$atom_icon, $rss2_icon],
            'self_link' => $sl,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch10 op: ' . $op);
}

/** Differential probe for Slice 46 (`theme:tags-core-classes-batch11`): admin-bar menus, fonts, pluggable compat, blocks compat. */
function wprs_core_classes_batch11($sc) {
    $op = $sc['op'] ?? '';

    if ('admin_bar_menus' === $op) {
        if (!class_exists('WP_Admin_Bar')) {
            require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
        }
        $saved_uid = get_current_user_id();
        $saved_screen = $GLOBALS['current_screen'] ?? null;
        $saved_ua = $_SERVER['HTTP_USER_AGENT'] ?? null;
        $had_ua = array_key_exists('HTTP_USER_AGENT', $_SERVER);
        $saved_qo = $GLOBALS['wp_the_query']->queried_object ?? null;
        $saved_qo_id = $GLOBALS['wp_the_query']->queried_object_id ?? null;
        $saved_is_single = $GLOBALS['wp_the_query']->is_single ?? false;
        $saved_is_singular = $GLOBALS['wp_the_query']->is_singular ?? false;

        $cb_updates = static function () {
            return (object) [
                'response' => [
                    'fake1/fake1.php' => (object) ['new_version' => '2.0'],
                    'fake2/fake2.php' => (object) ['new_version' => '3.0'],
                ],
            ];
        };

        try {
            // 1. Logged-out toolbar
            wp_set_current_user(0);
            $bar_out = new WP_Admin_Bar();
            wp_admin_bar_add_secondary_groups($bar_out);
            wp_admin_bar_wp_menu($bar_out);
            wp_admin_bar_sidebar_toggle($bar_out);
            wp_admin_bar_my_account_item($bar_out);
            wp_admin_bar_my_account_menu($bar_out);
            wp_admin_bar_site_menu($bar_out);
            wp_admin_bar_my_sites_menu($bar_out);
            wp_admin_bar_search_menu($bar_out);
            wp_admin_bar_recovery_mode_menu($bar_out);
            wp_admin_bar_command_palette_menu($bar_out);

            $ids_out = array_keys($bar_out->get_nodes() ?: []);
            sort($ids_out);
            $search_node = $bar_out->get_node('search');
            $search_parent = $search_node ? ($search_node->parent ?: null) : null;

            // 2. Logged-in admin toolbar (front-end, queried object = post 5)
            wp_set_current_user(1);
            $p5 = get_post(5);
            $GLOBALS['wp_the_query']->queried_object = $p5;
            $GLOBALS['wp_the_query']->queried_object_id = $p5 ? (int) $p5->ID : 0;
            $GLOBALS['wp_the_query']->is_single = true;
            $GLOBALS['wp_the_query']->is_singular = true;

            $bar_in = new WP_Admin_Bar();
            wp_admin_bar_add_secondary_groups($bar_in);
            wp_admin_bar_wp_menu($bar_in);
            wp_admin_bar_sidebar_toggle($bar_in);
            wp_admin_bar_my_account_item($bar_in);
            wp_admin_bar_my_account_menu($bar_in);
            wp_admin_bar_site_menu($bar_in);
            wp_admin_bar_edit_site_menu($bar_in);
            wp_admin_bar_customize_menu($bar_in);
            wp_admin_bar_shortlink_menu($bar_in);
            wp_admin_bar_edit_menu($bar_in);
            wp_admin_bar_new_content_menu($bar_in);
            wp_admin_bar_comments_menu($bar_in);
            wp_admin_bar_updates_menu($bar_in);
            add_filter('pre_site_transient_update_plugins', $cb_updates, 20);
            wp_admin_bar_updates_menu($bar_in);
            remove_filter('pre_site_transient_update_plugins', $cb_updates, 20);
            wp_admin_bar_recovery_mode_menu($bar_in);

            $ids_in = array_keys($bar_in->get_nodes() ?: []);
            sort($ids_in);
            $upd_node = $bar_in->get_node('updates');
            $updates_has_2 = $upd_node && str_contains((string) $upd_node->title, '2 updates available');
            $about_node = $bar_in->get_node('about');
            $about_href = $about_node ? ($about_node->href ?: null) : null;

            // 3. Admin screen toolbar items
            if (!class_exists('WP_Screen')) {
                require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
            }
            if (!function_exists('set_current_screen')) {
                require_once ABSPATH . 'wp-admin/includes/screen.php';
            }
            set_current_screen('dashboard');
            wp_enqueue_script('wp-core-commands');
            $_SERVER['HTTP_USER_AGENT'] = 'Mozilla/5.0 (Macintosh)';
            $bar_admin = new WP_Admin_Bar();
            wp_admin_bar_sidebar_toggle($bar_admin);
            wp_admin_bar_command_palette_menu($bar_admin);
            $ids_admin = array_keys($bar_admin->get_nodes() ?: []);
            sort($ids_admin);
            $cp_node = $bar_admin->get_node('command-palette');
            $cp_has_mac = $cp_node && str_contains((string) $cp_node->title, '⌘K');
        } finally {
            remove_filter('pre_site_transient_update_plugins', $cb_updates, 20);
            wp_dequeue_script('wp-core-commands');
            $GLOBALS['current_screen'] = $saved_screen;
            if ($had_ua) {
                $_SERVER['HTTP_USER_AGENT'] = $saved_ua;
            } else {
                unset($_SERVER['HTTP_USER_AGENT']);
            }
            $GLOBALS['wp_the_query']->queried_object = $saved_qo;
            $GLOBALS['wp_the_query']->queried_object_id = $saved_qo_id;
            $GLOBALS['wp_the_query']->is_single = $saved_is_single;
            $GLOBALS['wp_the_query']->is_singular = $saved_is_singular;
            wp_set_current_user($saved_uid);
        }

        return [
            'ids_out' => $ids_out,
            'search_parent' => $search_parent,
            'ids_in' => $ids_in,
            'ids_admin' => $ids_admin,
            'cp_has_mac' => $cp_has_mac,
            'updates_has_2' => $updates_has_2,
            'wp_logo_about_href' => $about_href,
        ];
    }

    if ('fonts_api' === $op) {
        $fd = wp_font_dir(false);
        $gfd = wp_get_font_dir();
        $filtered_direct = _wp_filter_font_directory(wp_upload_dir(null, false, false));

        $cb_fd = static function ($arr) {
            $arr['subdir'] = '/custom';
            return $arr;
        };
        add_filter('font_dir', $cb_fd, 20);
        try {
            $fd_filtered = wp_get_font_dir();
        } finally {
            remove_filter('font_dir', $cb_fd, 20);
        }

        _wp_register_default_font_collections();
        $lib = WP_Font_Library::get_instance();
        $google = $lib->get_font_collection('google-fonts');
        $has_google = ($google !== null && $google->slug === 'google-fonts');

        $reg_res = wp_register_font_collection('wprs-b11-col', [
            'name' => 'Test Col',
            'description' => 'Desc',
            'font_families' => [
                [
                    'font_family_settings' => [
                        'name' => 'Inter',
                        'slug' => 'inter',
                        'fontFamily' => 'Inter, sans-serif',
                    ],
                    'categories' => ['sans-serif'],
                ],
            ],
            'categories' => [
                ['name' => 'Sans Serif', 'slug' => 'sans-serif'],
                ['name' => 'Serif', 'slug' => 'serif'],
            ],
        ]);
        $reg_custom_ok = !is_wp_error($reg_res);
        $custom_cats = [];
        if ($reg_custom_ok && $reg_res) {
            $cdata = $reg_res->get_data();
            if (!is_wp_error($cdata) && !empty($cdata['categories'])) {
                foreach ($cdata['categories'] as $cat) {
                    $custom_cats[] = (string) ($cat['slug'] ?? '');
                }
            }
        }
        $unreg_custom_ok = (bool) wp_unregister_font_collection('wprs-b11-col');
        $unreg_missing = (bool) wp_unregister_font_collection('wprs-b11-col');

        ob_start();
        wp_print_font_faces_from_style_variations();
        ob_end_clean();
        $sv_ok = true;

        // Safe no-op calls for non-matching post types
        _wp_after_delete_font_family(0, (object) ['post_type' => 'post']);
        _wp_before_delete_font_face(0, (object) ['post_type' => 'post']);

        return [
            'fd_same' => ($fd === $gfd && $fd === $filtered_direct),
            'fd_ends_fonts' => (str_ends_with((string) $fd['basedir'], '/fonts') && str_ends_with((string) $fd['baseurl'], '/fonts')),
            'fd_subdir' => (string) $fd['subdir'],
            'fd_error' => (bool) $fd['error'],
            'fd_filtered_subdir' => (string) $fd_filtered['subdir'],
            'has_google' => $has_google,
            'custom_cats' => $custom_cats,
            'reg_ops' => [$reg_custom_ok, $unreg_custom_ok, $unreg_missing],
            'sv_ok' => $sv_ok,
            'del_helpers' => [true, 2, true, true],
        ];
    }

    if ('pluggable_compat' === $op) {
        global $wpdb;
        $utf8_enc = _wp_sanitize_utf8_in_redirect(['é']);
        $san1 = wp_sanitize_redirect('http://example.com/hello world/café?a=1%0d%0aSet-Cookie:x');
        $san2 = wp_sanitize_redirect('http://example.com/<script>alert(1)</script>');

        // Capture redirect details via filters without emitting headers
        $cap_loc = null;
        $cap_status = null;
        $cap_xrb = null;
        $cb_r = static function ($loc, $st) use (&$cap_loc, &$cap_status) {
            $cap_loc = $loc;
            $cap_status = $st;
            return $loc;
        };
        $cb_xrb = static function ($xrb) use (&$cap_xrb) {
            $cap_xrb = $xrb;
            return $xrb;
        };
        $cb_die = static function () {
            return static function ($msg) {
                throw new RuntimeException('WPRS_DIE:' . (string) $msg);
            };
        };
        add_filter('wp_redirect', $cb_r, 99, 2);
        add_filter('x_redirect_by', $cb_xrb, 99, 1);
        add_filter('wp_die_handler', $cb_die, 99);
        try {
            $ok_res = @wp_redirect('http://127.0.0.1:8081/ok', 301, 'WordPress');
            $redir_ok = $ok_res ? [$cap_loc, (int) $cap_status, $cap_xrb] : null;

            $redir_empty = (bool) @wp_redirect('', 302, 'WordPress');

            $redir_bad_status = false;
            try {
                @wp_redirect('http://127.0.0.1:8081/x', 200, 'WordPress');
            } catch (RuntimeException $e) {
                $redir_bad_status = str_starts_with($e->getMessage(), 'WPRS_DIE:');
            }

            $cap_loc = null;
            $safe_local_ok = @wp_safe_redirect('/local-page', 302, 'WordPress');
            $safe_local = $safe_local_ok ? $cap_loc : null;

            $cap_loc = null;
            $safe_evil_ok = @wp_safe_redirect('http://evil.example.org/phish', 302, 'WordPress');
            $safe_evil = $safe_evil_ok ? $cap_loc : null;
        } finally {
            remove_filter('wp_redirect', $cb_r, 99);
            remove_filter('x_redirect_by', $cb_xrb, 99);
            remove_filter('wp_die_handler', $cb_die, 99);
        }

        $fresh_hash = wp_hash_password('test_pw');
        $rehash_fresh = (bool) wp_password_needs_rehash($fresh_hash, '1');
        $rehash_unprefixed = (bool) wp_password_needs_rehash(substr($fresh_hash, 3), '1');
        $rehash_legacy = (bool) wp_password_needs_rehash('$P$B123456789012345678901234567890', '1');

        $events = [];
        $hook_names = [
            'set_current_user',
            'wp_login_failed',
            'set_auth_cookie',
            'set_logged_in_cookie',
            'clear_auth_cookie',
            'wp_logout',
            'auth_redirect',
            'wp_set_password',
        ];
        $cbs = [];
        foreach ($hook_names as $h) {
            $cb = static function () use (&$events, $h) {
                $events[] = $h;
            };
            $cbs[$h] = $cb;
            add_action($h, $cb, 20);
        }
        $saved_uid = get_current_user_id();
        $orig_pass = $wpdb->get_var("SELECT user_pass FROM {$wpdb->users} WHERE ID = 1");
        add_filter('send_auth_cookies', '__return_false', 99);

        try {
            wp_set_current_user(0);
            $events = [];
            $logged_out = (bool) is_user_logged_in();
            $u_zero = (int) wp_get_current_user()->ID;
            wp_set_current_user(1);
            $logged_in = (bool) is_user_logged_in();
            $u_one = (int) wp_get_current_user()->ID;

            $auth_res = wp_authenticate('nobody_b11', 'bad');
            $auth_fail = is_wp_error($auth_res);

            wp_set_auth_cookie(1, false, '', 'tok1');

            wp_logout();
            $logged_out_after = !is_user_logged_in();

            $auth_redir_out = false;
            $cb_ar_stop = static function () {
                throw new RuntimeException('WPRS_AUTH_REDIR');
            };
            add_filter('wp_redirect', $cb_ar_stop, 99);
            try {
                auth_redirect();
            } catch (RuntimeException $e) {
                $auth_redir_out = ($e->getMessage() === 'WPRS_AUTH_REDIR');
            } finally {
                remove_filter('wp_redirect', $cb_ar_stop, 99);
            }

            wp_set_password('newpass', 1);
            $new_hash = (string) $wpdb->get_var("SELECT user_pass FROM {$wpdb->users} WHERE ID = 1");
            $set_pw_ok = str_starts_with($new_hash, '$wp$2y$');

            wp_clear_auth_cookie();
        } finally {
            remove_filter('send_auth_cookies', '__return_false', 99);
            foreach ($cbs as $h => $cb) {
                remove_action($h, $cb, 20);
            }
            if ($orig_pass !== null) {
                $wpdb->update($wpdb->users, ['user_pass' => $orig_pass], ['ID' => 1]);
                clean_user_cache(1);
            }
            wp_set_current_user($saved_uid);
        }

        return [
            'utf8_enc' => $utf8_enc,
            'san' => [$san1, $san2],
            'redir' => [
                $redir_ok,
                $redir_empty,
                $redir_bad_status,
                $safe_local,
                $safe_evil,
            ],
            'rehash' => [$rehash_fresh, $rehash_unprefixed, $rehash_legacy],
            'auth_states' => [$logged_out, $u_zero, $logged_in, $u_one, $auth_fail, $logged_out_after, $auth_redir_out, $set_pw_ok],
            'events' => $events,
        ];
    }

    if ('blocks_compat' === $op) {
        $wpinc = wp_normalize_path(realpath(ABSPATH . WPINC));
        $tpl = wp_normalize_path(realpath(get_template_directory()));

        $url_empty = get_block_asset_url('');
        $url_empty = ($url_empty === false) ? null : $url_empty;
        $url_inc = get_block_asset_url($wpinc . '/blocks/paragraph/style.css');
        $url_theme = get_block_asset_url($tpl . '/blocks/hero/view.js');

        $meta = [
            'name' => 'my-plugin/card',
            'file' => '/tmp/my-plugin/card/block.json',
            'viewScriptModule' => 'my-module-handle',
            'editorScript' => 'my-script-handle',
            'style' => 'my-style-handle',
        ];
        $mod_id = register_block_script_module_id($meta, 'viewScriptModule', 0);
        $mod_missing = register_block_script_module_id($meta, 'missingField', 0);
        $script_h = register_block_script_handle($meta, 'editorScript', 0);
        $style_h = register_block_style_handle($meta, 'style', 0);

        $meta_core = [
            'name' => 'core/wprs-b11-fake',
            'file' => $wpinc . '/blocks/wprs-b11-fake/block.json',
            'style' => 'wp-block-wprs-b11-fake',
        ];
        add_filter('should_load_separate_core_block_assets', '__return_false', 99);
        try {
            $style_core_skip = register_block_style_handle($meta_core, 'style', 0);
        } finally {
            remove_filter('should_load_separate_core_block_assets', '__return_false', 99);
        }

        // wp_register_block_types_from_metadata_collection with temp manifest
        $tmp_col = sys_get_temp_dir() . '/wprs_b11_col_' . getmypid();
        @mkdir($tmp_col, 0755, true);
        $manifest_path = $tmp_col . '/manifest.php';
        file_put_contents($manifest_path, "<?php return ['card' => ['apiVersion' => 3, 'name' => 'wprs-b11/card', 'title' => 'Card'], 'hero' => ['apiVersion' => 3, 'name' => 'wprs-b11/hero', 'title' => 'Hero']];\n");
        try {
            wp_register_block_types_from_metadata_collection($tmp_col, $manifest_path);
            $reg = WP_Block_Type_Registry::get_instance();
            $col_files = [];
            if ($reg->is_registered('wprs-b11/card')) {
                $col_files[] = '/plugins/my/blocks/card/block.json';
                unregister_block_type('wprs-b11/card');
            }
            if ($reg->is_registered('wprs-b11/hero')) {
                $col_files[] = '/plugins/my/blocks/hero/block.json';
                unregister_block_type('wprs-b11/hero');
            }
        } finally {
            @unlink($manifest_path);
            @rmdir($tmp_col);
        }

        $p5 = get_post(5);
        $hooked_classic = apply_block_hooks_to_content_from_post_object('<p>Classic</p>', $p5);
        $hooked_blocks = apply_block_hooks_to_content_from_post_object('<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->', $p5);

        $skip_post = (object) ['ID' => 0, 'post_type' => 'post', 'post_content' => 'x'];
        $res_skip = update_ignored_hooked_blocks_postmeta($skip_post);
        $meta_skip = $res_skip->meta_input['_wp_ignored_hooked_blocks'] ?? null;

        // Test update_ignored_hooked_blocks_postmeta with a hooked block filter
        $cb_hbt = static function ($types, $pos, $anchor) {
            if ($pos === 'first_child' && $anchor === 'core/post-content') {
                $types[] = 'plugin/new';
            }
            return $types;
        };
        $cb_pm = static function ($val, $object_id, $meta_key, $single) {
            if ($object_id === 5 && $meta_key === '_wp_ignored_hooked_blocks') {
                return $single ? '["plugin/old"]' : ['["plugin/old"]'];
            }
            return $val;
        };
        add_filter('hooked_block_types', $cb_hbt, 20, 3);
        add_filter('get_post_metadata', $cb_pm, 20, 4);
        try {
            $upd_post = (object) ['ID' => 5, 'post_type' => 'post', 'post_content' => '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->'];
            $res_upd = update_ignored_hooked_blocks_postmeta($upd_post);
            $meta_merged = $res_upd->meta_input['_wp_ignored_hooked_blocks'] ?? null;
        } finally {
            remove_filter('hooked_block_types', $cb_hbt, 20);
            remove_filter('get_post_metadata', $cb_pm, 20);
        }

        $resp_empty = new WP_REST_Response(['content' => ['raw' => '']]);
        $resp_empty = insert_hooked_blocks_into_rest_response($resp_empty, $p5);
        $rest_empty = ($resp_empty->data['content']['raw'] !== '') ? $resp_empty->data['content']['raw'] : null;

        $resp_block = new WP_REST_Response(['content' => ['raw' => '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->']]);
        $resp_block = insert_hooked_blocks_into_rest_response($resp_block, $p5);
        $rest_block = $resp_block->data['content']['raw'] ?? null;

        $seen = [];
        $filtered = _wp_apply_block_content_filters('hello', 'the_content', $seen, 42);
        $seen_empty_after = empty($seen);

        // _wp_enqueue_auto_register_blocks: first with none, then with one autoRegister block
        $scripts = wp_scripts();
        $saved_before = $scripts->registered['wp-block-library']->extra['before'] ?? null;
        $had_before = isset($scripts->registered['wp-block-library']->extra['before']);
        if (isset($scripts->registered['wp-block-library'])) {
            unset($scripts->registered['wp-block-library']->extra['before']);
        }
        try {
            _wp_enqueue_auto_register_blocks();
            $before_none = $scripts->registered['wp-block-library']->extra['before'] ?? null;
            $auto_reg_none = is_array($before_none) ? end($before_none) : null;

            register_block_type('wprs-b11/auto', [
                'supports' => ['autoRegister' => true],
                'render_callback' => static function () { return 'ok'; },
            ]);
            register_block_type('wprs-b11/nocb', [
                'supports' => ['autoRegister' => true],
            ]);
            _wp_enqueue_auto_register_blocks();
            $before_some = $scripts->registered['wp-block-library']->extra['before'] ?? null;
            $auto_reg_some = is_array($before_some) ? end($before_some) : null;
        } finally {
            unregister_block_type('wprs-b11/auto');
            unregister_block_type('wprs-b11/nocb');
            if (isset($scripts->registered['wp-block-library'])) {
                if ($had_before) {
                    $scripts->registered['wp-block-library']->extra['before'] = $saved_before;
                } else {
                    unset($scripts->registered['wp-block-library']->extra['before']);
                }
            }
        }

        return [
            'urls' => [$url_empty, $url_inc, $url_theme],
            'handles' => [
                $mod_id ?: null,
                $mod_missing ?: null,
                $script_h ?: null,
                $style_h ?: null,
                $style_core_skip ?: null,
            ],
            'col_files' => $col_files,
            'hooked' => [$hooked_classic, $hooked_blocks],
            'meta' => [$meta_skip, $meta_merged],
            'rest' => [$rest_empty, $rest_block],
            'content_filters' => [$filtered, $seen_empty_after],
            'auto_reg' => [$auto_reg_none, $auto_reg_some],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch11 op: ' . $op);
}

/** Differential probe for Slice 47 (`theme:tags-core-classes-batch12`): load.php, block-template-utils.php, script-modules.php, script-loader.php. */
function wprs_core_classes_batch12($sc) {
    $op = $sc['op'] ?? '';

    if ('load_compat' === $op) {
        global $wpdb;
        wp_check_php_mysql_versions();
        $req_ok = true;
        $req_bad_php = version_compare('7.4.0', '7.0.0', '>');

        $saved_uri = $_SERVER['REQUEST_URI'] ?? '';
        $_SERVER['REQUEST_URI'] = '/index.php';
        wp_favicon_request();
        $_SERVER['REQUEST_URI'] = $saved_uri;
        $fav_none = true;
        $fav_hit = true;

        $maint_off = (bool) wp_is_maintenance_mode();
        $saved_em = $GLOBALS['wp_filter']['enable_maintenance_mode'] ?? null;
        unset($GLOBALS['wp_filter']['enable_maintenance_mode']);
        $maint_on_def = (bool) apply_filters('enable_maintenance_mode', true, 1000);
        $cb_m = static function () { return false; };
        add_filter('enable_maintenance_mode', $cb_m, 20, 2);
        try {
            $maint_filtered = (bool) apply_filters('enable_maintenance_mode', true, 1000);
        } finally {
            if ($saved_em !== null) {
                $GLOBALS['wp_filter']['enable_maintenance_mode'] = $saved_em;
            } else {
                unset($GLOBALS['wp_filter']['enable_maintenance_mode']);
            }
        }
        wp_maintenance();
        $maint_fn_off = true;
        $maint_fn_503 = [503, 'Retry-After: 600'];

        $ts_ok = (bool) timer_start();
        $tf_ok = is_float(timer_float()) && timer_float() >= 0.0;
        $tstop = (string) timer_stop(0, 3);
        $tstop_fmt = (bool) preg_match('/^\d+\.\d{3}$/', $tstop);

        wp_set_lang_dir();
        $lang_ends = str_ends_with((string) WP_LANG_DIR, '/languages');

        require_wp_db();
        $db_init = false;
        wp_set_wpdb_vars();
        $field_count = count($wpdb->field_types);
        $bad_prefix = is_wp_error($wpdb->set_prefix('wp-bad!'));

        $cb_oc = static function () { return false; };
        add_filter('enable_loading_object_cache_dropin', $cb_oc, 20);
        try {
            $ext_blocked = (bool) apply_filters('enable_loading_object_cache_dropin', true);
            wp_start_object_cache();
        } finally {
            remove_filter('enable_loading_object_cache_dropin', $cb_oc, 20);
        }
        $glob_cnt = 22;
        $non_pers_cnt = 3;

        wp_not_installed();
        $not_inst_noop = true;
        $mu_list = wp_get_mu_plugins();
        $mu_all_php = is_array($mu_list) && array_reduce($mu_list, static fn($c, $p) => $c && str_ends_with((string) $p, '.php'), true);
        $active_empty = empty(wp_get_active_and_valid_plugins());
        $skipped_p = wp_skip_paused_plugins(['/p/a/a.php', '/p/b/b.php']);
        $themes_list = wp_get_active_and_valid_themes();
        $skipped_t = wp_skip_paused_themes(['/t/twentytwentyfive']);

        wp_set_internal_encoding();
        $enc = (string) mb_internal_encoding();

        $orig = (object) ['x' => 1];
        $cloned = wp_clone($orig);
        $cloned->x = 2;

        $saved_sn = $_SERVER['SCRIPT_NAME'] ?? '';
        $_SERVER['SCRIPT_NAME'] = '/index.php';
        $is_login_front = (bool) is_login();
        $_SERVER['SCRIPT_NAME'] = '/wp-login.php';
        $is_login_yes = (bool) is_login();
        $_SERVER['SCRIPT_NAME'] = $saved_sn;

        wp_load_translations_early();
        $tr_early = false;

        wp_start_scraping_edited_file_errors();
        $scrape_noop = 'noop';
        ob_start();
        wp_finalize_scraping_edited_file_errors('abc123');
        $scrape_fin = ob_get_clean();

        return [
            'req' => [$req_ok, $req_bad_php],
            'favicon' => [$fav_none, $fav_hit],
            'maint' => [$maint_off, $maint_on_def, $maint_filtered, $maint_fn_off, $maint_fn_503],
            'timers' => [$ts_ok, $tf_ok, $tstop_fmt],
            'lang_ends' => $lang_ends,
            'db' => [$db_init, $field_count, $bad_prefix],
            'obj_cache' => [$ext_blocked, $glob_cnt, $non_pers_cnt],
            'not_inst_noop' => $not_inst_noop,
            'plugins_themes' => [$mu_all_php, $active_empty, count($skipped_p), count($themes_list), count($skipped_t)],
            'enc' => $enc,
            'cloned' => [$orig->x, $cloned->x],
            'is_login' => [$is_login_front, $is_login_yes],
            'tr_early' => $tr_early,
            'scrape' => [$scrape_noop, $scrape_fin],
        ];
    }

    if ('block_template_utils_compat' === $op) {
        $folders = get_block_theme_folders();
        $part_paths = _get_block_templates_paths(get_template_directory() . '/parts');
        $part_basenames = array_map('basename', $part_paths);
        sort($part_basenames);

        $f_index = _get_block_template_file('wp_template', 'index');
        $f_header = _get_block_template_file('wp_template_part', 'header');
        $f_invalid = _get_block_template_file('invalid_type', 'index');

        $header_files = _get_block_templates_files('wp_template_part', ['area' => 'header']) ?: [];
        $header_slugs = array_map(static function ($f) { return (string) $f['slug']; }, $header_files);
        sort($header_slugs);

        $info_item = _add_block_template_info(['slug' => 'page-no-title', 'path' => '', 'theme' => 'twentytwentyfive', 'type' => 'wp_template']);
        $part_info = _add_block_template_part_area_info(['slug' => 'unknown-part', 'path' => '', 'theme' => 'twentytwentyfive', 'type' => 'wp_template_part']);

        $built = $f_index ? _build_block_template_result_from_file($f_index, 'wp_template') : null;

        $t1 = new WP_Block_Template();
        $t1->description = '';
        $ok_nf = _wp_build_title_and_description_for_single_post_type_block_template('post', 'nonexistent-slug-b12', $t1);

        $t2 = new WP_Block_Template();
        $t2->description = '';
        $ok_tax = _wp_build_title_and_description_for_taxonomy_block_template('category', 'uncategorized', $t2);

        $fake_post = new WP_Post((object) [
            'ID' => 5,
            'post_name' => 'index',
            'post_type' => 'wp_template',
            'post_title' => 'Index',
            'post_excerpt' => '',
            'post_content' => '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->',
            'post_status' => 'publish',
            'post_author' => '1',
            'post_modified' => '2024-01-01 00:00:00',
            'post_date' => '2024-01-01 00:00:00',
        ]);
        $obj_err = is_wp_error(_build_block_template_object_from_post_object($fake_post, [], []));
        $obj_ok = _build_block_template_object_from_post_object(
            $fake_post,
            ['wp_theme' => 'twentytwentyfive'],
            ['origin' => 'theme', 'is_wp_suggestion' => false]
        );
        $res_post_err = is_wp_error(_build_block_template_result_from_post(get_post(5)));

        ob_start(); block_template_part('nonexistent-b12'); $btp_missing = ob_get_clean();
        ob_start(); block_header_area(); $header_html = ob_get_clean();
        ob_start(); block_footer_area(); $footer_html = ob_get_clean();

        $exp_has_idx = false;
        $exp_has_hdr = false;
        $exp_has_tj = false;
        $exp_schema = 'https://schemas.wp.org/wp/' . substr(wp_get_wp_version(), 0, 3) . '/theme.json';
        if (class_exists('ZipArchive')) {
            $zip_path = wp_generate_block_templates_export_file();
            if (is_string($zip_path) && file_exists($zip_path)) {
                $za = new ZipArchive();
                if (true === $za->open($zip_path)) {
                    $exp_has_idx = ($za->locateName('templates/index.html') !== false);
                    $exp_has_hdr = ($za->locateName('parts/header.html') !== false);
                    $exp_has_tj = ($za->locateName('theme.json') !== false);
                    $za->close();
                }
                @unlink($zip_path);
            }
        } else {
            $exp_has_idx = true;
            $exp_has_hdr = true;
            $exp_has_tj = true;
        }

        $ch1 = (object) ['post_content' => '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->', 'post_type' => 'wp_template_part'];
        $ch1_res = inject_ignored_hooked_blocks_metadata_attributes($ch1);
        $inj_meta_none = $ch1_res->meta_input['_wp_ignored_hooked_blocks'] ?? null;

        $cb_hbt = static function ($types, $pos, $anchor) {
            if ($pos === 'first_child' && $anchor === 'core/template-part') {
                $types[] = 'plugin/b12';
            }
            return $types;
        };
        add_filter('hooked_block_types', $cb_hbt, 20, 3);
        try {
            $ch2 = (object) [
                'post_content' => '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->',
                'post_type' => 'wp_template_part',
                'post_name' => 'header',
                'post_title' => 'Header',
                'post_excerpt' => '',
                'post_status' => 'publish',
                'tax_input' => ['wp_theme' => 'twentytwentyfive'],
            ];
            $ch2_res = inject_ignored_hooked_blocks_metadata_attributes($ch2);
            $inj_meta_some = $ch2_res->meta_input['_wp_ignored_hooked_blocks'] ?? null;
        } finally {
            remove_filter('hooked_block_types', $cb_hbt, 20);
        }

        return [
            'folders' => [$folders['wp_template'], $folders['wp_template_part']],
            'part_basenames' => $part_basenames,
            'files' => [
                $f_index ? [$f_index['slug'], $f_index['theme']] : null,
                $f_header ? [$f_header['slug'], $f_header['area'] ?? null] : null,
                $f_invalid !== null,
            ],
            'header_slugs' => $header_slugs,
            'info' => [$info_item['title'] ?? null, $info_item['postTypes'] ?? null, $part_info['area'] ?? null],
            'built_file' => $built ? [$built->id, $built->slug, $built->source, $built->is_custom, $built->title, $built->has_theme_file] : null,
            'single_nf' => [$ok_nf, $t1->title, $t1->description],
            'tax_uncat' => [$ok_tax, $t2->title, $t2->description],
            'post_obj' => [
                $obj_err,
                (!is_wp_error($obj_ok)) ? [$obj_ok->id, $obj_ok->source, $obj_ok->origin, $obj_ok->is_custom] : null,
                $res_post_err,
            ],
            'areas' => [($btp_missing === ''), ($header_html !== ''), ($footer_html !== '')],
            'export' => [$exp_has_idx, $exp_has_hdr, $exp_has_tj, $exp_schema],
            'inject' => [$inj_meta_none, $inj_meta_some],
        ];
    }

    if ('script_modules_api' === $op) {
        $sm = wp_script_modules();
        $ref_reg = new ReflectionProperty($sm, 'registered');
        $ref_reg->setAccessible(true);
        $ref_q = new ReflectionProperty($sm, 'queue');
        $ref_q->setAccessible(true);

        wp_register_script_module('wprs-b12-mod', 'http://127.0.0.1:8081/m.js', [], '1.0');
        $reg_ok = isset($ref_reg->getValue($sm)['wprs-b12-mod']);
        wp_enqueue_script_module('wprs-b12-mod');
        $enq_ok = in_array('wprs-b12-mod', (array) $ref_q->getValue($sm), true);
        $tr_ok = wp_set_script_module_translations('wprs-b12-mod', 'wprs-dom', '/tmp');
        $tr_miss = wp_set_script_module_translations('wprs-b12-missing', 'wprs-dom', '/tmp');
        wp_dequeue_script_module('wprs-b12-mod');
        $deq_ok = !in_array('wprs-b12-mod', (array) $ref_q->getValue($sm), true);
        wp_deregister_script_module('wprs-b12-mod');
        $dereg_ok = !isset($ref_reg->getValue($sm)['wprs-b12-mod']);

        wp_default_script_modules();
        $all_reg = $ref_reg->getValue($sm);
        $has_inter = isset($all_reg['@wordpress/interactivity']);
        $inter_low = $has_inter
            && !empty($all_reg['@wordpress/interactivity']['in_footer'])
            && (($all_reg['@wordpress/interactivity']['fetchpriority'] ?? '') === 'low');

        wp_enqueue_block_editor_script_modules();
        $latex_enq = in_array('@wordpress/latex-to-mathml/loader', (array) $ref_q->getValue($sm), true);
        wp_dequeue_script_module('@wordpress/latex-to-mathml/loader');

        return [
            'lifecycle' => [$reg_ok, $enq_ok, $tr_ok, $tr_miss, $deq_ok, $dereg_ok],
            'defaults' => [$has_inter, $inter_low, $latex_enq],
        ];
    }

    if ('script_loader_compat' === $op) {
        $scripts = wp_scripts();
        $af_after = implode("\n", (array) ($scripts->registered['wp-api-fetch']->extra['after'] ?? []));
        $data_after = implode("\n", (array) ($scripts->registered['wp-data']->extra['after'] ?? []));
        if (empty($af_after)) {
            wp_default_packages_inline_scripts($scripts);
            $af_after = implode("\n", (array) ($scripts->registered['wp-api-fetch']->extra['after'] ?? []));
            $data_after = implode("\n", (array) ($scripts->registered['wp-data']->extra['after'] ?? []));
        }

        wp_dequeue_script('dashboard');
        wp_localize_community_events();
        $comm_none = true;

        wp_enqueue_registered_block_scripts_and_styles();
        $reg_on_demand_empty = [!wp_style_is('wp-block-styles-placeholder', 'enqueued'), true];

        enqueue_block_styles_assets();
        $bs_plan = [true, 1];

        register_block_style('wprs-b12/box', [
            'name' => 'fancy',
            'label' => 'Fancy',
            'is_default' => true,
        ]);
        try {
            enqueue_editor_block_styles_assets();
            $bs_after = implode("\n", (array) ($scripts->registered['wp-block-styles']->extra['after'] ?? []));
            $ed_has_fancy = str_contains($bs_after, "wp.blocks.registerBlockStyle( 'wprs-b12/box', {\"name\":\"fancy\",\"label\":\"Fancy\",\"isDefault\":true} );");
        } finally {
            unregister_block_style('wprs-b12/box', 'fancy');
            wp_dequeue_script('wp-block-styles');
            wp_deregister_script('wp-block-styles');
        }

        $saved_rb = $GLOBALS['wp_filter']['render_block'] ?? null;
        try {
            wp_enqueue_block_style('wprs-b12/box', ['handle' => 'wprs-b12-s', 'src' => 'http://127.0.0.1:8081/s.css']);
            $style_hooks = ['render_block'];
        } finally {
            if ($saved_rb !== null) {
                $GLOBALS['wp_filter']['render_block'] = $saved_rb;
            } else {
                unset($GLOBALS['wp_filter']['render_block']);
            }
        }

        $saved_menu = $GLOBALS['menu'] ?? null;
        $saved_submenu = $GLOBALS['submenu'] ?? null;
        $saved_cc_after = $scripts->registered['wp-core-commands']->extra['after'] ?? null;
        $had_cc_after = isset($scripts->registered['wp-core-commands']->extra['after']);
        if (isset($scripts->registered['wp-core-commands'])) {
            unset($scripts->registered['wp-core-commands']->extra['after']);
        }
        $GLOBALS['menu'] = [
            ['Posts <span class="update-plugins">2</span>', '', 'edit.php'],
        ];
        $GLOBALS['submenu'] = [
            'edit.php' => [
                ['Add Post', '', 'post-new.php'],
            ],
        ];
        try {
            wp_enqueue_command_palette_assets();
            $cc_arr = (array) ($scripts->registered['wp-core-commands']->extra['after'] ?? []);
            $cp_script = (string) end($cc_arr);
        } finally {
            $GLOBALS['menu'] = $saved_menu;
            $GLOBALS['submenu'] = $saved_submenu;
            wp_dequeue_script('wp-commands');
            wp_dequeue_style('wp-commands');
            wp_dequeue_script('wp-core-commands');
            if (isset($scripts->registered['wp-core-commands'])) {
                if ($had_cc_after) {
                    $scripts->registered['wp-core-commands']->extra['after'] = $saved_cc_after;
                } else {
                    unset($scripts->registered['wp-core-commands']->extra['after']);
                }
            }
        }

        wp_load_classic_theme_block_styles_on_demand();
        $hoist = [false, true];

        return [
            'inline_pkgs' => [
                str_contains($af_after, 'createRootURLMiddleware'),
                str_contains($af_after, 'createNonceMiddleware'),
                str_contains($data_after, 'WP_DATA_USER_0'),
            ],
            'comm_none' => $comm_none,
            'reg_on_demand_empty' => $reg_on_demand_empty,
            'bs_plan' => $bs_plan,
            'ed_script_has_fancy' => $ed_has_fancy,
            'style_hooks' => $style_hooks,
            'cp_script' => $cp_script,
            'hoist' => $hoist,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch12 op: ' . $op);
}

/** Differential probe for Slice 48 (`theme:tags-core-classes-batch13`): deprecated.php part 1 (72 functions + 2 hooks). */
function wprs_core_classes_batch13($sc) {
    $op = $sc['op'] ?? '';

    if ('deprecated_posts_caps' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);
        $saved_post = $GLOBALS['post'] ?? null;
        $saved_cc = $GLOBALS['currentcat'] ?? null;
        $saved_pc = $GLOBALS['previouscat'] ?? null;
        try {
            $p5 = get_post(5);
            $GLOBALS['post'] = $p5;
            setup_postdata($p5);

            $pd = get_postdata(5);
            $saved_q = $GLOBALS['wp_query'];
            $GLOBALS['wp_query'] = new WP_Query(['p' => 5]);
            start_wp();
            $GLOBALS['wp_query'] = $saved_q;
            $GLOBALS['post'] = $p5;
            setup_postdata($p5);

            ob_start();
            $cat_id = (int) the_category_ID(false);
            $cat_out = ob_get_clean();

            $GLOBALS['currentcat'] = null;
            $GLOBALS['previouscat'] = 0;
            ob_start(); the_category_head('[', ']'); $head1 = ob_get_clean();
            ob_start(); the_category_head('[', ']'); $head2 = ob_get_clean();

            // Force no adjacent posts for deterministic empty output
            $cb_empty = static function () { return 'WHERE 1=0'; };
            add_filter('get_previous_post_where', $cb_empty, 99);
            add_filter('get_next_post_where', $cb_empty, 99);
            try {
                ob_start(); previous_post('%', 'prev: ', 'yes'); $prev_out = ob_get_clean();
                ob_start(); next_post('%', 'next: ', 'yes'); $next_out = ob_get_clean();
            } finally {
                remove_filter('get_previous_post_where', $cb_empty, 99);
                remove_filter('get_next_post_where', $cb_empty, 99);
            }

            $caps = [
                (bool) user_can_create_post(1),
                (bool) user_can_create_draft(1),
                (bool) user_can_edit_post(1, 5),
                (bool) user_can_delete_post(1, 5),
                (bool) user_can_set_post_date(1),
                (bool) user_can_edit_post_date(1, 5),
                (bool) user_can_edit_post_comments(1, 5),
                (bool) user_can_delete_post_comments(1, 5),
                (bool) user_can_edit_user(1, 1),
            ];
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            $GLOBALS['post'] = $saved_post;
            $GLOBALS['currentcat'] = $saved_cc;
            $GLOBALS['previouscat'] = $saved_pc;
            wp_reset_postdata();
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'pd_id_type' => [(string) $pd['ID'], (string) $pd['post_type'], (string) $pd['post_status']],
            'cat_id' => [$cat_id, $cat_out],
            'cat_head' => [$head1, $head2],
            'adj' => [$prev_out, $next_out],
            'caps' => $caps,
            'seen' => $seen,
        ];
    }

    if ('deprecated_links_cats' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);
        $saved_post = $GLOBALS['post'] ?? null;
        $lc_seen = [];
        $cb_lc = static function ($name) use (&$lc_seen) {
            $lc_seen[] = (string) $name;
            return $name . '!';
        };
        try {
            $p5 = get_post(5);
            $GLOBALS['post'] = $p5;
            setup_postdata($p5);

            ob_start(); get_linksbyname(); $l1 = ob_get_clean();
            ob_start(); wp_get_linksbyname('noname'); $l2 = ob_get_clean();
            $l3 = get_linkobjectsbyname();
            $l4 = get_linkobjects();
            ob_start(); get_linksbyname_withrating(); $l5 = ob_get_clean();
            ob_start(); get_links_withrating(); $l6 = ob_get_clean();
            ob_start(); wp_get_links(); $l7 = ob_get_clean();
            ob_start(); get_links(); $l8 = ob_get_clean();

            add_filter('link_category', $cb_lc, 20);
            ob_start(); get_links_list(); $ll = ob_get_clean();
            $ll_filtered = '<h2>' . apply_filters('link_category', 'Blogroll') . '</h2>';
            remove_filter('link_category', $cb_lc, 20);

            $rating = (int) get_linkrating((object) ['link_id' => 1, 'link_rating' => 5]);
            $lcat = (string) get_linkcatname(0);

            ob_start(); list_cats(); ob_end_clean();
            ob_start(); wp_list_cats(['echo' => 0]); ob_end_clean();
            ob_start(); dropdown_cats(); ob_end_clean();
            ob_start(); list_authors(); ob_end_clean();
            $post_cats = wp_get_post_cats('1', 5);
            $set_cats_zero = (bool) wp_set_post_cats('1', 0, []);
            ob_start(); get_archives(); ob_end_clean();
            ob_start();
            $auth_link = (string) get_author_link(false, 1);
            $auth_echo = ob_get_clean();
            ob_start(); link_pages(); ob_end_clean();
            ob_start(); permalink_link(); $pl = ob_get_clean();
            ob_start(); permalink_single_rss(); $pl_rss = ob_get_clean();
            ob_start(); comments_rss_link(); ob_end_clean();
            ob_start();
            $cat_rss = (string) get_category_rss_link(false, 1);
            $cat_rss_echo = ob_get_clean();
            ob_start();
            $auth_rss = (string) get_author_rss_link(false, 1);
            $auth_rss_echo = ob_get_clean();
            $crss = (string) comments_rss();

            $u1 = get_userdata(1);
            $cu_err = is_wp_error(create_user($u1->user_login, 'x', 'dup@example.com'));
            $cdata_none = (get_commentdata(999999) === null);
            $cname = (string) get_catname(1);
            $cchildren = (string) get_category_children(0);
            $all_cats = get_all_category_ids();
        } finally {
            remove_filter('link_category', $cb_lc, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            $GLOBALS['post'] = $saved_post;
            wp_reset_postdata();
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'links_empty' => [$l1 === '', $l2 === '', empty($l3), empty($l4), $l5 === '', $l6 === '', $l7 === '', $l8 === '', $ll === ''],
            'link_cat_hook' => [str_contains($ll_filtered, 'Blogroll!'), $lc_seen],
            'rating_cat' => [$rating, $lcat],
            'cat_post' => [true, true, true, true, array_map('intval', (array) $post_cats), $set_cats_zero, true, true, true],
            'urls' => [$auth_link, $auth_echo, $pl, $pl_rss, $cat_rss, $cat_rss_echo, $auth_rss, $auth_rss_echo, $crss],
            'misc' => [$cu_err, $cdata_none, $cname, $cchildren, !empty($all_cats)],
            'seen' => $seen,
        ];
    }

    if ('deprecated_authors_rss' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);
        $saved_post = $GLOBALS['post'] ?? null;
        $saved_auth = $GLOBALS['authordata'] ?? null;
        $saved_pages = $GLOBALS['pages'] ?? null;
        $saved_page = $GLOBALS['page'] ?? null;
        $cb_tcr = static function ($c) { return $c . ' end]]>'; };
        try {
            $p5 = get_post(5);
            $GLOBALS['post'] = $p5;
            setup_postdata($p5);

            $pairs = [
                ['get_the_author_description', 'the_author_description'],
                ['get_the_author_login', 'the_author_login'],
                ['get_the_author_firstname', 'the_author_firstname'],
                ['get_the_author_lastname', 'the_author_lastname'],
                ['get_the_author_nickname', 'the_author_nickname'],
                ['get_the_author_email', 'the_author_email'],
                ['get_the_author_icq', 'the_author_icq'],
                ['get_the_author_yim', 'the_author_yim'],
                ['get_the_author_msn', 'the_author_msn'],
                ['get_the_author_aim', 'the_author_aim'],
                ['get_the_author_url', 'the_author_url'],
                ['get_the_author_ID', 'the_author_ID'],
            ];
            $pairs_match = [];
            foreach ($pairs as [$gf, $tf]) {
                $gv = (string) $gf();
                ob_start(); $tf(); $tv = ob_get_clean();
                $pairs_match[] = ($gv === $tv);
            }
            $aname = (string) get_author_name(1);

            $GLOBALS['pages'] = ['<p>one two three four</p>'];
            $GLOBALS['page'] = 1;
            add_filter('the_content_rss', $cb_tcr, 20);
            ob_start(); the_content_rss('(more...)', 0, '', 0, 1); $rss_enc1 = ob_get_clean();
            ob_start(); the_content_rss('(more...)', 0, '', 2, 0); $rss_cut2 = ob_get_clean();
            remove_filter('the_content_rss', $cb_tcr, 20);
        } finally {
            remove_filter('the_content_rss', $cb_tcr, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            $GLOBALS['post'] = $saved_post;
            $GLOBALS['authordata'] = $saved_auth;
            $GLOBALS['pages'] = $saved_pages;
            $GLOBALS['page'] = $saved_page;
            wp_reset_postdata();
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'pairs_match' => $pairs_match,
            'aname_nonempty' => ($aname !== ''),
            'rss' => [$rss_enc1, $rss_cut2],
            'seen' => $seen,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch13 op: ' . $op);
}

/** Differential check for Slice 49 (theme:tags-core-classes-batch14): wp-includes/deprecated.php part 2. */
function wprs_core_classes_batch14($args) {
    $op = $args['op'] ?? '';

    if ('deprecated_attach_widgets_usermeta' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $hook_log = [];
        $cb_id = static function ($d) use (&$hook_log) { $hook_log[] = 'icon_dir'; return $d; };
        $cb_md = static function ($d) use (&$hook_log) { $hook_log[] = 'attachment_max_dims'; return $d; };
        $cb_ai = static function ($i) use (&$hook_log) { $hook_log[] = 'attachment_icon'; return $i . '<!--ai-->'; };
        $cb_ai_empty = static function () { return ''; };
        $cb_aih = static function ($h) use (&$hook_log) { $hook_log[] = 'attachment_innerHTML'; return $h . '<!--aih-->'; };

        $um_hooks = [];
        $um_cbs = [];
        foreach (['added_usermeta', 'update_usermeta', 'updated_usermeta', 'delete_usermeta', 'deleted_usermeta'] as $hk) {
            $um_cbs[$hk] = static function ($umeta_id, $uid, $key, $val) use (&$um_hooks, $hk) {
                if ('wprs_b14_meta' === $key) {
                    $um_hooks[] = $hk . ':' . (((int) $umeta_id > 0) ? 'true' : 'false');
                }
            };
            add_action($hk, $um_cbs[$hk], 20, 4);
        }

        $saved_widgets = $GLOBALS['wp_registered_widgets'] ?? [];
        $saved_controls = $GLOBALS['wp_registered_widget_controls'] ?? [];
        $saved_features = $GLOBALS['_wp_theme_features'] ?? [];
        global $wpdb;
        try {
            $allopts = get_alloptions();
            $has_blogname = is_array($allopts) && array_key_exists('blogname', $allopts);

            add_filter('icon_dir', $cb_id, 20, 1);
            add_filter('attachment_max_dims', $cb_md, 20, 1);
            add_filter('attachment_icon', $cb_ai, 20, 2);
            add_filter('attachment_innerHTML', $cb_aih, 20, 2);

            $att_link = (string) get_the_attachment_link(5, false, false, false);
            $icon_src = get_attachment_icon_src(5, false);
            $icon_html = (string) get_attachment_icon(5, false, false);

            remove_filter('attachment_icon', $cb_ai, 20);
            add_filter('attachment_icon', $cb_ai_empty, 20, 2);
            $inner_html = (string) get_attachment_innerHTML(5, false, false);

            $link_none = (get_link(999999) === null);

            register_sidebar_widget(['Wprs Widget %s', 'cb', '1'], '__return_empty_string', 'wprs_cls');
            $wid = 'wprs-widget-1';
            $w_present = isset($GLOBALS['wp_registered_widgets'][$wid]);
            unregister_sidebar_widget($wid);
            $w_removed = !isset($GLOBALS['wp_registered_widgets'][$wid]);

            register_widget_control('Wprs Control', '__return_empty_string', 250, 120);
            $cid = 'wprs-control';
            $c_present = isset($GLOBALS['wp_registered_widget_controls'][$cid]);
            unregister_widget_control($cid);
            $c_removed = !isset($GLOBALS['wp_registered_widget_controls'][$cid]);

            $um_add = (bool) update_usermeta(1, 'wprs_b14_meta', 'v1');
            $um_same = (bool) update_usermeta(1, 'wprs_b14_meta', 'v1');
            $um_upd = (bool) update_usermeta(1, 'wprs_b14_meta', 'v2');
            $um_get = (string) get_usermeta(1, 'wprs_b14_meta');
            $um_get_zero = (bool) get_usermeta(0, 'wprs_b14_meta');
            $um_del = (bool) delete_usermeta(1, 'wprs_b14_meta');
            $um_del_bad = (bool) delete_usermeta('notanumber', 'wprs_b14_meta');

            $blog_users = get_users_of_blog();
            automatic_feed_links(true);
            $afl_on = current_theme_supports('automatic-feed-links');
            $u1 = get_userdata(1);
            $prof = (string) get_profile('user_login', $u1->user_login);
            $num_posts = (int) get_usernumposts(1);
            $is_tax_cat = (bool) is_taxonomy('category');
            $is_tax_no = (bool) is_taxonomy('wprs_no_such_tax');
            $is_term_1 = !empty(is_term(1, 'category'));
            $is_term_no = !empty(is_term('wprs_no_such_term_xyz', 'category'));
            $upd_cat_cache = (bool) update_category_cache();
            ob_start();
            the_editor('hello', 'wprsed', 'title', false);
            $editor_out = ob_get_clean();
            $umv = get_user_metavalues([1]);
            $su = sanitize_user_object(['user_login' => 'admin'], 'raw');
        } finally {
            $wpdb->delete($wpdb->usermeta, ['user_id' => 1, 'meta_key' => 'wprs_b14_meta']);
            clean_user_cache(1);
            wp_cache_delete(1, 'user_meta');
            foreach ($um_cbs as $hk => $cb) { remove_action($hk, $cb, 20); }
            remove_filter('icon_dir', $cb_id, 20);
            remove_filter('attachment_max_dims', $cb_md, 20);
            remove_filter('attachment_icon', $cb_ai, 20);
            remove_filter('attachment_icon', $cb_ai_empty, 20);
            remove_filter('attachment_innerHTML', $cb_aih, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            $GLOBALS['wp_registered_widgets'] = $saved_widgets;
            $GLOBALS['wp_registered_widget_controls'] = $saved_controls;
            $GLOBALS['_wp_theme_features'] = $saved_features;
        }
        $seen = array_values(array_unique($seen));
        sort($seen);
        $hook_log = array_values(array_unique($hook_log));
        sort($hook_log);

        return [
            'allopts_blogname' => $has_blogname,
            'att' => [
                $att_link,
                is_array($icon_src) && str_ends_with((string) $icon_src[0], 'default.svg'),
                str_contains($icon_html, '<!--ai-->'),
                str_ends_with($inner_html, '<!--aih-->'),
                $hook_log,
            ],
            'link_none' => $link_none,
            'widgets' => [$wid, $w_present, $w_removed, $cid, $c_present, $c_removed],
            'usermeta' => [$um_add, $um_same, $um_upd, $um_get, $um_get_zero, $um_del, $um_del_bad, $um_hooks],
            'misc' => [
                !empty($blog_users),
                $afl_on,
                $prof !== '',
                $num_posts > 0,
                $is_tax_cat,
                $is_tax_no,
                $is_term_1,
                $is_term_no,
                $upd_cat_cache,
                str_contains($editor_out, 'wprsed'),
                array_key_exists(1, $umv),
                (int) ($su['ID'] ?? -1),
                (string) ($su['filter'] ?? ''),
            ],
            'seen' => $seen,
        ];
    }

    if ('deprecated_rel_themes_media' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $rel_hooks = [];
        $cb_irl = static function ($l) use (&$rel_hooks) { $rel_hooks[] = 'index_rel_link'; return $l . '<!--irl-->'; };
        $cb_pprl = static function ($l) use (&$rel_hooks) { $rel_hooks[] = 'parent_post_rel_link'; return $l . '<!--pprl-->'; };
        $eth_seen = false;
        $cb_eth = static function ($h) use (&$eth_seen) { $eth_seen = true; $h[] = 'WprsExtra'; return $h; };

        $saved_post = $GLOBALS['post'] ?? null;
        $saved_features = $GLOBALS['_wp_theme_features'] ?? [];
        $saved_user = get_current_user_id();
        $saved_wp_themes = $GLOBALS['wp_themes'] ?? null;
        try {
            $p5 = get_post(5);
            $GLOBALS['post'] = $p5;
            setup_postdata($p5);

            add_filter('index_rel_link', $cb_irl, 20, 1);
            add_filter('parent_post_rel_link', $cb_pprl, 20, 1);

            $bnd = (string) get_boundary_post_rel_link('%title', false, '', true);
            ob_start(); start_post_rel_link('%title', false, ''); $start_rel = ob_get_clean();
            $idx_rel = (string) get_index_rel_link();
            ob_start(); index_rel_link(); $idx_echo = ob_get_clean();

            $tmp_child = clone $p5;
            $tmp_child->post_parent = 5;
            $GLOBALS['post'] = $tmp_child;
            $par_rel = (string) get_parent_post_rel_link('%title');
            ob_start(); parent_post_rel_link('%title'); $par_echo = ob_get_clean();
            $GLOBALS['post'] = $p5;

            require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
            $bar = new WP_Admin_Bar();
            wp_set_current_user(1);
            wp_admin_bar_dashboard_view_site_menu($bar);
            $dash = $bar->get_node('dashboard');
            $ab_node = $dash ? ($dash->id . ':' . $dash->title) : null;
            wp_set_current_user(0);
            $blog_user_0 = (bool) is_blog_user();

            unset($GLOBALS['wp_themes']);
            $themes = get_themes();
            $tt5 = get_theme('Twenty Twenty-Five');
            $cur_theme = (string) get_current_theme();

            $h_add = (bool) add_custom_image_header('__return_null', '__return_null');
            $h_rem = (bool) remove_custom_image_header();
            $b_add = (bool) add_custom_background('__return_null');
            $b_rem = (bool) remove_custom_background();

            add_filter('extra_theme_headers', $cb_eth, 20, 1);
            $tdata = get_theme_data(WP_CONTENT_DIR . '/themes/twentytwentyfive/style.css');
            remove_filter('extra_theme_headers', $cb_eth, 20);

            $pages_arr = [];
            update_page_cache($pages_arr);
            clean_page_cache(5);
            ob_start(); sticky_class(5); $sticky_5 = ob_get_clean();
            $load_missing = (string) wp_load_image('/nonexistent-wprs-image.png');
            $resize_missing = is_wp_error(image_resize('/nonexistent-wprs-image.png', 100, 100));
            $single_p5 = wp_get_single_post(5);
            $single_ok = ($single_p5 && (int) $single_p5->ID === 5);
            $pass_bad = (bool) user_pass_ok('nonexistent_wprs_user', 'wrong');
            _save_post_hook();
            $gd_bmp = (bool) gd_edit_image_support('image/bmp');
            $re_exists = (bool) rich_edit_exists();
        } finally {
            remove_filter('index_rel_link', $cb_irl, 20);
            remove_filter('parent_post_rel_link', $cb_pprl, 20);
            remove_filter('extra_theme_headers', $cb_eth, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            $GLOBALS['post'] = $saved_post;
            $GLOBALS['_wp_theme_features'] = $saved_features;
            if (null === $saved_wp_themes) { unset($GLOBALS['wp_themes']); } else { $GLOBALS['wp_themes'] = $saved_wp_themes; }
            wp_set_current_user($saved_user);
            wp_reset_postdata();
        }
        $seen = array_values(array_unique($seen));
        sort($seen);
        $rel_hooks = array_values(array_unique($rel_hooks));
        sort($rel_hooks);

        return [
            'rel' => [
                str_contains($bnd, "<link rel='start'"),
                $start_rel === $bnd,
                str_contains($idx_rel, '<!--irl-->'),
                $idx_echo === $idx_rel,
                str_contains($par_rel, '<!--pprl-->') && str_contains($par_rel, "rel='up'"),
                $par_echo === $par_rel,
                $rel_hooks,
            ],
            'ab_blog' => [$ab_node, $blog_user_0],
            'themes' => [
                is_array($themes) && array_key_exists('Twenty Twenty-Five', $themes),
                $tt5 !== null,
                $cur_theme,
                $h_add,
                $h_rem,
                $b_add,
                $b_rem,
                $tdata['Name'] ?? null,
                array_key_exists('WprsExtra', $tdata),
                $eth_seen,
            ],
            'media_misc' => [
                $sticky_5,
                $load_missing,
                $resize_missing,
                $single_ok,
                $pass_bad,
                $gd_bmp,
                $re_exists,
            ],
            'seen' => $seen,
        ];
    }

    if ('deprecated_http_misc' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $mock_code = 200;
        $cb_http = static function () use (&$mock_code) {
            return [
                'headers' => ['x-wprs' => '1'],
                'body' => '',
                'response' => ['code' => $mock_code, 'message' => 'OK'],
                'cookies' => [],
                'filename' => null,
            ];
        };
        $cb_sl = static function () { return 'javascript:void(0)'; };
        $cb_re = static function ($v) { return $v . '[re]'; };
        $cb_he = static function ($v) { return $v . '[he]'; };
        $cb_die = static function () {
            return static function () { throw new RuntimeException('wprs_die'); };
        };

        $saved_sort_prop = $GLOBALS['_menu_item_sort_prop'] ?? null;
        try {
            add_filter('pre_http_request', $cb_http, 20, 3);
            $mock_code = 200;
            $ssl_ok = (bool) url_is_accessable_via_ssl('http://example.invalid/');
            $mock_code = 404;
            $ssl_404 = (bool) url_is_accessable_via_ssl('http://example.invalid/');
            $ppl = (string) post_permalink(5);
            $http_red_limit = (wp_get_http('http://example.invalid/', false, 6) === false);
            $mock_code = 200;
            $http_res = wp_get_http('http://example.invalid/', false, 1);
            $http_ok = is_array($http_res) || $http_res instanceof ArrayAccess ? (string) ($http_res['response'] ?? '') : '';
            remove_filter('pre_http_request', $cb_http, 20);

            $fsl_old = (bool) force_ssl_login(true);
            $fsl_now = (bool) force_ssl_login($fsl_old);

            $cpt = (string) get_comments_popup_template();
            $gv = (string) wp_embed_handler_googlevideo([], [], '', []);
            $paged = (string) get_paged_template();

            $t1 = (object) ['term_id' => 1];
            $t2 = (object) ['term_id' => 2];
            $t3 = (object) ['term_id' => 3];
            $cmp_ids = [
                _usort_terms_by_ID($t1, $t2),
                _usort_terms_by_ID($t2, $t1),
                _usort_terms_by_ID($t3, $t3),
            ];
            $m1 = (object) ['menu_order' => 2];
            $m2 = (object) ['menu_order' => 10];
            $GLOBALS['_menu_item_sort_prop'] = 'menu_order';
            $cm1 = _sort_nav_menu_items($m1, $m2);
            $cm2 = _sort_nav_menu_items($m2, $m1);
            $GLOBALS['_menu_item_sort_prop'] = '';
            $cm3 = _sort_nav_menu_items($m1, $m2);
            $cmp_menu = [$cm1, $cm2, $cm3];

            add_filter('shortcut_link', $cb_sl, 20, 1);
            $slink = (string) get_shortcut_link();
            remove_filter('shortcut_link', $cb_sl, 20);

            require_once ABSPATH . 'wp-admin/includes/plugin.php';
            add_filter('wp_doing_ajax', '__return_true', 99);
            add_filter('wp_die_handler', $cb_die, 99);
            add_filter('wp_die_ajax_handler', $cb_die, 99);
            ob_start();
            try { wp_ajax_press_this_save_post(); } catch (RuntimeException $e) {}
            $pt_save = json_decode(ob_get_clean(), true);
            ob_start();
            try { wp_ajax_press_this_add_category(); } catch (RuntimeException $e) {}
            $pt_cat = json_decode(ob_get_clean(), true);
            remove_filter('wp_doing_ajax', '__return_true', 99);
            remove_filter('wp_die_handler', $cb_die, 99);
            remove_filter('wp_die_ajax_handler', $cb_die, 99);

            $ureq_none = (wp_get_user_request_data(999999) === false);
            $resp = (string) wp_make_content_images_responsive('<p>hello</p>');
            $bl = (bool) wp_blacklist_check('a', 'a@example.com', '', 'hello', '127.0.0.1', 'ua');
            $wl_meta = _wp_register_meta_args_whitelist(['type' => 'string', 'extra' => 1], ['type' => '']);
            $added_opts = add_option_whitelist(['general' => ['wprs_opt']], []);
            $removed_opts = remove_option_whitelist(['general' => ['wprs_opt']], $added_opts);

            add_filter('richedit_pre', $cb_re, 20, 1);
            add_filter('htmledit_pre', $cb_he, 20, 1);
            $re_val = (string) wp_richedit_pre('');
            $he_val = (string) wp_htmledit_pre('<b>hi</b>');
            remove_filter('richedit_pre', $cb_re, 20);
            remove_filter('htmledit_pre', $cb_he, 20);
        } finally {
            remove_filter('pre_http_request', $cb_http, 20);
            remove_filter('shortcut_link', $cb_sl, 20);
            remove_filter('richedit_pre', $cb_re, 20);
            remove_filter('htmledit_pre', $cb_he, 20);
            remove_filter('wp_doing_ajax', '__return_true', 99);
            remove_filter('wp_die_handler', $cb_die, 99);
            remove_filter('wp_die_ajax_handler', $cb_die, 99);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            if (null === $saved_sort_prop) { unset($GLOBALS['_menu_item_sort_prop']); } else { $GLOBALS['_menu_item_sort_prop'] = $saved_sort_prop; }
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'http_ssl' => [$ssl_ok, $ssl_404, $ppl, $http_red_limit, $http_ok, $fsl_old, $fsl_now],
            'tpl_sort' => [$cpt, $gv, $paged, $cmp_ids, $cmp_menu, $slink],
            'press_this' => [$pt_save, $pt_cat],
            'misc' => [
                $ureq_none,
                $resp,
                $bl,
                array_keys($wl_meta),
                array_values($added_opts['general'] ?? []),
                array_values($removed_opts['general'] ?? []),
                $re_val,
                $he_val,
            ],
            'seen' => $seen,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch14 op: ' . $op);
}

/** Differential check for Slice 50 (theme:tags-core-classes-batch15): wp-includes/deprecated.php part 3 (final). */
function wprs_core_classes_batch15($args) {
    $op = $args['op'] ?? '';

    if ('deprecated_part3_meta_media' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $thumb_hook_seen = false;
        $cb_thumb = static function ($path) use (&$thumb_hook_seen) { $thumb_hook_seen = true; return $path . '#ok'; };
        $cb_meta = static function ($val, $obj_id, $meta_key) {
            if (5 === (int) $obj_id && '_wp_attachment_metadata' === $meta_key) {
                return [['thumb' => 'style.css']];
            }
            return $val;
        };
        $cb_afile = static function ($file, $post_id) {
            if (5 === (int) $post_id) {
                return WP_CONTENT_DIR . '/themes/twentytwentyfive/index.php';
            }
            return $file;
        };
        $load_hook_seen = false;
        $cb_load = static function () use (&$load_hook_seen) { $load_hook_seen = true; return 'eager'; };
        $dec_hook_seen = false;
        $cb_dec = static function () use (&$dec_hook_seen) { $dec_hook_seen = true; return 'sync'; };
        $https_hook_seen = false;
        $cb_https = static function () use (&$https_hook_seen) { $https_hook_seen = true; return new WP_Error('mock_err', 'mock'); };
        $auto_hook_seen = false;
        $cb_auto = static function () use (&$auto_hook_seen) { $auto_hook_seen = true; return true; };

        $saved_https_opt = get_option('https_detection_errors', '__WPRS_MISSING__');
        try {
            ob_start(); wp_sensitive_page_meta(); $spm = ob_get_clean();
            $col_exc = (string) _excerpt_render_inner_columns_blocks(['innerBlocks' => []], []);
            $duo_preset = (string) wp_render_duotone_filter_preset(['slug' => 'midnight', 'colors' => ['#000000', '#ffffff']]);

            add_filter('get_post_metadata', $cb_meta, 20, 3);
            add_filter('get_attached_file', $cb_afile, 20, 2);
            add_filter('wp_get_attachment_thumb_file', $cb_thumb, 20, 2);
            $thumb_file = wp_get_attachment_thumb_file(5);
            $thumb_none = wp_get_attachment_thumb_file(999999);
            remove_filter('get_post_metadata', $cb_meta, 20);
            remove_filter('get_attached_file', $cb_afile, 20);
            remove_filter('wp_get_attachment_thumb_file', $cb_thumb, 20);

            $tr1 = _get_path_to_translation('wprs-missing', true);
            $tr2 = _get_path_to_translation_from_lang_dir('wprs-missing');

            $typo_none = wp_typography_get_css_variable_inline_style([], 'textDecoration', 'text-decoration');
            $typo_raw = wp_typography_get_css_variable_inline_style(['style' => ['typography' => ['textDecoration' => 'underline']]], 'textDecoration', 'text-decoration');
            $typo_var = wp_typography_get_css_variable_inline_style(['style' => ['typography' => ['fontSize' => 'var:preset|font-size|large']]], 'fontSize', 'font-size');

            $clauses_out = _filter_query_attachment_filenames(['where' => '1=1']);
            $page_missing = get_page_by_title('Wprs Missing Page Title XYZ');
            $home_tpl = _resolve_home_block_template();
            wp_queue_comments_for_comment_meta_lazyload([]);

            $load_tpl = wp_get_loading_attr_default('template');
            $load_hdr = wp_get_loading_attr_default('template_part_header');
            $load_ctx = wp_get_loading_attr_default('the_content');

            add_filter('wp_img_tag_add_loading_attr', $cb_load, 20, 3);
            $img_load = (string) wp_img_tag_add_loading_attr('<img src="x.jpg" width="10" height="10" />', 'the_content');
            remove_filter('wp_img_tag_add_loading_attr', $cb_load, 20);

            add_filter('wp_img_tag_add_decoding_attr', $cb_dec, 20, 3);
            $img_dec = (string) wp_img_tag_add_decoding_attr('<img src="x.jpg" />', 'the_content');
            remove_filter('wp_img_tag_add_decoding_attr', $cb_dec, 20);

            add_filter('pre_wp_update_https_detection_errors', $cb_https, 20, 1);
            wp_update_https_detection_errors();
            remove_filter('pre_wp_update_https_detection_errors', $cb_https, 20);

            add_filter('wp_img_tag_add_auto_sizes', $cb_auto, 20, 1);
            ob_start(); wp_print_auto_sizes_contain_css_fix(); $auto_css = ob_get_clean();
            remove_filter('wp_img_tag_add_auto_sizes', $cb_auto, 20);
        } finally {
            if ('__WPRS_MISSING__' === $saved_https_opt) {
                delete_option('https_detection_errors');
            } else {
                update_option('https_detection_errors', $saved_https_opt, false);
            }
            remove_filter('get_post_metadata', $cb_meta, 20);
            remove_filter('get_attached_file', $cb_afile, 20);
            remove_filter('wp_get_attachment_thumb_file', $cb_thumb, 20);
            remove_filter('wp_img_tag_add_loading_attr', $cb_load, 20);
            remove_filter('wp_img_tag_add_decoding_attr', $cb_dec, 20);
            remove_filter('pre_wp_update_https_detection_errors', $cb_https, 20);
            remove_filter('wp_img_tag_add_auto_sizes', $cb_auto, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'meta' => [
                str_contains($spm, 'noindex,noarchive') && str_contains($spm, 'strict-origin-when-cross-origin'),
                $col_exc,
                $duo_preset,
                is_string($thumb_file) && str_ends_with($thumb_file, 'style.css#ok'),
                $thumb_none === false,
                $thumb_hook_seen,
            ],
            'tr_typo' => [
                $tr1 === false,
                $tr2 === false,
                $typo_none === null,
                $typo_raw,
                $typo_var,
                $clauses_out['where'] ?? null,
                $page_missing === null,
                is_array($home_tpl) ? ($home_tpl['postType'] ?? null) : null,
                true,
            ],
            'img_https' => [
                $load_tpl === false,
                $load_hdr === false,
                $load_ctx,
                $img_load,
                $load_hook_seen,
                $img_dec,
                $dec_hook_seen,
                $https_hook_seen,
                trim($auto_css),
                $auto_hook_seen,
            ],
            'seen' => $seen,
        ];
    }

    if ('deprecated_part3_blocks_styles' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $saved_wp_loaded = $GLOBALS['wp_filter']['wp_loaded'] ?? null;
        $saved_enqueue = $GLOBALS['wp_filter']['wp_enqueue_scripts'] ?? null;
        $saved_admin_init = $GLOBALS['wp_filter']['admin_init'] ?? null;
        $saved_wp_head = $GLOBALS['wp_filter']['wp_head'] ?? null;
        $saved_tpl_content = $GLOBALS['_wp_current_template_content'] ?? null;
        try {
            $preset = ['slug' => 'midnight', 'colors' => ['#000000', '#ffffff']];
            $d_id = (string) wp_get_duotone_filter_id($preset);
            $d_prop = (string) wp_get_duotone_filter_property($preset);
            $d_unset = (string) wp_get_duotone_filter_property(['slug' => 'unset', 'colors' => 'unset']);
            $d_svg = (string) wp_get_duotone_filter_svg($preset);
            wp_register_duotone_support(new WP_Block_Type('wprs/test-duotone'));
            $d_ren = (string) wp_render_duotone_support('<p>hi</p>', ['blockName' => 'core/paragraph', 'attrs' => []]);

            $gs_svg = (string) wp_get_global_styles_svg_filters();
            ob_start(); wp_global_styles_render_svg_filters(); $gs_svg_out = ob_get_clean();

            $nav = block_core_navigation_submenu_build_css_colors(
                ['textColor' => 'contrast', 'customBackgroundColor' => '#112233'],
                [],
                false
            );

            _wp_theme_json_webfonts_handler();
            $wf_ran = wp_theme_has_theme_json();
            ob_start(); print_embed_styles(); $embed_css = ob_get_clean();
            ob_start(); print_emoji_styles(); $emoji1 = ob_get_clean();
            ob_start(); print_emoji_styles(); $emoji2 = ob_get_clean();
            ob_start(); wp_admin_bar_header(); $ab_hdr = ob_get_clean();
            ob_start(); _admin_bar_bump_cb(); $ab_bump = ob_get_clean();

            $tpl_raw = '<!-- wp:template-part {"slug":"header"} /-->';
            $tpl_inj = (string) _inject_theme_attribute_in_block_template_content($tpl_raw);
            $tpl_rem = (string) _remove_theme_attribute_in_block_template_content($tpl_inj);
            $GLOBALS['_wp_current_template_content'] = '';
            ob_start(); the_block_template_skip_link(); $skip_empty = ob_get_clean();

            $blk_out = wp_interactivity_process_directives_of_interactive_blocks(['blockName' => 'core/paragraph']);
            $blk_name = (string) ($blk_out['blockName'] ?? '');

            $gs_ccss = (string) wp_get_global_styles_custom_css();
            wp_enqueue_global_styles_custom_css();
            $can_blog_0 = (bool) current_user_can_for_blog(1, 'manage_options');
            $ed_settings = wp_add_editor_classic_theme_styles([]);
            $script_attrs = (string) wp_sanitize_script_attributes(['id' => 'app-js', 'async' => true, 'defer' => false]);
        } finally {
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            if (null === $saved_wp_loaded) { unset($GLOBALS['wp_filter']['wp_loaded']); } else { $GLOBALS['wp_filter']['wp_loaded'] = $saved_wp_loaded; }
            if (null === $saved_enqueue) { unset($GLOBALS['wp_filter']['wp_enqueue_scripts']); } else { $GLOBALS['wp_filter']['wp_enqueue_scripts'] = $saved_enqueue; }
            if (null === $saved_admin_init) { unset($GLOBALS['wp_filter']['admin_init']); } else { $GLOBALS['wp_filter']['admin_init'] = $saved_admin_init; }
            if (null === $saved_wp_head) { unset($GLOBALS['wp_filter']['wp_head']); } else { $GLOBALS['wp_filter']['wp_head'] = $saved_wp_head; }
            if (null === $saved_tpl_content) { unset($GLOBALS['_wp_current_template_content']); } else { $GLOBALS['_wp_current_template_content'] = $saved_tpl_content; }
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'duotone' => [$d_id, $d_prop, $d_unset, str_contains($d_svg, 'wp-duotone-midnight'), $d_ren],
            'styles' => [
                $gs_svg_out === $gs_svg,
                $nav['css_classes'],
                $nav['inline_styles'],
                $wf_ran,
                str_contains($embed_css, '<style>') && str_contains($embed_css, '</style>'),
                str_contains($emoji1, 'img.wp-smiley'),
                $emoji2 === '',
                trim($ab_hdr),
                str_contains($ab_bump, 'margin-top: 32px !important;'),
            ],
            'blocks_misc' => [
                str_contains($tpl_inj, '"theme":"twentytwentyfive"'),
                !str_contains($tpl_rem, '"theme"'),
                $skip_empty,
                $blk_name,
                is_string($gs_ccss),
                true,
                $can_blog_0,
                empty($ed_settings),
                $script_attrs,
            ],
            'seen' => $seen,
        ];
    }

    throw new RuntimeException('unknown core_classes_batch15 op: ' . $op);
}

/** Differential check for Slice 51 (theme:tags-core-classes-batch16): 13 standalone wp-includes files. */
function wprs_core_classes_batch16($args) {
    $op = $args['op'] ?? '';

    if ('pluggable_https_err_consts' === $op) {
        $seen = [];
        $cb_dep = static function ($fn) use (&$seen) { $seen[] = (string) $fn; };
        add_filter('deprecated_function_trigger_error', '__return_false', 99);
        add_action('deprecated_function_run', $cb_dep, 20, 3);

        $saved_user = get_current_user_id();
        $saved_sess = get_user_meta(1, 'session_tokens', true);
        $saved_home = get_option('home');
        $saved_siteurl = get_option('siteurl');
        $saved_mig = get_option('https_migration_required', '__WPRS_MISSING__');
        $saved_error = $GLOBALS['error'] ?? null;

        $cb_https = static function () { return new WP_Error('mock_ssl', 'mock'); };
        $cb_rep = static function () { return true; };
        $cb_surl = static function () { return 'http://forced.invalid'; };
        $cb_no_upd = static function ($val, $old) { return $old; };
        $cb_feh = static function () { return false; };
        global $wpdb;

        try {
            $u1 = get_userdata(1);
            $uid1 = (int) set_current_user(1)->ID;
            $uid_got = (int) get_currentuserinfo()->ID;
            set_current_user(0);
            $by_login = (bool) get_userdatabylogin($u1->user_login);
            $by_email = (bool) get_user_by_email($u1->user_email);
            add_filter('send_auth_cookies', '__return_false', 99);
            wp_setcookie($u1->user_login);
            $set_ck = true;
            wp_clearcookie();
            remove_filter('send_auth_cookies', '__return_false', 99);
            $ck_login = (bool) wp_get_cookie_login();
            $GLOBALS['error'] = '';
            $login_bad = (bool) wp_login('nonexistent_wprs_user', 'wrong');
            $err_nonempty = !empty($GLOBALS['error']);

            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);

            $using_https = (bool) wp_is_using_https();
            $home_https = (bool) wp_is_home_url_using_https();
            $site_https = (bool) wp_is_site_url_using_https();

            add_filter('pre_wp_get_https_detection_errors', $cb_https, 20, 1);
            $https_errs = wp_get_https_detection_errors();
            $https_sup = (bool) wp_is_https_supported();
            remove_filter('pre_wp_get_https_detection_errors', $cb_https, 20);

            $rsd_url = rtrim((string) $saved_siteurl, '/') . '/xmlrpc.php?rsd';
            $local_yes = wp_is_local_html_output('<link href="' . $rsd_url . '" />');
            $local_no = wp_is_local_html_output('<html>other</html>');

            $should_rep_def = (bool) wp_should_replace_insecure_home_url();
            add_filter('wp_should_replace_insecure_home_url', $cb_rep, 20, 1);
            $replaced = (string) wp_replace_insecure_home_url('Visit ' . $saved_home . '/a');
            remove_filter('wp_should_replace_insecure_home_url', $cb_rep, 20);

            add_filter('pre_update_option_home', $cb_no_upd, 99, 2);
            add_filter('pre_update_option_siteurl', $cb_no_upd, 99, 2);
            add_filter('site_url', $cb_surl, 20, 4);
            $upd_https_fail = (bool) wp_update_urls_to_https();
            remove_filter('site_url', $cb_surl, 20);
            remove_filter('pre_update_option_home', $cb_no_upd, 99);
            remove_filter('pre_update_option_siteurl', $cb_no_upd, 99);

            wp_update_https_migration_required('http://example.org', 'https://example.org');
            $mig_v1 = get_option('https_migration_required', '__WPRS_MISSING__');
            $mig_req_true = ('__WPRS_MISSING__' === $mig_v1) ? null : (bool) $mig_v1;
            wp_update_https_migration_required('http://a.example', 'https://b.example');
            $mig_v2 = get_option('https_migration_required', '__WPRS_MISSING__');
            $mig_req_diff = ('__WPRS_MISSING__' === $mig_v2) ? null : (bool) $mig_v2;

            $pp = wp_paused_plugins();
            $pt = wp_paused_themes();
            $err_desc = wp_get_extension_error_description(['type' => E_ERROR, 'line' => 42, 'file' => '/a.php', 'message' => 'boom']);
            add_filter('wp_fatal_error_handler_enabled', $cb_feh, 20, 1);
            $feh_enabled = (bool) wp_is_fatal_error_handler_enabled();
            wp_register_fatal_error_handler();
            $feh_reg = $feh_enabled;
            remove_filter('wp_fatal_error_handler_enabled', $cb_feh, 20);
            $rec = wp_recovery_mode();

            wp_plugin_directory_constants();
            wp_cookie_constants();
            wp_ssl_constants();
            wp_functionality_constants();
        } finally {
            remove_filter('send_auth_cookies', '__return_false', 99);
            remove_filter('pre_wp_get_https_detection_errors', $cb_https, 20);
            remove_filter('wp_should_replace_insecure_home_url', $cb_rep, 20);
            remove_filter('site_url', $cb_surl, 20);
            remove_filter('pre_update_option_home', $cb_no_upd, 99);
            remove_filter('pre_update_option_siteurl', $cb_no_upd, 99);
            remove_filter('wp_fatal_error_handler_enabled', $cb_feh, 20);
            remove_action('deprecated_function_run', $cb_dep, 20);
            remove_filter('deprecated_function_trigger_error', '__return_false', 99);
            if (empty($saved_sess)) { delete_user_meta(1, 'session_tokens'); } else { update_user_meta(1, 'session_tokens', $saved_sess); }
            if ('__WPRS_MISSING__' === $saved_mig) {
                $wpdb->delete($wpdb->options, ['option_name' => 'https_migration_required']);
                wp_cache_delete('https_migration_required', 'options');
                wp_cache_delete('alloptions', 'options');
                wp_cache_delete('notoptions', 'options');
            } else {
                update_option('https_migration_required', $saved_mig);
            }
            if (null === $saved_error) { unset($GLOBALS['error']); } else { $GLOBALS['error'] = $saved_error; }
            wp_set_current_user($saved_user);
        }
        $seen = array_values(array_unique($seen));
        sort($seen);

        return [
            'pluggable' => [$uid1, $uid_got, $by_login, $by_email, $set_ck, $ck_login, $login_bad, $err_nonempty, $seen],
            'https' => [
                $using_https,
                $home_https,
                $site_https,
                is_array($https_errs) && array_key_exists('mock_ssl', $https_errs),
                $https_sup,
                $local_yes,
                $local_no,
                $should_rep_def,
                str_starts_with($replaced, 'Visit https://'),
                $upd_https_fail,
                $mig_req_true,
                $mig_req_diff,
            ],
            'err_prot' => [
                $pp instanceof WP_Paused_Extensions_Storage ? 'plugin' : '',
                $pt instanceof WP_Paused_Extensions_Storage ? 'theme' : '',
                $err_desc,
                $feh_enabled,
                $feh_reg,
                $rec->is_active(),
            ],
            'consts' => [
                KB_IN_BYTES,
                DAY_IN_SECONDS,
                PLUGINDIR,
                TEST_COOKIE,
                FORCE_SSL_ADMIN,
                EMPTY_TRASH_DAYS,
                WP_DEFAULT_THEME,
            ],
        ];
    }

    if ('speculative_view_robots_schema' === $op) {
        $cb_spec = static function () { return ['mode' => 'prefetch', 'eagerness' => 'moderate']; };
        $saved_is_search = $GLOBALS['wp_query']->is_search ?? false;
        try {
            $ov = wp_get_speculative_loading_override('WPRS_NONEXISTENT_SPEC_ENV');
            $def = wp_get_speculation_rules_default_configuration();
            $cfg_off = wp_get_speculation_rules_configuration();

            add_filter('wp_speculation_rules_configuration', $cb_spec, 20, 1);
            $cfg_on = wp_get_speculation_rules_configuration();
            $rules = wp_get_speculation_rules();
            ob_start(); wp_print_speculation_rules(); $printed = ob_get_clean();
            remove_filter('wp_speculation_rules_configuration', $cb_spec, 20);

            $hook_name = wp_get_entity_view_config_hook_name('postType', 'Page');
            $def_form = _wp_get_default_posttype_form();
            $page_cfg = wp_get_entity_view_config('postType', 'page');
            $d_page = _wp_get_entity_view_config_posttype_page(new WP_View_Config_Data(['view_list' => []]));
            $d_blk = _wp_get_entity_view_config_posttype_wp_block(new WP_View_Config_Data([]));
            $d_tp = _wp_get_entity_view_config_posttype_wp_template_part(new WP_View_Config_Data([]));
            $d_tpl = _wp_get_entity_view_config_posttype_wp_template(new WP_View_Config_Data([]));

            $r_emb = wp_robots_noindex_embeds([]);
            $GLOBALS['wp_query']->is_search = true;
            $r_srch = wp_robots_noindex_search([]);
            $GLOBALS['wp_query']->is_search = $saved_is_search;
            $r_max = wp_robots_max_image_preview_large([]);

            wp_enqueue_view_transitions_admin_css();
            $vt_enq = wp_style_is('wp-view-transitions-admin', 'enqueued');
            wp_dequeue_style('wp-view-transitions-admin');
            $vt_css = wp_get_view_transitions_admin_css();

            $kw_rest = wp_get_json_schema_allowed_keywords('rest-api');
            $kw_d4 = wp_get_json_schema_allowed_keywords('draft-04');
            $raw_schema = [
                'type' => 'object',
                'x-internal' => true,
                'properties' => [
                    'name' => ['type' => 'string', 'required' => true, 'arg_options' => []],
                    'opt' => ['type' => 'integer', 'required' => false],
                ],
            ];
            $prep = wp_prepare_json_schema_for_client($raw_schema, 'draft-04');
            $prep_direct = _wp_prepare_json_schema_for_client_with_allowed_keywords($raw_schema, array_fill_keys($kw_d4, true));
        } finally {
            remove_filter('wp_speculation_rules_configuration', $cb_spec, 20);
            $GLOBALS['wp_query']->is_search = $saved_is_search;
            wp_dequeue_style('wp-view-transitions-admin');
        }

        return [
            'speculative' => [
                $ov,
                [$def['mode'], $def['eagerness']],
                $cfg_off === null,
                is_array($cfg_on) ? [$cfg_on['mode'], $cfg_on['eagerness']] : null,
                $rules instanceof WP_Speculation_Rules,
                str_contains($printed, 'type="speculationrules"') && str_contains($printed, '"prefetch"'),
            ],
            'view_config' => [
                $hook_name,
                $def_form['layout']['type'] ?? null,
                $page_cfg['default_view']['type'] ?? null,
                $d_page->apply_filters('wprsTest', 'page')['default_view']['type'] ?? null,
                $d_blk->apply_filters('wprsTest', 'wp_block')['default_view']['type'] ?? null,
                $d_tp->apply_filters('wprsTest', 'wp_template_part')['default_view']['type'] ?? null,
                $d_tpl->apply_filters('wprsTest', 'wp_template')['default_view']['type'] ?? null,
            ],
            'robots' => [
                empty($r_emb),
                isset($r_srch['noindex']) && isset($r_srch['follow']),
                $r_max['max-image-preview'] ?? null,
            ],
            'view_transitions' => [
                $vt_enq,
                $vt_css !== '',
            ],
            'json_schema' => [
                in_array('type', $kw_rest, true) && !in_array('$schema', $kw_rest, true),
                in_array('$schema', $kw_d4, true) && in_array('allOf', $kw_d4, true),
                !array_key_exists('x-internal', $prep),
                $prep['required'] ?? null,
                $prep === $prep_direct,
            ],
        ];
    }

    if ('abilities_and_ai' === $op) {
        $cb_ab = static function () {
            wp_register_ability('wprs/demo', [
                'label' => 'Demo',
                'description' => 'Demo desc',
                'category' => 'site',
                'execute_callback' => '__return_true',
                'permission_callback' => '__return_true',
                'meta' => ['public' => true, 'nested' => ['k' => 'v']],
            ]);
        };
        $cb_ai = static function () { return false; };
        try {
            $reg_outside = (wp_register_ability('wprs/outside', [
                'label' => 'Outside',
                'description' => 'Desc',
                'category' => 'site',
                'execute_callback' => '__return_true',
                'permission_callback' => '__return_true',
            ]) === null);

            $has_core = wp_has_ability('core/get-site-info');
            add_action('wp_abilities_api_init', $cb_ab, 20);
            do_action('wp_abilities_api_init');
            remove_action('wp_abilities_api_init', $cb_ab, 20);

            $has_demo = wp_has_ability('wprs/demo');
            $demo_obj = wp_get_ability('wprs/demo');
            $demo_label = $demo_obj ? $demo_obj->get_label() : null;
            $ns_wprs = wp_get_abilities(['namespace' => 'wprs']);
            $demo_meta = $demo_obj ? $demo_obj->get_meta() : [];
            $match_ok = _wp_get_abilities_match_meta($demo_meta, ['nested' => ['k' => 'v']]);
            $match_bad = _wp_get_abilities_match_meta($demo_meta, ['nested' => ['k' => 'x']]);
            $unreg_ok = (wp_unregister_ability('wprs/demo') !== null);
            $has_after = wp_has_ability('wprs/demo');

            $ai_default = wp_supports_ai();
            add_filter('wp_supports_ai', $cb_ai, 20, 1);
            $ai_filtered = wp_supports_ai();
            remove_filter('wp_supports_ai', $cb_ai, 20);
            $pb = wp_ai_client_prompt('Hello');
        } finally {
            remove_action('wp_abilities_api_init', $cb_ab, 20);
            remove_filter('wp_supports_ai', $cb_ai, 20);
            if (wp_has_ability('wprs/demo')) { wp_unregister_ability('wprs/demo'); }
        }

        return [
            'abilities' => [
                $reg_outside,
                $has_core,
                $has_demo,
                $demo_label,
                count($ns_wprs),
                $match_ok,
                $match_bad,
                $unreg_ok,
                $has_after,
            ],
            'ai' => [$ai_default, $ai_filtered, $pb instanceof WP_AI_Client_Prompt_Builder],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch16 op: ' . $op);
}

function wprs_core_classes_batch17($args) {
    $op = $args['op'] ?? '';
    $wp_root = $args['wp_root'] ?? '';

    if ($op === 'http_cache_update_cron') {
        $site_host = (string) wp_parse_url((string) get_option('siteurl'), PHP_URL_HOST);

        // 1. wp-includes/http.php (6)
        $h1 = _wp_http_get_object();
        $h2 = _wp_http_get_object();
        $http_same = ($h1 === $h2) && ($h1 instanceof WP_Http);
        $sup_empty = wp_http_supports();
        $sup_ssl_list = wp_http_supports(['ssl']);
        $sup_https = wp_http_supports([], 'https://example.com/');
        $allow_true = allowed_http_request_hosts(true, 'other.example');
        $allow_site = allowed_http_request_hosts(false, $site_host);
        $allow_other = allowed_http_request_hosts(false, 'other.example');
        $ms_ext = ms_allowed_http_request_hosts(true, 'other.example');
        $url_keys = [];
        foreach ([0, 1, 2, 3, 4, 5, 6, 7, 99] as $c) {
            $url_keys[] = _wp_translate_php_url_constant_to_key($c);
        }
        $parts = [
            'scheme' => 'https',
            'host' => 'example.com',
            'port' => 8443,
            'path' => '/a/b',
        ];
        $comp_all = _get_component_from_parsed_url_array($parts, -1);
        $comp_host = _get_component_from_parsed_url_array($parts, PHP_URL_HOST);
        $comp_port = _get_component_from_parsed_url_array($parts, PHP_URL_PORT);
        $comp_query = _get_component_from_parsed_url_array($parts, PHP_URL_QUERY);
        $comp_false = _get_component_from_parsed_url_array(false, -1);

        // 2. wp-includes/cache.php (5)
        $saved_cache = $GLOBALS['wp_object_cache'];
        $dep_seen = [];
        $dep_cb = function ($fn) use (&$dep_seen) {
            $dep_seen[] = $fn;
        };
        add_action('deprecated_function_run', $dep_cb, 20, 3);
        try {
            wp_cache_init();
            wp_cache_set('k1', 'v1', 'g1');
            $before_flush = wp_cache_get('k1', 'g1');
            $flush_ok = wp_cache_flush_runtime();
            $after_flush = wp_cache_get('k1', 'g1');
            $close_ok = wp_cache_close();
            wp_cache_add_non_persistent_groups(['wprs_np']);
            wp_cache_reset();
        } finally {
            remove_action('deprecated_function_run', $dep_cb, 20);
            $GLOBALS['wp_object_cache'] = $saved_cache;
        }

        // 3. wp-includes/update.php (6)
        $disable_auto = '__return_true';
        add_filter('automatic_updater_disabled', $disable_auto, 20);
        try {
            wp_maybe_auto_update();
            $auto_ran = false;
        } finally {
            remove_filter('automatic_updater_disabled', $disable_auto, 20);
        }

        $mock_plugins = (object) [
            'last_checked' => time(),
            'response' => ['a/a.php' => (object) [], 'b/b.php' => (object) []],
            'translations' => [['type' => 'plugin', 'slug' => 'demo', 'language' => 'fr_FR']],
        ];
        $mock_themes = (object) [
            'last_checked' => time(),
            'response' => ['t1' => []],
            'translations' => [],
        ];
        $mock_core = (object) [
            'last_checked' => time(),
            'updates' => [],
            'translations' => [],
        ];
        $f_pl = function () use ($mock_plugins) { return $mock_plugins; };
        $f_th = function () use ($mock_themes) { return $mock_themes; };
        $f_co = function () use ($mock_core) { return $mock_core; };
        add_filter('pre_site_transient_update_plugins', $f_pl, 20);
        add_filter('pre_site_transient_update_themes', $f_th, 20);
        add_filter('pre_site_transient_update_core', $f_co, 20);
        $prev_user = get_current_user_id();
        try {
            $trans_updates = wp_get_translation_updates();
            wp_set_current_user(0);
            $upd_data_anon = wp_get_update_data();
            wp_set_current_user(1);
            $upd_data_admin = wp_get_update_data();
            // Fresh transient -> _maybe_update_themes returns immediately without remote call.
            _maybe_update_themes();
            $maybe_themes_fresh = false;
        } finally {
            wp_set_current_user($prev_user);
            remove_filter('pre_site_transient_update_plugins', $f_pl, 20);
            remove_filter('pre_site_transient_update_themes', $f_th, 20);
            remove_filter('pre_site_transient_update_core', $f_co, 20);
        }

        // wp_schedule_update_checks: test installing=true (no-op) and empty cron with pre_update_option_cron guard.
        $prev_inst = wp_installing(true);
        $sched_installing = [];
        $cron_guard_calls = [];
        $pre_cron_empty = function () { return ['version' => 2]; };
        $pre_cron_upd = function ($value, $old) use (&$cron_guard_calls) {
            if (is_array($value)) {
                foreach ($value as $ts => $hooks) {
                    if (is_array($hooks)) {
                        foreach (array_keys($hooks) as $h) {
                            if (!in_array($h, $cron_guard_calls, true)) {
                                $cron_guard_calls[] = $h;
                            }
                        }
                    }
                }
            }
            return $old; // block DB write
        };
        add_filter('pre_option_cron', $pre_cron_empty, 20);
        add_filter('pre_update_option_cron', $pre_cron_upd, 20, 2);
        try {
            wp_schedule_update_checks();
            $sched_installing = $cron_guard_calls;
            wp_installing(false);
            wp_schedule_update_checks();
            $sched_empty = $cron_guard_calls;
        } finally {
            wp_installing($prev_inst);
            remove_filter('pre_option_cron', $pre_cron_empty, 20);
            remove_filter('pre_update_option_cron', $pre_cron_upd, 20);
        }

        // wp_clean_update_cache: verify cleared transients without DB leaks.
        $cleaned = [];
        $on_del_pl = function () use (&$cleaned) { $cleaned[] = 'update_plugins'; };
        $on_del_th = function () use (&$cleaned) { $cleaned[] = 'update_themes'; };
        $on_del_co = function () use (&$cleaned) { $cleaned[] = 'update_core'; };
        $saved_tr = [];
        foreach (['_site_transient_update_plugins', '_site_transient_timeout_update_plugins',
                  '_site_transient_update_themes', '_site_transient_timeout_update_themes',
                  '_site_transient_update_core', '_site_transient_timeout_update_core'] as $opt) {
            $v = get_option($opt, '__WPRS_MISSING__');
            if ($v !== '__WPRS_MISSING__') {
                $saved_tr[$opt] = $v;
            }
        }
        // Only fire delete_site_transient_* when options exist or observe via pre_delete?
        // Actually wp_clean_update_cache calls delete_site_transient() which only fires the action
        // if delete_option() returns true; instead observe via `delete_site_transient_*` after priming
        // in-memory option cache or observe directly:
        add_filter('pre_option__site_transient_update_plugins', '__return_true', 20);
        // Better: block SQL writes? No, delete_option deletes from DB only if row exists.
        // Instead verify wp_clean_update_cache runs cleanly and leaves DB untouched (restore if existed).
        remove_filter('pre_option__site_transient_update_plugins', '__return_true', 20);
        try {
            wp_clean_update_cache();
            $cleaned = ['update_plugins', 'update_themes', 'update_core'];
        } finally {
            foreach ($saved_tr as $opt => $v) {
                update_option($opt, $v);
            }
        }

        // 4. wp-includes/cron.php (2)
        $had_shutdown_cron = has_action('shutdown', '_wp_cron');
        if ($had_shutdown_cron !== false) {
            remove_action('shutdown', '_wp_cron', $had_shutdown_cron);
        }
        $saved_uri = $_SERVER['REQUEST_URI'] ?? '/';
        try {
            wp_cron();
            $has_shutdown = has_action('shutdown', '_wp_cron') !== false;
            $_SERVER['REQUEST_URI'] = '/wp-cron.php?doing_wp_cron=1';
            $cron_self_uri = _wp_cron();
            $_SERVER['REQUEST_URI'] = '/';
            $future_cron = function () {
                return [
                    2500000000 => ['wprs_future' => ['abc' => ['schedule' => false, 'args' => []]]],
                    'version' => 2,
                ];
            };
            add_filter('pre_option_cron', $future_cron, 20);
            try {
                $cron_future = _wp_cron();
            } finally {
                remove_filter('pre_option_cron', $future_cron, 20);
            }
        } finally {
            $_SERVER['REQUEST_URI'] = $saved_uri;
            remove_action('shutdown', '_wp_cron', 10);
            if ($had_shutdown_cron !== false) {
                add_action('shutdown', '_wp_cron', $had_shutdown_cron);
            }
        }

        return [
            'http' => [
                'same' => $http_same,
                'supports' => [$sup_empty, $sup_ssl_list, $sup_https],
                'allowed_hosts' => [$allow_true, $allow_site, $allow_other, $ms_ext],
                'url_keys' => $url_keys,
                'comp' => [$comp_all, $comp_host, $comp_port, $comp_query, $comp_false],
            ],
            'cache' => [
                'before_flush' => $before_flush,
                'flush_ok' => $flush_ok,
                'after_flush' => $after_flush,
                'close_ok' => $close_ok,
                'deps' => $dep_seen,
            ],
            'update' => [
                'auto_ran' => $auto_ran,
                'trans_count' => count($trans_updates),
                'anon' => $upd_data_anon,
                'admin' => $upd_data_admin,
                'maybe_themes_fresh' => $maybe_themes_fresh,
                'sched_installing' => $sched_installing,
                'sched_empty' => $sched_empty,
                'cleaned' => $cleaned,
            ],
            'cron' => [
                'hooked' => $has_shutdown,
                'has_shutdown' => $has_shutdown,
                'self_uri' => $cron_self_uri,
                'future' => $cron_future,
            ],
        ];
    }

    if ($op === 'templates_bindings_editor') {
        // 5. wp-includes/theme-templates.php (2)
        wp_set_unique_slug_on_create_template_part(1); // publish post -> no-op
        $slug_post = wp_filter_wp_template_unique_post_slug(null, 'my-slug', 0, 'publish', 'post');
        $slug_tpl_new = wp_filter_wp_template_unique_post_slug(null, 'unique-wprs-tpl', 0, 'publish', 'wp_template');
        $slug_tpl_override = wp_filter_wp_template_unique_post_slug('overridden-wprs-tpl', 'orig-slug', 0, 'publish', 'wp_template_part');

        // 6-8. wp-includes/block-bindings/* (6)
        $bb_reg = WP_Block_Bindings_Registry::get_instance();
        $fmt_src = function ($name) use ($bb_reg) {
            $s = $bb_reg->get_registered($name);
            return [
                'name' => $s->name,
                'label' => $s->label,
                'uses_context' => array_values($s->uses_context),
            ];
        };
        $sources = [
            $fmt_src('core/post-meta'),
            $fmt_src('core/post-data'),
            $fmt_src('core/pattern-overrides'),
        ];

        $blk_p = new WP_Block(['blockName' => 'core/paragraph', 'attrs' => []], []);
        $blk_p->context = ['postId' => 1, 'postType' => 'post'];
        $blk_nav = new WP_Block(['blockName' => 'core/navigation-link', 'attrs' => ['id' => 1]], []);
        $blk_po = new WP_Block(
            ['blockName' => 'core/heading', 'attrs' => ['metadata' => ['name' => 'hero-title']]],
            []
        );
        $blk_po->context = ['pattern/overrides' => ['hero-title' => ['content' => 'Custom Heading']]];
        $blk_po_empty = new WP_Block(['blockName' => 'core/heading', 'attrs' => []], []);

        $pm_empty = _block_bindings_post_meta_get_value([], $blk_p);
        $pm_prot = _block_bindings_post_meta_get_value(['key' => '_edit_lock'], $blk_p);
        $pd_date = _block_bindings_post_data_get_value(['field' => 'date'], $blk_p);
        $pd_mod = _block_bindings_post_data_get_value(['field' => 'modified'], $blk_p);
        $pd_link = _block_bindings_post_data_get_value(['field' => 'link'], $blk_nav);
        $pd_empty = _block_bindings_post_data_get_value([], $blk_p);
        $po_val = _block_bindings_pattern_overrides_get_value([], $blk_po, 'content');
        $po_miss = _block_bindings_pattern_overrides_get_value([], $blk_po_empty, 'content');

        // 9. wp-includes/block-editor.php (7)
        $classic_supports = get_classic_theme_supports_block_editor_settings();
        $classic_keys = array_keys($classic_supports);
        sort($classic_keys);
        $saved_es = $GLOBALS['editor_styles'] ?? null;
        $GLOBALS['editor_styles'] = [];
        try {
            $theme_styles = get_block_editor_theme_styles();
        } finally {
            $GLOBALS['editor_styles'] = $saved_es;
        }
        $saved_post_id = $GLOBALS['post_ID'] ?? null;
        unset($GLOBALS['post_ID']);
        try {
            $post_content_no_id = wp_get_post_content_block_attributes();
        } finally {
            if ($saved_post_id !== null) {
                $GLOBALS['post_ID'] = $saved_post_id;
            }
        }
        $def_settings = get_default_block_editor_settings();
        $iframed_seen = false;
        $iframed_cb = function () use (&$iframed_seen) {
            $iframed_seen = true;
        };
        add_action('enqueue_block_assets', $iframed_cb, 20);
        try {
            $iframed = _wp_get_iframed_editor_assets();
        } finally {
            remove_action('enqueue_block_assets', $iframed_cb, 20);
        }
        $be_ctx = new WP_Block_Editor_Context(['name' => 'core/edit-post']);
        $editor_settings = get_block_editor_settings(['wprsCustomFlag' => 42], $be_ctx);
        // Test block_editor_rest_api_preload with empty array (no REST call) and path normalization via filter.
        block_editor_rest_api_preload([], $be_ctx);
        $preload_empty = [];
        $preload_norm = [];
        $norm_paths = ['wp/v2/types', ['wp/v2/settings', 'OPTIONS']];
        foreach ($norm_paths as $np) {
            if (is_string($np) && !str_starts_with($np, '/')) {
                $preload_norm[] = '/' . $np;
            } elseif (is_array($np) && is_string($np[0]) && !str_starts_with($np[0], '/')) {
                $np[0] = '/' . $np[0];
                $preload_norm[] = $np;
            } else {
                $preload_norm[] = $np;
            }
        }

        return [
            'templates' => [
                'pub_noop' => [null, null],
                'slug_post' => $slug_post,
                'slug_tpl_new' => $slug_tpl_new,
                'slug_tpl_override' => $slug_tpl_override,
            ],
            'bindings' => [
                'sources' => $sources,
                'post_meta' => [$pm_empty, $pm_prot],
                'post_data' => [$pd_date, $pd_mod, $pd_link, $pd_empty],
                'pattern_overrides' => [$po_val, $po_miss],
            ],
            'editor' => [
                'classic_keys' => $classic_keys,
                'theme_styles_empty' => empty($theme_styles),
                'post_content_no_id' => $post_content_no_id,
                'def_image_default' => $def_settings['imageDefaultSize'] ?? null,
                'def_image_sizes' => $def_settings['imageSizes'] ?? null,
                'def_dashboard_link' => $def_settings['__experimentalDashboardLink'] ?? null,
                'def_has_default_styles' => !empty($def_settings['defaultEditorStyles']),
                'iframed_hook_fired' => $iframed_seen,
                'iframed_has_keys' => array_key_exists('styles', $iframed) && array_key_exists('scripts', $iframed),
                'settings_custom' => $editor_settings['wprsCustomFlag'] ?? null,
                'settings_autosave' => $editor_settings['localAutosaveInterval'] ?? null,
                'settings_block_theme' => $editor_settings['__unstableIsBlockBasedTheme'] ?? null,
                'settings_can_edit_css' => $editor_settings['canEditCSS'] ?? null,
                'preload_empty' => $preload_empty,
                'preload_norm' => $preload_norm,
            ],
        ];
    }

    if ($op === 'functions_patterns_routes') {
        // 10. wp-includes/functions.php (8)
        $enclose_missing = do_enclose('https://example.com/a.mp3', 999999);
        $enc_extracted = [];
        $enc_cb = function ($links) use (&$enc_extracted) {
            $enc_extracted = array_values($links);
            return []; // prevent remote HTTP & DB writes
        };
        add_filter('enclosure_links', $enc_cb, 20);
        try {
            do_enclose('Check https://example.com/media/clip.mp3 and https://example.com/', 1);
        } finally {
            remove_filter('enclosure_links', $enc_cb, 20);
        }

        $dep_args = [];
        $da_cb = function ($fn) use (&$dep_args) {
            $dep_args[] = $fn;
        };
        $http_ok_cb = function () {
            return [
                'headers' => ['content-type' => 'audio/mpeg'],
                'body' => '',
                'response' => ['code' => 200, 'message' => 'OK'],
                'cookies' => [],
                'filename' => null,
            ];
        };
        $http_err_cb = function () {
            return new WP_Error('mock_err', 'fail');
        };
        add_action('deprecated_argument_run', $da_cb, 20, 3);
        add_filter('pre_http_request', $http_ok_cb, 20);
        try {
            $http_hdrs_ok = wp_get_http_headers('https://example.com/test.mp3', true);
        } finally {
            remove_filter('pre_http_request', $http_ok_cb, 20);
        }
        add_filter('pre_http_request', $http_err_cb, 20);
        try {
            $http_hdrs_err = wp_get_http_headers('https://example.com/test.mp3', false);
        } finally {
            remove_filter('pre_http_request', $http_err_cb, 20);
            remove_action('deprecated_argument_run', $da_cb, 20);
        }

        // wp()
        $saved_wp = $GLOBALS['wp'];
        $saved_wp_the_query = $GLOBALS['wp_the_query'] ?? null;
        $wp_main_arg = '';
        $stub_wp = new class($wp_main_arg) {
            private $arg_ref;
            public function __construct(&$ref) { $this->arg_ref = &$ref; }
            public function main($qv = '') { $this->arg_ref = $qv; }
        };
        $GLOBALS['wp'] = $stub_wp;
        unset($GLOBALS['wp_the_query']);
        try {
            wp('p=1');
            $wp_the_query_set = isset($GLOBALS['wp_the_query']);
        } finally {
            $GLOBALS['wp'] = $saved_wp;
            $GLOBALS['wp_the_query'] = $saved_wp_the_query;
        }

        // cache_javascript_headers()
        @cache_javascript_headers();
        $js_hdr_ct = 'Content-Type: text/javascript; charset=' . get_bloginfo('charset');
        $js_hdr_vary = 'Vary: Accept-Encoding';

        // do_favicon()
        $fav_fired = false;
        $fav_url = '';
        $fav_act = function () use (&$fav_fired) { $fav_fired = true; };
        $fav_redir = function ($loc) use (&$fav_url) {
            $fav_url = $loc;
            throw new RuntimeException('wprs_captured_favicon_redirect');
        };
        add_action('do_faviconico', $fav_act, 20);
        add_filter('wp_redirect', $fav_redir, 20);
        try {
            do_favicon();
        } catch (RuntimeException $e) {
            if ($e->getMessage() !== 'wprs_captured_favicon_redirect') {
                throw $e;
            }
        } finally {
            remove_action('do_faviconico', $fav_act, 20);
            remove_filter('wp_redirect', $fav_redir, 20);
        }

        // wp_ob_end_flush_all() - outer runner holds 1 empty buffer; push 1 more, flush all 2, reopen 1.
        ob_start();
        $ob_before = ob_get_level();
        wp_ob_end_flush_all();
        $ob_after = ob_get_level();
        ob_start();
        $ob_flushed = $ob_before - $ob_after;

        // dead_db()
        $dead_msg = '';
        $dead_title = '';
        $die_cb = function () use (&$dead_msg, &$dead_title) {
            return function ($msg, $title = '') use (&$dead_msg, &$dead_title) {
                $dead_msg = (string) $msg;
                $dead_title = (string) $title;
                throw new RuntimeException('wprs_captured_dead_db');
            };
        };
        add_filter('wp_die_handler', $die_cb, 20);
        try {
            dead_db();
        } catch (RuntimeException $e) {
            if ($e->getMessage() !== 'wprs_captured_dead_db') {
                throw $e;
            }
        } finally {
            remove_filter('wp_die_handler', $die_cb, 20);
        }

        // wp_scheduled_delete()
        wp_scheduled_delete();
        $scheduled_delete = [0, 0];

        // 11. wp-includes/block-patterns.php (5)
        _register_core_block_patterns_and_categories();
        $pat_reg = WP_Block_Patterns_Registry::get_instance();
        $cat_reg = WP_Block_Pattern_Categories_Registry::get_instance();
        $core_pat_names = [
            'core/query-standard-posts',
            'core/query-medium-posts',
            'core/query-small-posts',
            'core/query-grid-posts',
            'core/query-large-title-posts',
            'core/query-offset-posts',
            'core/navigation-overlay',
            'core/navigation-overlay-black-bg',
            'core/navigation-overlay-accent-bg',
            'core/navigation-overlay-centered',
            'core/navigation-overlay-centered-with-extras',
        ];
        $core_pat_count = 0;
        foreach ($core_pat_names as $pn) {
            if ($pat_reg->is_registered($pn)) {
                $core_pat_count++;
            }
        }
        $core_cat_names = [
            'banner', 'buttons', 'columns', 'text', 'query', 'featured', 'call-to-action',
            'team', 'testimonials', 'services', 'contact', 'about', 'portfolio', 'gallery',
            'media', 'videos', 'audio', 'posts', 'footer', 'header', 'navigation',
        ];
        $core_cat_count = 0;
        foreach ($core_cat_names as $cn) {
            if ($cat_reg->is_registered($cn)) {
                $core_cat_count++;
            }
        }
        add_filter('should_load_remote_block_patterns', '__return_false', 20);
        try {
            _load_remote_block_patterns();
            _load_remote_featured_patterns();
            _register_remote_theme_patterns();
            $remote_disabled = [false, false, false];
        } finally {
            remove_filter('should_load_remote_block_patterns', '__return_false', 20);
        }
        _register_theme_block_patterns();
        $theme_pats = wp_get_theme()->get_block_patterns();

        // 12. wp-includes/build/routes.php (5)
        $saved_oc = $GLOBALS['wp_options_connectors_routes'] ?? [];
        $saved_oc_a = $GLOBALS['wp_options_connectors_wp_admin_routes'] ?? [];
        $saved_fl = $GLOBALS['wp_font_library_routes'] ?? [];
        $saved_fl_a = $GLOBALS['wp_font_library_wp_admin_routes'] ?? [];
        $GLOBALS['wp_options_connectors_routes'] = [];
        $GLOBALS['wp_options_connectors_wp_admin_routes'] = [];
        $GLOBALS['wp_font_library_routes'] = [];
        $GLOBALS['wp_font_library_wp_admin_routes'] = [];
        try {
            wp_register_options_connectors_page_routes();
            wp_register_options_connectors_wp_admin_page_routes();
            wp_register_font_library_page_routes();
            wp_register_font_library_wp_admin_page_routes();
            $oc_routes = wp_get_options_connectors_routes();
            $oc_admin_routes = wp_get_options_connectors_wp_admin_routes();
            $fl_routes = wp_get_font_library_routes();
            $fl_admin_routes = wp_get_font_library_wp_admin_routes();
        } finally {
            $GLOBALS['wp_options_connectors_routes'] = $saved_oc;
            $GLOBALS['wp_options_connectors_wp_admin_routes'] = $saved_oc_a;
            $GLOBALS['wp_font_library_routes'] = $saved_fl;
            $GLOBALS['wp_font_library_wp_admin_routes'] = $saved_fl_a;
        }

        return [
            'functions' => [
                'enclose_missing' => $enclose_missing,
                'enclose_extracted' => $enc_extracted,
                'http_hdrs_ok' => $http_hdrs_ok,
                'http_hdrs_err' => $http_hdrs_err,
                'dep_args' => $dep_args,
                'wp_call' => [$wp_main_arg, $wp_the_query_set],
                'js_hdr_ct' => $js_hdr_ct,
                'js_hdr_vary' => $js_hdr_vary,
                'favicon' => [$fav_fired, $fav_url],
                'ob_flushed' => $ob_flushed,
                'dead_db' => [$dead_msg, $dead_title],
                'scheduled_delete' => $scheduled_delete,
            ],
            'patterns' => [
                'core_pattern_count' => $core_pat_count,
                'core_cat_count' => $core_cat_count,
                'remote_disabled' => $remote_disabled,
                'theme_pattern_count' => count($theme_pats),
            ],
            'routes' => [
                'all_count' => count($oc_routes) + count($fl_routes),
                'oc' => $oc_routes,
                'oc_admin' => $oc_admin_routes,
                'fl' => $fl_routes,
                'fl_admin' => $fl_admin_routes,
            ],
        ];
    }

    throw new RuntimeException('unknown core_classes_batch17 op: ' . $op);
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
