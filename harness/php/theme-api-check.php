<?php
// theme.php oracle, compared with `wprs theme-api-check`. Each program sets the
// theme options, refreshes the template globals, and replays its calls. File
// system paths are normalised to the notional ABSPATH '/' that wprs uses.
$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$suite = $input['suite'];
$programs = $input['programs'];
add_filter('doing_it_wrong_trigger_error', '__return_false');
remove_all_filters('site_url');
remove_all_filters('home_url');
function wprs_theme_norm($value) {
    if (is_string($value)) {
        return str_replace(untrailingslashit(WP_CONTENT_DIR), '/wp-content', $value);
    }
    if (is_array($value)) { return array_map('wprs_theme_norm', $value); }
    return $value;
}
function wprs_theme_supports_program(array $program): array {
    $GLOBALS['_wp_theme_features'] = [];
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'add':
                $r = add_theme_support($c['feature'], ...$c['args']);
                $r = false === $r ? false : null;
                break;
            case 'remove': $r = remove_theme_support($c['feature']); break;
            case 'current': $r = current_theme_supports($c['feature'], ...$c['args']); break;
            case 'get': $r = get_theme_support($c['feature'], ...$c['args']); break;
            case 'dump': $r = $GLOBALS['_wp_theme_features']; break;
            default: $r = '__skip__';
        }
        $results[] = $r;
    }
    return $results;
}
function wprs_theme_plain($value) {
    if ($value instanceof WP_Error) { return ['error', $value->get_error_code(), $value->get_error_message()]; }
    if (is_object($value)) { return '<callable>'; }
    if (is_array($value)) { return array_map('wprs_theme_plain', $value); }
    return $value;
}
function wprs_theme_features_program(array $program): array {
    $GLOBALS['_wp_registered_theme_features'] = null;
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'initial': create_initial_theme_features(); $r = null; break;
            case 'register': $r = register_theme_feature($c['feature'], $c['args']); break;
            case 'get': $r = get_registered_theme_feature($c['feature']); break;
            case 'all': $r = get_registered_theme_features(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_plain($r);
    }
    return $results;
}
$out = [];
if ('theme-api:features' === $suite) {
    $registered = $GLOBALS['_wp_registered_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_features_program($program); }
    $GLOBALS['_wp_registered_theme_features'] = $registered;
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:supports' === $suite) {
    $features = $GLOBALS['_wp_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_supports_program($program); }
    $GLOBALS['_wp_theme_features'] = $features;
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
$saved = [];
foreach (['template', 'stylesheet', 'siteurl', 'home', 'stylesheet_root', 'template_root'] as $name) {
    $saved[$name] = get_option($name);
}
foreach ($programs as $program) {
    foreach ($program['setup'] as $name => $value) { update_option($name, $value); }
    wp_set_template_globals();
    $results = [];
    foreach ($program['calls'] as $c) {
        switch ($c['fn']) {
            case 'get_stylesheet': $r = get_stylesheet(); break;
            case 'get_template': $r = get_template(); break;
            case 'get_stylesheet_directory': $r = get_stylesheet_directory(); break;
            case 'get_template_directory': $r = get_template_directory(); break;
            case 'get_stylesheet_directory_uri': $r = get_stylesheet_directory_uri(); break;
            case 'get_template_directory_uri': $r = get_template_directory_uri(); break;
            case 'get_stylesheet_uri': $r = get_stylesheet_uri(); break;
            case 'get_locale_stylesheet_uri': $r = get_locale_stylesheet_uri(); break;
            case 'locale_stylesheet': ob_start(); locale_stylesheet(); $r = ob_get_clean(); break;
            case 'get_theme_roots': $r = get_theme_roots(); break;
            case 'get_theme_root': $r = get_theme_root($c['name']); break;
            case 'get_theme_root_uri': $r = get_theme_root_uri($c['name'], $c['root']); break;
            case 'get_raw_theme_root': $r = get_raw_theme_root($c['name'], $c['skip']); break;
            case 'is_child_theme': $r = is_child_theme(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_norm($r);
    }
    $out[] = $results;
}
foreach ($saved as $name => $value) {
    if (false === $value) { delete_option($name); } else { update_option($name, $value); }
}
wp_set_template_globals();
echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
