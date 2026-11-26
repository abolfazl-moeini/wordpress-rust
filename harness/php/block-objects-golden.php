<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pinned WP_Block_Metadata_Registry, WP_Block_Supports, WP_Block_List,
// WP_Block, remaining HTML API methods, and Walker_Nav_Menu + nav-menu-template helpers.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

$GLOBALS['wprs_bo_manifest'] = sys_get_temp_dir() . '/wprs-block-manifest.php';
file_put_contents($GLOBALS['wprs_bo_manifest'], "<?php return ['alpha' => ['name' => 'my/alpha', 'title' => 'Alpha'], 'beta' => ['name' => 'my/beta', 'title' => 'Beta']];\n");
$GLOBALS['wprs_bo_missing'] = sys_get_temp_dir() . '/wprs-block-manifest-does-not-exist.php';
@unlink($GLOBALS['wprs_bo_missing']);

$GLOBALS['wprs_bo_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_bo_notices'][] = [$fn, $msg, $ver];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');
add_filter('deprecated_function_trigger_error', '__return_false');

function wprs_bo_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[wprs_bo_in($k)] = wprs_bo_in($val);
    }
    return $array;
}

function wprs_bo_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, wprs_bo_out($item)];
        }
        return ['array' => $out];
    }
    if ($v instanceof WP_Block) {
        return ['wp_block' => [
            'name' => wprs_bo_out($v->name),
            'context' => wprs_bo_out($v->context),
            'inner_html' => wprs_bo_out($v->inner_html),
            'inner_content' => wprs_bo_out($v->inner_content),
            'inner_count' => $v->inner_blocks instanceof WP_Block_List ? count($v->inner_blocks) : 0,
        ]];
    }
    return $v;
}

function wprs_bo_expand_path(string $s): string {
    $map = [
        '__PLUGINS__' => rtrim(wp_normalize_path(WP_PLUGIN_DIR), '/'),
        '__CONTENT__' => rtrim(wp_normalize_path(WP_CONTENT_DIR), '/'),
        '__WPINC__' => rtrim(wp_normalize_path(ABSPATH . WPINC), '/'),
        '__THEMES__' => rtrim(wp_normalize_path(WP_CONTENT_DIR), '/') . '/themes',
        '__MANIFEST__' => $GLOBALS['wprs_bo_manifest'],
        '__MISSING_MANIFEST__' => $GLOBALS['wprs_bo_missing'],
    ];
    return str_replace(array_keys($map), array_values($map), $s);
}

function wprs_bo_scrub_path(string $s): string {
    $pairs = [
        [rtrim(wp_normalize_path(WP_PLUGIN_DIR), '/'), '__PLUGINS__'],
        [rtrim(wp_normalize_path(WPMU_PLUGIN_DIR), '/'), '__MUPLUGINS__'],
        [rtrim(wp_normalize_path(WP_CONTENT_DIR), '/') . '/themes', '__THEMES__'],
        [rtrim(wp_normalize_path(WP_CONTENT_DIR), '/'), '__CONTENT__'],
        [rtrim(wp_normalize_path(ABSPATH . WPINC), '/'), '__WPINC__'],
    ];
    foreach ($pairs as [$from, $to]) {
        $s = str_replace($from, $to, $s);
    }
    return $s;
}

