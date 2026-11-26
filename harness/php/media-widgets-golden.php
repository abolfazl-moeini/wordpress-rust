<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Replays operation programs on the pinned media widget classes (constructors,
// label defaults, token lists, video width rewrite), the gallery attribute filter of the text and
// custom HTML widgets and the block widget class names. The class statics are reset per case.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function mw_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[mw_in($k)] = mw_in($val); }
    return $a;
}
function mw_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, mw_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}
function mw_prop($obj, $name) {
    return (function () use ($name) { return $this->$name; })->call($obj);
}
function mw_static($class, $method) {
    $m = new ReflectionMethod($class, $method);
    return $m->invoke(null);
}

function mw_run($in) {
    WP_Widget_Media::reset_default_labels();
    $admin = static fn($url, $path) => 'https://example.test/wp-admin/' . $path;
    add_filter('admin_url', $admin, 10, 2);
    $video_ext = null;
    $results = [];
    foreach ($in['ops'] as $op) {
        $r = null;
        switch ($op['op']) {
            case 'admin':
                if ($admin) { remove_filter('admin_url', $admin, 10); }
                $base = mw_in($op['base']);
                $admin = static fn($url, $path) => $base . $path;
                add_filter('admin_url', $admin, 10, 2);
                break;
            case 'video_ext':
                if ($video_ext) { remove_filter('wp_video_extensions', $video_ext, 10); $video_ext = null; }
                if (null !== $op['list']) {
                    $list = mw_in($op['list']);
                    $video_ext = static fn() => $list;
                    add_filter('wp_video_extensions', $video_ext, 10);
                }
                break;
            case 'reset': WP_Widget_Media::reset_default_labels(); break;
            case 'ctor':
                $class = ['audio' => 'WP_Widget_Media_Audio', 'image' => 'WP_Widget_Media_Image', 'video' => 'WP_Widget_Media_Video', 'gallery' => 'WP_Widget_Media_Gallery'][$op['cls']];
                $w = new $class();
                $r = mw_out(['id_base' => $w->id_base, 'name' => $w->name, 'widget_options' => $w->widget_options, 'control_options' => $w->control_options, 'l10n' => $w->l10n]);
                break;
            case 'desc': $r = mw_out(mw_static('WP_Widget_Media', 'get_default_description')); break;
            case 'l10n_defaults': $r = mw_out(mw_static('WP_Widget_Media', 'get_l10n_defaults')); break;
            case 'token_list':
                $w = new WP_Widget_Media_Image();
                $r = mw_out($w->sanitize_token_list(mw_in($op['value'])));
                break;
            case 'inject':
                if ('video' === $op['cls']) { $w = new WP_Widget_Media_Video(); $r = mw_out($w->inject_video_max_width_style(mw_in($op['html']))); }
                else { $w = new WP_Widget_Text(); $r = mw_out($w->inject_video_max_width_style([mw_in($op['html'])])); }
                break;
            case 'gallery':
                $GLOBALS['wp_query'] = new WP_Query();
                $GLOBALS['wp_query']->is_singular = (bool) $op['singular'];
                $w = 'text' === $op['cls'] ? new WP_Widget_Text() : new WP_Widget_Custom_HTML();
                $r = mw_out($w->_filter_gallery_shortcode_attrs(mw_in($op['attrs'])));
                break;
            case 'classname':
                $cb = null;
                if (!empty($op['filter'])) { $cb = static fn($c, $n) => $c . ' [' . var_export($n, true) . ']'; add_filter('widget_block_dynamic_classname', $cb, 10, 2); }
                $w = new WP_Widget_Block();
                $m = new ReflectionMethod($w, 'get_dynamic_classname');
                $r = mw_out($m->invoke($w, mw_in($op['content'])));
                if ($cb) { remove_filter('widget_block_dynamic_classname', $cb, 10); }
                break;
            case 'wide':
                $w = new WP_Widget_Block();
                $r = mw_out($w->set_is_wide_widget_in_customizer(mw_in($op['is_wide']), mw_in($op['id'])));
                break;
        }
        $results[] = $r;
    }
    if ($admin) { remove_filter('admin_url', $admin, 10); }
    if ($video_ext) { remove_filter('wp_video_extensions', $video_ext, 10); }
    WP_Widget_Media::reset_default_labels();
    return ['results' => $results];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => mw_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/widgets/class-wp-widget-media.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
