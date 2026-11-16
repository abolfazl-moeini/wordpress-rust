<?php
// Core block types as registered at runtime: name, dynamic flag, supports,
// attribute defaults and asset handles, for wprs-blocks::registry.
$out = [];
foreach (WP_Block_Type_Registry::get_instance()->get_all_registered() as $name => $type) {
    if (!str_starts_with($name, 'core/')) { continue; }
    $out[$name] = ['dynamic' => $type->is_dynamic(), 'supports' => $type->supports ?? null,
        'attributes' => $type->attributes ?? null, 'style_handles' => $type->style_handles,
        'skip_inner_blocks' => (bool) $type->skip_inner_blocks, 'uses_context' => $type->uses_context,
        'provides_context' => $type->provides_context];
}
ksort($out);
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
