<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pure parts of the pinned embed.php and WP_Embed on a WP_Embed created
// without its constructor (which would hook the_content and friends).
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function em_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[em_in($k)] = em_in($val); }
    return $a;
}
function em_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, em_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}
function em_callback($c) {
    switch ($c['kind']) {
        case 'audio': return 'wp_embed_handler_audio';
        case 'video': return 'wp_embed_handler_video';
        case 'false': return static fn() => false;
        case 'html': $h = em_in($c['html']); return static fn() => $h;
        case 'match': $n = $c['n']; return static fn($m) => $m[$n] ?? '';
        default: return 'wprs_not_a_function';
    }
}
function em_run($function, $in) {
    $hooks = [];
    if (!empty($in['hook'])) {
        foreach ([['embed_defaults', static fn($d) => ['width' => $d['width'] + 1, 'height' => $d['height']]],
                  ['wp_embed_handler_audio', static fn($a) => $a . '<!--a-->'], ['wp_embed_handler_video', static fn($a) => $a . '<!--v-->'],
                  ['embed_handler_html', static fn($h) => $h . '<!--h-->'], ['embed_maybe_make_link', static fn($o) => $o . '<!--m-->']] as [$t, $cb]) {
            add_filter($t, $cb, 10, 4); $hooks[] = [$t, $cb];
        }
    }
    $GLOBALS['content_width'] = isset($in['content_width']) ? em_in($in['content_width']) : null;
    $embed = (new ReflectionClass(WP_Embed::class))->newInstanceWithoutConstructor();
    switch ($function) {
        case 'wp_embed_defaults': $r = em_out(wp_embed_defaults(em_in($in['url']))); break;
        case 'WP_Embed::get_embed_handler_html':
            $out = [];
            foreach ($in['ops'] as $op) {
                switch ($op['op']) {
                    case 'register': wp_embed_register_handler(em_in($op['id']), em_in($op['regex']), em_callback($op['callback']), $op['priority']); break;
                    case 'unregister': wp_embed_unregister_handler(em_in($op['id']), $op['priority']); break;
                    case 'get': $out[] = em_out($GLOBALS['wp_embed']->get_embed_handler_html(em_in($op['attr']), em_in($op['url']))); break;
                    case 'link': $GLOBALS['wp_embed']->linkifunknown = $op['linkify']; $GLOBALS['wp_embed']->return_false_on_fail = $op['rfof']; $out[] = em_out($GLOBALS['wp_embed']->maybe_make_link(em_in($op['url']))); break;
                }
            }
            $r = $out; break;
    }
    foreach ($hooks as [$t, $cb]) { remove_filter($t, $cb, 10); }
    return $r;
}
$saved = $GLOBALS['wp_embed'] ?? null;
$output = [];
foreach ($inputs['cases'] as $case) {
    $GLOBALS['wp_embed'] = (new ReflectionClass(WP_Embed::class))->newInstanceWithoutConstructor();
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => em_run($function, $case['input'])];
}
$GLOBALS['wp_embed'] = $saved;
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => ($function === 'wp_embed_defaults' ? 'wp-includes/embed.php' : 'wp-includes/class-wp-embed.php') . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
