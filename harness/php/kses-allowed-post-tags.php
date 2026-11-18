<?php
// Loaded only by WP-CLI against the disposable native reference site.
// Dumps kses.php's $allowedposttags (after _wp_add_global_attributes), the
// unfiltered 'post' KSES policy, in definition order. Committed as
// wp-includes/wprs-formatting/data/kses-allowed-post-tags.json; the editor
// save cases for users without unfiltered_html re-verify it.
//
// Regenerate:
//   wp eval-file harness/php/kses-allowed-post-tags.php > wp-includes/wprs-formatting/data/kses-allowed-post-tags.json
global $allowedposttags;
$out = ['reference_version' => get_bloginfo('version'), 'custom_tags' => CUSTOM_TAGS, 'tags' => $allowedposttags];
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT), "\n";
