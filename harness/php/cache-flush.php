<?php
// Empties the in-process object cache. Chained after a checkpoint restore
// (rest-write-state.php writes through $wpdb only), so a following script in
// the same WP-CLI process reads the restored rows, as a fresh boot would.
if (!wp_cache_flush()) {
    throw new RuntimeException('Object cache flush failed');
}
