<?php
// Query-relevant properties of the runtime post type, taxonomy and status
// registries, in registration order, for comparison with wprs-model::registry.
$out = ['post_types' => [], 'taxonomies' => [], 'statuses' => []];
foreach (get_post_types([], 'objects') as $name => $t) {
    $out['post_types'][] = ['name' => $name, 'public' => (bool) $t->public, 'publicly_queryable' => (bool) $t->publicly_queryable,
        'exclude_from_search' => (bool) $t->exclude_from_search, 'hierarchical' => (bool) $t->hierarchical,
        'query_var' => $t->query_var ?: null, 'has_archive' => (bool) $t->has_archive, 'builtin' => (bool) $t->_builtin];
}
foreach (get_taxonomies([], 'objects') as $name => $t) {
    $out['taxonomies'][] = ['name' => $name, 'public' => (bool) $t->public, 'publicly_queryable' => (bool) $t->publicly_queryable,
        'hierarchical' => (bool) $t->hierarchical, 'query_var' => $t->query_var ?: null,
        'rewrite_hierarchical' => !empty($t->rewrite['hierarchical']), 'object_type' => array_values($t->object_type)];
}
foreach (get_post_stati([], 'objects') as $name => $s) {
    $out['statuses'][] = ['name' => $name, 'public' => (bool) $s->public, 'protected' => (bool) $s->protected,
        'private' => (bool) $s->private, 'internal' => (bool) $s->internal,
        'exclude_from_search' => (bool) $s->exclude_from_search, 'show_in_admin_all_list' => (bool) $s->show_in_admin_all_list];
}
echo json_encode($out, JSON_THROW_ON_ERROR);
