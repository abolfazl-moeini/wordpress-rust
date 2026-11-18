<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Dumps the pattern metadata each bundled block theme registers
// from its patterns/ directory (_register_theme_block_patterns): the
// WP_Theme::get_block_patterns() headers with the registry's translated
// title/description and the `name` register_block_pattern() appends, in
// registration order, without filePath/content (the rendered markup is
// bundled separately). The output is committed as
// wp-includes/wprs-theme/data/theme-patterns.json; the block editor checks
// re-verify it through the REST and editor responses.
//
// Regenerate:
//   wp eval-file harness/php/theme-pattern-data.php > wp-includes/wprs-theme/data/theme-patterns.json
$out = ['reference_version' => get_bloginfo('version'), 'themes' => []];
foreach (['twentytwentyfive', 'twentytwentyfour', 'twentytwentythree'] as $stylesheet) {
    $theme = wp_get_theme($stylesheet);
    if (!$theme->exists()) {
        throw new RuntimeException('Missing bundled theme ' . $stylesheet);
    }
    $patterns = [];
    $seen = [];
    foreach ($theme->get_block_patterns() as $file => $pattern) {
        if (isset($seen[$pattern['slug']])) {
            continue;
        }
        $seen[$pattern['slug']] = true;
        $pattern['title'] = translate_with_gettext_context($pattern['title'], 'Pattern title', $theme->get('TextDomain'));
        if (!empty($pattern['description'])) {
            $pattern['description'] = translate_with_gettext_context($pattern['description'], 'Pattern description', $theme->get('TextDomain'));
        }
        $pattern['name'] = $pattern['slug'];
        $patterns[] = ['file' => $file, 'pattern' => $pattern];
    }
    $out['themes'][$stylesheet] = $patterns;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