function wprs_bo_run_metadata($in) {
    $ref = new ReflectionClass(WP_Block_Metadata_Registry::class);
    if ('identifier' === $in['mode']) {
        $m = $ref->getMethod('default_identifier_callback');
        return wprs_bo_out($m->invoke(null, wprs_bo_in($in['path'])));
    }
    if ('valid_path' === $in['mode']) {
        $m = $ref->getMethod('is_valid_collection_path');
        $roots = array_map('wprs_bo_in', $in['roots']);
        return $m->invoke(null, wprs_bo_in($in['path']), $roots);
    }
    // Reset static state on WP_Block_Metadata_Registry cleanly for each case
    $p_col = $ref->getProperty('collections');
    $p_last = $ref->getProperty('last_matched_collection');
    $p_roots = $ref->getProperty('default_collection_roots');
    $saved_col = $p_col->getValue();
    $saved_last = $p_last->getValue();
    $saved_roots = $p_roots->getValue();
    $p_col->setValue(null, []);
    $p_last->setValue(null, null);
    $p_roots->setValue(null, null);

    $cb = null;
    if (!empty($in['filter_roots'])) {
        $cb = static function ($roots) {
            $roots[] = rtrim(wp_normalize_path(WP_PLUGIN_DIR), '/') . '/p2';
            return $roots;
        };
        add_filter('wp_allowed_block_metadata_collection_roots', $cb, 10, 1);
    }
    $res = [];
    foreach ($in['ops'] as $op) {
        $GLOBALS['wprs_bo_notices'] = [];
        $r = match ($op['op']) {
            'register' => WP_Block_Metadata_Registry::register_collection(wprs_bo_expand_path($op['path']), wprs_bo_expand_path($op['manifest'])),
            'register_fn' => (static function () use ($op) { wp_register_block_metadata_collection(wprs_bo_expand_path($op['path']), wprs_bo_expand_path($op['manifest'])); return null; })(),
            'get' => WP_Block_Metadata_Registry::get_metadata(wprs_bo_expand_path($op['target'])),
            'has' => WP_Block_Metadata_Registry::has_metadata(wprs_bo_expand_path($op['target'])),
            'files' => array_map('wprs_bo_scrub_path', WP_Block_Metadata_Registry::get_collection_block_metadata_files(wprs_bo_expand_path($op['path']))),
        };
        $notices = array_map(static fn($n) => [$n[0], wprs_bo_scrub_path($n[1]), $n[2]], $GLOBALS['wprs_bo_notices']);
        $res[] = ['r' => wprs_bo_out($r), 'n' => $notices];
    }
    if ($cb) { remove_filter('wp_allowed_block_metadata_collection_roots', $cb, 10); }
    $p_col->setValue(null, $saved_col);
    $p_last->setValue(null, $saved_last);
    $p_roots->setValue(null, $saved_roots);
    return $res;
}

function wprs_bo_reg_color(WP_Block_Type $bt): void {
    if (!empty($bt->supports['color'])) { $bt->attributes['styleColor'] = ['type' => 'string']; }
}
function wprs_bo_reg_spacing(WP_Block_Type $bt): void {
    if (!empty($bt->supports['spacing'])) { $bt->attributes['styleSpacing'] = ['type' => 'string']; }
}
function wprs_bo_apply_color(WP_Block_Type $bt, array $attrs): array {
    if (empty($bt->supports['color'])) { return []; }
    $t = $attrs['tone'] ?? 'none';
    return ['class' => "has-color-{$t}", 'style' => 'color:red;'];
}
function wprs_bo_apply_spacing(WP_Block_Type $bt, array $attrs): array {
    if (empty($bt->supports['spacing'])) { return []; }
    return ['class' => 'has-spacing', 'style' => 'margin:4px;'];
}
function wprs_bo_apply_align(WP_Block_Type $bt, array $attrs): array {
    if (empty($bt->supports['align'])) { return []; }
    return ['class' => 'alignwide'];
}
function wprs_bo_apply_empty(WP_Block_Type $bt, array $attrs): array { return []; }
function wprs_bo_apply_mixed_scalars(WP_Block_Type $bt, array $attrs): array {
    return ['class' => 42, 'flag' => true, 'empty' => '', 'arr' => ['x'], 'data-n' => 0];
}

function wprs_bo_run_supports($in) {
    $reg_ref = new ReflectionClass(WP_Block_Type_Registry::class);
    $reg_inst_prop = $reg_ref->getProperty('instance');
    $saved_reg = $reg_inst_prop->getValue();
    $sup_ref = new ReflectionClass(WP_Block_Supports::class);
    $sup_inst_prop = $sup_ref->getProperty('instance');
    $saved_sup = $sup_inst_prop->getValue();
    $saved_btr = WP_Block_Supports::$block_to_render;

    $fresh_reg = new WP_Block_Type_Registry();
    $reg_inst_prop->setValue(null, $fresh_reg);
    $sup_inst_prop->setValue(null, null);

    $sup = WP_Block_Supports::get_instance();
    $same = (WP_Block_Supports::get_instance() === $sup);
    foreach ($in['supports'] as $s) {
        $cfg = [];
        if ($s['register_attr']) { $cfg['register_attribute'] = 'wprs_bo_' . $s['register_attr']; }
        if ($s['apply']) { $cfg['apply'] = 'wprs_bo_' . $s['apply']; }
        $sup->register($s['name'], $cfg);
    }
    foreach ($in['block_types'] as $bt) {
        $args = ['supports' => wprs_bo_in($bt['supports'])];
        if (null !== $bt['attributes']) { $args['attributes'] = wprs_bo_in($bt['attributes']); }
        $fresh_reg->register($bt['name'], $args);
    }
    WP_Block_Supports::init();
    $after_init = [];
    foreach ($fresh_reg->get_all_registered() as $nm => $bt) {
        $after_init[$nm] = $bt->get_attributes();
    }
    $applied = [];
    foreach ($in['render_blocks'] as $rb) {
        WP_Block_Supports::$block_to_render = null === $rb ? null : wprs_bo_in($rb);
        $applied[] = $sup->apply_block_supports();
    }

    WP_Block_Supports::$block_to_render = $saved_btr;
    $sup_inst_prop->setValue(null, $saved_sup);
    $reg_inst_prop->setValue(null, $saved_reg);
    return ['same' => $same, 'attrs' => wprs_bo_out($after_init), 'applied' => wprs_bo_out($applied)];
}

