<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the pinned embed template helpers against a synthetic query and post.
// URLs are pinned with filters; nothing is written to the database.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function et_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[et_in($k)] = et_in($val); }
    return $a;
}
function et_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, et_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

function et_run($in) {
    $q = new WP_Query();
    $q->is_404 = (bool) $in['is_404'];
    $q->is_embed = (bool) $in['is_embed'];
    $GLOBALS['wp_query'] = $q;
    $p = et_in($in['post']);
    $post = new WP_Post((object) [
        'ID' => $p['id'], 'post_title' => $p['title'], 'post_type' => 'post', 'post_status' => 'publish',
        'comment_count' => $p['comment_count'], 'comment_status' => $p['comment_status'], 'post_password' => '',
        'post_content' => '', 'post_excerpt' => '', 'filter' => 'raw',
    ]);
    $GLOBALS['post'] = $post;
    $saved_excerpt_filters = $GLOBALS['wp_filter']['the_excerpt_embed'] ?? null;
    unset($GLOBALS['wp_filter']['the_excerpt_embed']);
    $cbs = [];
    $add = static function ($hook, $cb, $n = 1, $prio = 10) use (&$cbs) { add_filter($hook, $cb, $prio, $n); $cbs[] = [$hook, $cb, $prio]; };
    $title = $p['title'];
    $add('the_title', static fn() => $title, 2, 11);
    $permalink = et_in($in['permalink']);
    $add('post_link', static fn() => $permalink);
    $add('home_url', static fn($url, $path) => 'https://example.test/' . ltrim($path ?? '', '/'), 2);
    $add('includes_url', static fn($url, $path) => 'https://example.test/wp-includes/' . $path, 2);
    $icons = et_in($in['icons']);
    $add('get_site_icon_url', static fn($url, $size) => $icons[$size] ?? $url, 2);
    $name = et_in($in['name']);
    $add('pre_option_blogname', static fn() => $name);
    if (!empty($in['hook'])) {
        foreach (['the_excerpt_embed', 'embed_site_title_html', 'excerpt_more'] as $h) {
            $add($h, static fn($v) => $v . '<!--' . $h . '-->');
        }
    }
    if (!empty($in['open_filter'])) { $add('comments_open', static fn($open) => 'yes' === $in['open_filter'], 2); }
    $GLOBALS['wp_filter']['get_the_excerpt'] = null; unset($GLOBALS['wp_filter']['get_the_excerpt']);
    $excerpt = et_in($in['excerpt']);
    $add('get_the_excerpt', static fn() => $excerpt, 2);
    $has_action = !empty($in['host_js']);
    remove_action('wp_head', 'wp_oembed_add_host_js');
    if ($has_action) { add_action('wp_head', 'wp_oembed_add_host_js'); }
    wp_dequeue_script('wp-embed');
    $fired = 0;
    add_action('enqueue_embed_scripts', static function () use (&$fired) { ++$fired; });
    $text = et_in($in['text']);
    ob_start();
    switch ($in['fn']) {
        case 'excerpt_more': $ret = wp_embed_excerpt_more($text); break;
        case 'sharing': print_embed_sharing_button(); $ret = null; break;
        case 'comments': print_embed_comments_button(); $ret = null; break;
        case 'excerpt': the_excerpt_embed(); $ret = null; break;
        case 'site_title': the_embed_site_title(); $ret = null; break;
        case 'host_js':
            $ret = wp_maybe_enqueue_oembed_host_js($text);
            $ret = [$ret, wp_script_is('wp-embed', 'enqueued')];
            break;
        case 'noop': $ret = wp_oembed_add_host_js(); break;
        case 'enqueue': enqueue_embed_scripts(); $ret = $fired; break;
        default: $ret = null;
    }
    $out = ob_get_clean();
    foreach ($cbs as [$hook, $cb, $prio]) { remove_filter($hook, $cb, $prio ?? 10); }
    remove_action('wp_head', 'wp_oembed_add_host_js');
    if (null !== $saved_excerpt_filters) { $GLOBALS['wp_filter']['the_excerpt_embed'] = $saved_excerpt_filters; } else { unset($GLOBALS['wp_filter']['the_excerpt_embed']); }
    return ['ret' => et_out($ret), 'out' => et_out($out)];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => et_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/embed.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
