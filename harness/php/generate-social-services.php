<?php
// Development-only extraction of the pinned social icon data. No PHP is loaded by Rust.
// Usage: php83 harness/php/generate-social-services.php reference/wordpress/wp-includes/blocks/social-link.php
function _x($text, $context) { return $text; }
function apply_filters($hook, $value) { return $value; }
$source = file_get_contents($argv[1]);
if (!preg_match('/\nfunction block_core_social_link_services\(.*?\n}\n/s', $source, $match)) {
    throw new RuntimeException('Pinned social link services function not found');
}
eval($match[0]);
echo json_encode(block_core_social_link_services(), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