function wprs_bo_run_block_list($in) {
    $reg = new WP_Block_Type_Registry();
    $reg->register('my/a', ['uses_context' => ['postId'], 'attributes' => ['x' => ['type' => 'integer', 'default' => 0]]]);
    $reg->register('my/b', ['uses_context' => ['postType']]);
    $reg->register('my/c', []);
    $list = new WP_Block_List(wprs_bo_in($in['blocks']), wprs_bo_in($in['context']), $reg);
    $res = [];
    foreach ($in['ops'] as $op) {
        $r = match ($op['op']) {
            'count' => count($list),
            'exists' => isset($list[$op['offset']]),
            'get' => isset($list[$op['offset']]) ? $list[$op['offset']] : null,
            'set' => (static function () use ($list, $op) {
                if (null === $op['offset']) { $list[] = wprs_bo_in($op['val']); } else { $list[$op['offset']] = wprs_bo_in($op['val']); }
                return count($list);
            })(),
            'unset' => (static function () use ($list, $op) { unset($list[$op['offset']]); return count($list); })(),
            'rewind' => (static function () use ($list) { $list->rewind(); return $list->key(); })(),
            'key' => $list->key(),
            'valid' => $list->valid(),
            'current' => $list->valid() ? $list->current() : null,
            'next' => (static function () use ($list) { $list->next(); return $list->key(); })(),
            'iterate' => (static function () use ($list) {
                $items = [];
                foreach ($list as $k => $b) { $items[] = [$k, $b]; }
                return $items;
            })(),
        };
        $res[] = wprs_bo_out($r);
    }
    return $res;
}

function wprs_bo_binding_cb($source_args, $block_instance, $attribute_name) {
    $k = $source_args['key'] ?? '';
    $pid = $block_instance->context['postId'] ?? 'none';
    return "val:{$k}|attr:{$attribute_name}|pid:{$pid}";
}

function wprs_bo_run_wp_block($in) {
    if ('normalize_pattern' === $in['mode']) {
        return wprs_bo_out(wp_normalize_remote_block_pattern(wprs_bo_in($in['pattern'])));
    }
    if ('excerpt_inner' === $in['mode']) {
        return wprs_bo_out(_excerpt_render_inner_blocks(wprs_bo_in($in['parsed']), wprs_bo_in($in['allowed'])));
    }
    if ('replace_html' === $in['mode']) {
        $reg = new WP_Block_Type_Registry();
        $attr_def = ['source' => wprs_bo_in($in['source_kind']), 'selector' => wprs_bo_in($in['selector'])];
        if (null !== $in['attr_attr']) { $attr_def['attribute'] = wprs_bo_in($in['attr_attr']); }
        $attrs_schema = 'missing_attr' === wprs_bo_in($in['attr_name']) ? [] : [wprs_bo_in($in['attr_name']) => $attr_def];
        $reg->register('my/test', ['attributes' => $attrs_schema]);
        $blk = new WP_Block(['blockName' => 'my/test', 'attrs' => [], 'innerBlocks' => [], 'innerHTML' => '', 'innerContent' => []], [], $reg);
        $m = new ReflectionMethod(WP_Block::class, 'replace_html');
        $out = $m->invoke($blk, wprs_bo_in($in['html']), wprs_bo_in($in['attr_name']), wprs_bo_in($in['val']), $in['offsets']);
        return wprs_bo_out($out);
    }

    // block_instance mode
    $reg = new WP_Block_Type_Registry();
    $reg->register('core/paragraph', [
        'uses_context' => ['postType'],
        'attributes' => ['count' => ['type' => 'integer', 'default' => 5]],
    ]);
    $reg->register('core/image', [
        'uses_context' => ['postType'],
        'attributes' => ['count' => ['type' => 'integer', 'default' => 2]],
    ]);
    $reg->register('my/container', [
        'uses_context' => ['postId'],
        'provides_context' => ['childVal' => 'provided'],
        'attributes' => ['provided' => ['type' => 'string', 'default' => 'def'], 'count' => ['type' => 'integer', 'default' => 1]],
    ]);

    $breg_ref = new ReflectionClass(WP_Block_Bindings_Registry::class);
    $breg_prop = $breg_ref->getProperty('instance');
    $saved_breg = $breg_prop->getValue();
    $fresh_breg = new WP_Block_Bindings_Registry();
    $fresh_breg->register('my/src', ['label' => 'My Src', 'get_value_callback' => 'wprs_bo_binding_cb', 'uses_context' => ['postId']]);
    $fresh_breg->register('core/pattern-overrides', ['label' => 'PO', 'get_value_callback' => 'wprs_bo_binding_cb', 'uses_context' => ['postId']]);
    $breg_prop->setValue(null, $fresh_breg);

    $blk = new WP_Block(wprs_bo_in($in['parsed']), wprs_bo_in($in['available_context']), $reg);
    $init_attrs = $blk->attributes;
    $unknown = $blk->nonexistent_prop;
    if (!empty($in['mutate_context'])) {
        $blk->context['injected'] = 'yes';
        $blk->refresh_context_dependents();
    }
    if (!empty($in['mutate_parsed'])) {
        $blk->parsed_block['innerHTML'] = '<p>Mutated</p>';
        $blk->refresh_parsed_block_dependents();
    }
    $m = new ReflectionMethod(WP_Block::class, 'process_block_bindings');
    $computed = $m->invoke($blk);
    $first_child_ctx = ($blk->inner_blocks instanceof WP_Block_List && count($blk->inner_blocks) > 0)
        ? $blk->inner_blocks[0]->context
        : null;

    $breg_prop->setValue(null, $saved_breg);
    return [
        'blk' => wprs_bo_out($blk),
        'attrs' => wprs_bo_out($init_attrs),
        'unknown' => wprs_bo_out($unknown),
        'computed' => wprs_bo_out($computed),
        'first_child_ctx' => wprs_bo_out($first_child_ctx),
    ];
}

