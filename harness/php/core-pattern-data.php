<?php
// Loaded only by WP-CLI against the disposable native reference site (en_US,
// no plugins). Dumps the core block patterns
// (_register_core_block_patterns_and_categories) as the registry holds them
// after init: every registered property, with the translated title and the
// content the pattern file returns, in registration order. The output is
// committed as wp-includes/wprs-rest/data/core-patterns.json; the
// editor:*block-patterns* cases re-verify it through REST responses.
//
// Regenerate:
//   wp eval-file harness/php/core-pattern-data.php > wp-includes/wprs-rest/data/core-patterns.json
$out = ['reference_version' => get_bloginfo('version'), 'patterns' => []];
foreach (WP_Block_Patterns_Registry::get_instance()->get_all_registered() as $pattern) {
    if (($pattern['source'] ?? '') === 'core' && str_starts_with($pattern['name'], 'core/')) {
        $out['patterns'][] = $pattern;
    }
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
