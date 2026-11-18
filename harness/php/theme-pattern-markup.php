<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Writes the markup each bundled block theme pattern file
// outputs, as the patterns registry loads it (WP_Block_Patterns_Registry::
// get_content), with get_template_directory_uri() replaced by the
// `{{template_directory_uri}}` placeholder that wprs-theme fills in.
// Existing bundled files are compared, not overwritten; a difference fails.
//
// Regenerate (writes missing files under wp-content/themes/<theme>/patterns):
//   wp eval-file harness/php/theme-pattern-markup.php <checkout root> [theme...]
$root = rtrim($args[0], '/');
$themes = array_slice($args, 1) ?: ['twentytwentyfive'];
$sentinel = 'http://wprs-template-directory-uri.invalid';
add_filter('template_directory_uri', static fn() => $sentinel, PHP_INT_MAX);
$written = 0;
$differs = [];
foreach ($themes as $stylesheet) {
    $theme = wp_get_theme($stylesheet);
    if (!$theme->exists()) { throw new RuntimeException('Missing bundled theme ' . $stylesheet); }
    $dir = $theme->get_stylesheet_directory() . '/patterns/';
    foreach ($theme->get_block_patterns() as $file => $pattern) {
        ob_start();
        include $dir . $file;
        $markup = str_replace($sentinel, '{{template_directory_uri}}', ob_get_clean());
        $target = $root . '/wp-content/themes/' . $stylesheet . '/patterns/' . substr($file, 0, -4) . '.html';
        if (file_exists($target)) {
            if (file_get_contents($target) !== $markup) { $differs[] = $target; }
            continue;
        }
        file_put_contents($target, $markup);
        $written++;
    }
}
echo "$written pattern files written\n";
if ($differs) { throw new RuntimeException("Bundled pattern markup differs:\n" . implode("\n", $differs)); }
