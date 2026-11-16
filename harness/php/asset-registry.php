<?php
// Standalone CLI oracle: exactly the no-op bootstrap used by load-*.php.
// Usage: php harness/php/asset-registry.php /path/to/pinned/wordpress
// Do not invoke with wp eval-file: a fully booted site has different filters.
error_reporting(0);
define('ABSPATH', realpath($argv[1]) . '/');
define('WPINC', 'wp-includes');
define('WP_CONTENT_DIR', ABSPATH . 'wp-content');
require ABSPATH . 'wp-admin/includes/noop.php';
require ABSPATH . WPINC . '/theme.php';
require ABSPATH . WPINC . '/class-wp-theme-json-resolver.php';
require ABSPATH . WPINC . '/global-styles-and-settings.php';
require ABSPATH . WPINC . '/script-loader.php';
require ABSPATH . WPINC . '/version.php';
$scripts = new WP_Scripts();
wp_default_scripts($scripts);
wp_default_packages_vendor($scripts);
wp_default_packages_scripts($scripts);
$styles = new WP_Styles();
wp_default_styles($styles);
$out = ['version' => $wp_version, 'scripts' => [], 'styles' => []];
foreach (['scripts' => $scripts, 'styles' => $styles] as $kind => $registry) {
    foreach ($registry->registered as $handle => $dependency) {
        $out[$kind][$handle] = ['src' => $dependency->src, 'ver' => $dependency->ver,
            'deps' => $dependency->deps, 'args' => $dependency->args, 'extra' => $dependency->extra];
    }
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION), "\n";