function wprs_bo_run_html_api($in) {
    $k = $in['kind'];
    if ('wakeup_tag_processor' === $k) {
        $o = new WP_HTML_Tag_Processor('<p></p>');
        try { $o->__wakeup(); return ['ok' => true]; } catch (Throwable $e) { return ['thrown' => [get_class($e), $e->getMessage()]]; }
    }
    if ('wakeup_open_elements' === $k) {
        $o = new WP_HTML_Open_Elements();
        try { $o->__wakeup(); return ['ok' => true]; } catch (Throwable $e) { return ['thrown' => [get_class($e), $e->getMessage()]]; }
    }
    if ('wakeup_token' === $k) {
        $o = new WP_HTML_Token('b', 'DIV', false);
        try { $o->__wakeup(); return ['ok' => true]; } catch (Throwable $e) { return ['thrown' => [get_class($e), $e->getMessage()]]; }
    }
    if ('select_scope' === $k) {
        $o = new WP_HTML_Open_Elements();
        return $o->has_element_in_select_scope(wprs_bo_in($in['tag']));
    }
    if ('to_string' === $k) {
        $p = new WP_HTML_Tag_Processor(wprs_bo_in($in['html']));
        if (null !== $in['attr'] && $p->next_tag()) {
            $p->set_attribute(wprs_bo_in($in['attr']), wprs_bo_in($in['val']));
        }
        return wprs_bo_out((string) $p);
    }
    if ('attr_token' === $k) {
        $t = new WP_HTML_Attribute_Token(wprs_bo_in($in['name']), $in['value_start'], $in['value_length'], $in['start'], $in['length'], $in['is_true']);
        return wprs_bo_out((array) $t);
    }
    $r = new WP_HTML_Text_Replacement($in['start'], $in['length'], wprs_bo_in($in['text']));
    return wprs_bo_out((array) $r);
}

