<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Prints render_control_template_scripts() of the pinned media, text and custom
// HTML widgets. Dismissed pointers, customize preview, unfiltered_html and the allowed tags are
// pinned with filters; the admin URL is fixed.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function mt_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[mt_in($k)] = mt_in($val); }
    return $a;
}

if (!class_exists('WP_Customize_Manager')) { require_once ABSPATH . WPINC . '/class-wp-customize-manager.php'; }
function mt_fake_customize() {
    $ref = new ReflectionClass('WP_Customize_Manager');
    $m = $ref->newInstanceWithoutConstructor();
    $prop = $ref->getProperty('previewing');
    $prop->setAccessible(true);
    $prop->setValue($m, true);
    return $m;
}

function mt_run($in) {
    WP_Widget_Media::reset_default_labels();
    $admin = static fn($url, $path) => 'https://example.test/wp-admin/' . $path;
    add_filter('admin_url', $admin, 10, 2);
    $prev_user = get_current_user_id();
    wp_set_current_user(1);
    $dismissed = mt_in($in['dismissed']);
    $meta = static fn($v, $id, $key) => 'dismissed_wp_pointers' === $key ? $dismissed : $v;
    add_filter('get_user_metadata', $meta, 10, 3);
    $unfiltered = (bool) $in['unfiltered'];
    $caps = static fn($allcaps) => array_merge($allcaps, ['unfiltered_html' => $unfiltered]);
    add_filter('user_has_cap', $caps, 99);
    $keys = mt_in($in['allowed']);
    $allowed = static function ($tags, $context) use ($keys) {
        if ('post' !== $context) { return $tags; }
        return array_fill_keys($keys, []);
    };
    if ('custom_html' === $in['cls']) { add_filter('wp_kses_allowed_html', $allowed, 10, 2); }
    $saved_customize = $GLOBALS['wp_customize'] ?? null;
    $GLOBALS['wp_customize'] = $in['customize'] ? mt_fake_customize() : null;
    ob_start();
    switch ($in['cls']) {
        case 'media_image': (new WP_Widget_Media_Image())->render_control_template_scripts(); break;
        case 'media_gallery': (new WP_Widget_Media_Gallery())->render_control_template_scripts(); break;
        case 'text': WP_Widget_Text::render_control_template_scripts(); break;
        case 'custom_html': WP_Widget_Custom_HTML::render_control_template_scripts(); break;
    }
    $out = ob_get_clean();
    $GLOBALS['wp_customize'] = $saved_customize;
    remove_filter('wp_kses_allowed_html', $allowed, 10);
    remove_filter('user_has_cap', $caps, 99);
    remove_filter('get_user_metadata', $meta, 10);
    wp_set_current_user($prev_user);
    remove_filter('admin_url', $admin, 10);
    WP_Widget_Media::reset_default_labels();
    return ['out' => ['hex' => bin2hex($out)]];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => mt_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/widgets/class-wp-widget-media.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
