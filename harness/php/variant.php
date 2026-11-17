<?php
// Harness only: apply one settings variant of the fixture matrix (SPEC.md §11.1)
// to the disposable reference site. The target receives it through the normal
// fixture transfer. Every variant sets every key, so order does not matter.
$v = json_decode($args[0], true, 16, JSON_THROW_ON_ERROR);
foreach (['permalink_structure', 'category_base', 'tag_base', 'timezone', 'locale', 'theme', 'front'] as $key) {
    if (!array_key_exists($key, $v)) { throw new RuntimeException("Variant lacks $key"); }
}
update_option('timezone_string', $v['timezone']);
update_option('gmt_offset', 0);
update_option('WPLANG', $v['locale']);
if ($v['locale'] !== '' && !in_array($v['locale'], get_available_languages(), true)) {
    throw new RuntimeException('Language pack is not installed on the reference: ' . $v['locale']);
}
if (get_stylesheet() !== $v['theme']) {
    if (!wp_get_theme($v['theme'])->exists()) { throw new RuntimeException('Unknown reference theme: ' . $v['theme']); }
    switch_theme($v['theme']);
}
if ($v['front'] === 'page') {
    $front = get_page_by_path('wprs-unit-front');
    $blog = get_page_by_path('wprs-unit-blog');
    if (!$front || !$blog) { throw new RuntimeException('Static front page fixtures are missing'); }
    update_option('show_on_front', 'page');
    update_option('page_on_front', $front->ID);
    update_option('page_for_posts', $blog->ID);
} else {
    update_option('show_on_front', 'posts');
    update_option('page_on_front', 0);
    update_option('page_for_posts', 0);
}
global $wp_rewrite;
$wp_rewrite->set_permalink_structure($v['permalink_structure']);
$wp_rewrite->set_category_base($v['category_base']);
$wp_rewrite->set_tag_base($v['tag_base']);
// Soft flush: regenerate the stored rules without writing server config files.
flush_rewrite_rules(false);
echo 'variant applied: ' . $v['name'] . "\n";