function wprs_bo_run_nav_menu($in) {
    if ('id_use_once' === $in['mode']) {
        // Reset function static via ReflectionFunction is not possible in PHP, so use unique prefix per case
        static $case_seq = 0;
        $case_seq++;
        $res = [];
        foreach ($in['calls'] as $c) {
            $raw_id = wprs_bo_in($c['item_id']);
            $item = (object) ['ID' => is_int($raw_id) ? ($case_seq * 10000 + $raw_id) : ($case_seq . ':' . $raw_id)];
            $res[] = wprs_bo_out(_nav_menu_item_id_use_once(wprs_bo_in($c['id_str']), $item));
        }
        return $res;
    }
    if ('remove_has_children' === $in['mode']) {
        $classes = wprs_bo_in($in['classes']);
        $item = (object) ['ID' => 1];
        $args_val = false === $in['args_depth'] ? false : (object) (null === $in['args_depth'] ? [] : ['depth' => $in['args_depth']]);
        return wprs_bo_out(wp_nav_menu_remove_menu_item_has_children_class($classes, $item, $args_val, $in['depth']));
    }
    if ('build_atts' === $in['mode']) {
        $w = new Walker_Nav_Menu();
        $m = new ReflectionMethod(Walker_Nav_Menu::class, 'build_atts');
        return wprs_bo_out($m->invoke($w, wprs_bo_in($in['atts'])));
    }
    // Full walker mode
    $pp_cb = static fn() => wprs_bo_in($in['privacy_url']);
    add_filter('privacy_policy_url', $pp_cb, 10, 1);
    $w = new Walker_Nav_Menu();
    remove_filter('privacy_policy_url', $pp_cb, 10);

    $saved_the_title = $GLOBALS['wp_filter']['the_title'] ?? null;
    unset($GLOBALS['wp_filter']['the_title']);
    $saved_nm_id = $GLOBALS['wp_filter']['nav_menu_item_id'] ?? null;
    unset($GLOBALS['wp_filter']['nav_menu_item_id']);
    $saved_nm_cls = $GLOBALS['wp_filter']['nav_menu_css_class'] ?? null;
    unset($GLOBALS['wp_filter']['nav_menu_css_class']);

    $hooks = [];
    if (!empty($in['filter_hooks'])) {
        $h1 = static fn($c) => array_merge($c, ['extra-sub']);
        add_filter('nav_menu_submenu_css_class', $h1); $hooks[] = ['nav_menu_submenu_css_class', $h1];
        $h2 = static fn($a) => array_merge($a, ['data-sub' => '1']);
        add_filter('nav_menu_submenu_attributes', $h2); $hooks[] = ['nav_menu_submenu_attributes', $h2];
        $h3 = static fn($c) => array_merge($c, ['extra-li']);
        add_filter('nav_menu_css_class', $h3); $hooks[] = ['nav_menu_css_class', $h3];
        $h4 = static fn($t) => "[{$t}]";
        add_filter('nav_menu_item_title', $h4); $hooks[] = ['nav_menu_item_title', $h4];
        $h5 = static fn($a) => array_merge($a, ['data-a' => '2']);
        add_filter('nav_menu_link_attributes', $h5); $hooks[] = ['nav_menu_link_attributes', $h5];
    }

    $args = (object) wprs_bo_in($in['args']);
    $item = (object) wprs_bo_in($in['item']);
    $depth = $in['depth'];
    $out = '';
    $w->start_lvl($out, $depth, $args);
    $w->start_el($out, $item, $depth, $args);
    $w->end_el($out, $item, $depth, $args);
    $w->end_lvl($out, $depth, $args);

    foreach ($hooks as [$tag, $cb]) { remove_filter($tag, $cb); }
    if (null !== $saved_the_title) { $GLOBALS['wp_filter']['the_title'] = $saved_the_title; }
    if (null !== $saved_nm_id) { $GLOBALS['wp_filter']['nav_menu_item_id'] = $saved_nm_id; }
    if (null !== $saved_nm_cls) { $GLOBALS['wp_filter']['nav_menu_css_class'] = $saved_nm_cls; }
    return wprs_bo_out($out);
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'WP_Block_Metadata_Registry::register_collection' => wprs_bo_run_metadata($in),
        'WP_Block_Supports::apply_block_supports' => wprs_bo_run_supports($in),
        'WP_Block_List::__construct' => wprs_bo_run_block_list($in),
        'WP_Block::__construct' => wprs_bo_run_wp_block($in),
        'WP_HTML_Attribute_Token::__construct' => wprs_bo_run_html_api($in),
        'Walker_Nav_Menu::start_el' => wprs_bo_run_nav_menu($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$sources = [
    'WP_Block_Metadata_Registry::register_collection' => 'wp-includes/class-wp-block-metadata-registry.php',
    'WP_Block_Supports::apply_block_supports' => 'wp-includes/class-wp-block-supports.php',
    'WP_Block_List::__construct' => 'wp-includes/class-wp-block-list.php',
    'WP_Block::__construct' => 'wp-includes/class-wp-block.php',
    'WP_HTML_Attribute_Token::__construct' => 'wp-includes/html-api/class-wp-html-attribute-token.php',
    'Walker_Nav_Menu::start_el' => 'wp-includes/class-walker-nav-menu.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $sources[$function] . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
