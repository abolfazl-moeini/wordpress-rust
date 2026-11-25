<?php
// theme.php oracle, compared with `wprs theme-api-check`. Each program sets the
// theme options, refreshes the template globals, and replays its calls. File
// system paths are normalised to the notional ABSPATH '/' that wprs uses.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
remove_all_filters('site_url');
remove_all_filters('home_url');
function wprs_theme_norm($value) {
    if (is_string($value)) {
        return str_replace(untrailingslashit(WP_CONTENT_DIR), '/wp-content', $value);
    }
    if (is_array($value)) { return array_map('wprs_theme_norm', $value); }
    return $value;
}
$out = [];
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
