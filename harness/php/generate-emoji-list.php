<?php
// Generates emoji_list.rs from the pinned formatting.php::_wp_emoji_list.
// Usage (from the repository root):
//   php83 harness/php/generate-emoji-list.php \
//     harness/.local/wordpress/wp-includes/formatting.php \
//     > wp-includes/wprs-formatting/src/emoji_list.rs
// Only the _wp_emoji_list function body is extracted and evaluated; nothing
// else from WordPress is loaded.
$src = file_get_contents($argv[1]);
if (!preg_match('/\nfunction _wp_emoji_list\(.*?\n}\n/s', $src, $m)) {
	fwrite(STDERR, "_wp_emoji_list not found\n");
	exit(1);
}
eval($m[0]);
$out = "//! Generated from the pinned wp-includes/formatting.php::_wp_emoji_list by\n";
$out .= "//! harness/php/generate-emoji-list.php; do not edit. Regenerate from the repository root:\n";
$out .= "//!   php83 harness/php/generate-emoji-list.php \\\n";
$out .= "//!     harness/.local/wordpress/wp-includes/formatting.php \\\n";
$out .= "//!     > wp-includes/wprs-formatting/src/emoji_list.rs\n";
$out .= "//! Order is the PHP array order.\n\n";
foreach (array('entities' => 'ENTITIES', 'partials' => 'PARTIALS') as $type => $name) {
	$list = _wp_emoji_list($type);
	$out .= "/// _wp_emoji_list( '$type' ).\n";
	$out .= "#[rustfmt::skip]\npub const $name: &[&str] = &[\n";
	foreach ($list as $e) {
		if (!preg_match('/^(&#x[0-9a-f]+;)+$/', $e)) {
			fwrite(STDERR, "unexpected entry $e\n");
			exit(1);
		}
		$out .= "    \"$e\",\n";
	}
	$out .= "];\n\n";
}
echo rtrim($out), "\n";
