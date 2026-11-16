<?php
// Pattern output is produced by the unmodified PHP theme, including its real
// translation/escaping calls. Rust never reads these PHP files.
$slugs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
$registry = WP_Block_Patterns_Registry::get_instance();
foreach ($slugs as $slug) {
    $pattern = $registry->get_registered($slug);
    if (!$pattern) { throw new RuntimeException('Missing oracle pattern ' . $slug); }
    $out[] = $pattern['content'];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
