<?php
// Run with WP-CLI eval-file on the pinned en_US reference and redirect
// stdout to wp-includes/wprs-rest/data/icons.json.
$icons = [];
foreach ( WP_Icons_Registry::get_instance()->get_registered_icons() as $icon ) {
	$icons[] = array_intersect_key( $icon, array_flip( [ 'name', 'label', 'content', 'collection' ] ) );
}
$encode = static fn( $row ) => json_encode( $row, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR );
echo "[\n  ", implode( ",\n  ", array_map( $encode, $icons ) ), "\n]\n";
