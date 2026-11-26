<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the real pinned block registry and value classes in wp-includes/.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

$GLOBALS['wprs_br_fixture_html'] = sys_get_temp_dir() . '/wprs-pattern-fixture.html';
file_put_contents($GLOBALS['wprs_br_fixture_html'], '<!-- wp:paragraph --><p>From file</p><!-- /wp:paragraph -->');

function wprs_br_in($v) {
    $fixture_html_path = $GLOBALS['wprs_br_fixture_html'];
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) {
        $s = hex2bin($v['hex']);
        return '__FIXTURE_HTML__' === $s ? $fixture_html_path : $s;
    }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $dk = wprs_br_in($k);
        $dv = wprs_br_in($val);
        if ('__FIXTURE_HTML__' === $dv) { $dv = $fixture_html_path; }
        $array[$dk] = $dv;
    }
    return $array;
}

function wprs_br_out($v) {
    $fixture_html_path = $GLOBALS['wprs_br_fixture_html'];
    if (is_string($v)) {
        if ($v === $fixture_html_path) { $v = '__FIXTURE_HTML__'; }
        return ['hex' => bin2hex($v)];
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, wprs_br_out($item)];
        }
        return ['array' => $out];
    }
    if ($v instanceof WP_Block_Bindings_Source) {
        return ['source' => [
            'name' => wprs_br_out($v->name),
            'label' => wprs_br_out($v->label),
            'uses_context' => wprs_br_out($v->uses_context),
        ]];
    }
    if ($v instanceof WP_Block_Type) {
        return ['block_type' => [
            'name' => wprs_br_out($v->name),
            'title' => wprs_br_out($v->title),
            'api_version' => wprs_br_out($v->api_version),
            'category' => wprs_br_out($v->category),
            'description' => wprs_br_out($v->description),
            'editor_script_handles' => wprs_br_out($v->editor_script_handles),
            'script_handles' => wprs_br_out($v->script_handles),
            'view_script_handles' => wprs_br_out($v->view_script_handles),
            'editor_style_handles' => wprs_br_out($v->editor_style_handles),
            'style_handles' => wprs_br_out($v->style_handles),
            'attributes' => wprs_br_out($v->get_attributes()),
            'is_dynamic' => $v->is_dynamic(),
        ]];
    }
    if ($v instanceof WP_Block_Parser_Block) {
        return wprs_br_out((array) $v);
    }
    if ($v instanceof WP_Block_Parser_Frame) {
        return wprs_br_out([
            'block' => (array) $v->block,
            'token_start' => $v->token_start,
            'token_length' => $v->token_length,
            'prev_offset' => $v->prev_offset,
            'leading_html_start' => $v->leading_html_start,
        ]);
    }
    return $v;
}

function wprs_br_cb_key($source_args, $block_instance, $attribute_name) {
    $k = $source_args['key'] ?? '';
    return "key:{$k}|attr:{$attribute_name}|blk:{$block_instance}";
}
function wprs_br_cb_const($source_args, $block_instance, $attribute_name) {
    return 'const-val';
}
function wprs_br_cb_render($attributes, $content) {
    ksort($attributes);
    return 'R:' . json_encode($attributes, JSON_UNESCAPED_SLASHES) . '|' . $content;
}
function wprs_br_cb_empty($attributes, $content) {
    return '';
}
function wprs_br_cb_vars() {
    return [['name' => 'from-cb', 'title' => 'From Callback']];
}
function wprs_br_map_cb($v) {
    return match ($v) {
        'cb_key' => 'wprs_br_cb_key',
        'cb_const' => 'wprs_br_cb_const',
        'cb_render' => 'wprs_br_cb_render',
        'cb_empty' => 'wprs_br_cb_empty',
        'cb_vars' => 'wprs_br_cb_vars',
        'not_callable' => 'wprs_definitely_not_a_real_php_function_xyz',
        default => $v,
    };
}
function wprs_br_map_props_cbs($props) {
    if (!is_array($props)) { return $props; }
    foreach (['get_value_callback', 'render_callback', 'variation_callback'] as $k) {
        if (array_key_exists($k, $props) && is_string($props[$k])) {
            $props[$k] = wprs_br_map_cb($props[$k]);
        }
    }
    return $props;
}

$GLOBALS['wprs_br_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_br_notices'][] = [$fn, $msg, $ver];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function wprs_br_in_action($action, callable $fn) {
    if (null === $action) { return $fn(); }
    $GLOBALS['wp_current_filter'][] = $action;
    try {
        return $fn();
    } finally {
        array_pop($GLOBALS['wp_current_filter']);
    }
}

function wprs_br_run_styles($in) {
    $notices = &$GLOBALS['wprs_br_notices'];
    $reg = 'singleton' === $in['mode'] ? WP_Block_Styles_Registry::get_instance() : new WP_Block_Styles_Registry();
    $res = [];
    if ('singleton' === $in['mode']) {
        $res[] = (WP_Block_Styles_Registry::get_instance() === $reg);
    }
    foreach ($in['ops'] as $op) {
        $notices = [];
        $r = match ($op['op']) {
            'register' => $reg->register(wprs_br_in($op['block']), wprs_br_in($op['props'])),
            'register_fn' => register_block_style(wprs_br_in($op['block']), wprs_br_in($op['props'])),
            'unregister' => $reg->unregister(wprs_br_in($op['block']), wprs_br_in($op['style'])),
            'unregister_fn' => unregister_block_style(wprs_br_in($op['block']), wprs_br_in($op['style'])),
            'get_registered' => $reg->get_registered(wprs_br_in($op['block']), wprs_br_in($op['style'])),
            'get_for_block' => $reg->get_registered_styles_for_block(wprs_br_in($op['block'])),
            'get_all' => $reg->get_all_registered(),
            'is_registered' => $reg->is_registered(wprs_br_in($op['block']), wprs_br_in($op['style'])),
        };
        $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
    }
    return $res;
}

function wprs_br_run_pattern_cats($in) {
    $notices = &$GLOBALS['wprs_br_notices'];
    $reg = 'singleton' === $in['mode'] ? WP_Block_Pattern_Categories_Registry::get_instance() : new WP_Block_Pattern_Categories_Registry();
    $res = [];
    if ('singleton' === $in['mode']) {
        $res[] = (WP_Block_Pattern_Categories_Registry::get_instance() === $reg);
    }
    foreach ($in['ops'] as $op) {
        $notices = [];
        $r = match ($op['op']) {
            'register' => wprs_br_in_action($op['action'], fn() => $reg->register(wprs_br_in($op['name']), wprs_br_in($op['props']))),
            'register_fn' => wprs_br_in_action($op['action'], fn() => register_block_pattern_category(wprs_br_in($op['name']), wprs_br_in($op['props']))),
            'unregister' => $reg->unregister(wprs_br_in($op['name'])),
            'unregister_fn' => unregister_block_pattern_category(wprs_br_in($op['name'])),
            'get_registered' => $reg->get_registered(wprs_br_in($op['name'])),
            'get_all' => $reg->get_all_registered($op['outside']),
            'is_registered' => $reg->is_registered(wprs_br_in($op['name'])),
        };
        $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
    }
    return $res;
}

function wprs_br_run_patterns($in) {
    $notices = &$GLOBALS['wprs_br_notices'];
    if ('wakeup' === $in['mode']) {
        $ref = new ReflectionClass(WP_Block_Patterns_Registry::class);
        $obj = $ref->newInstanceWithoutConstructor();
        $p1 = $ref->getProperty('registered_patterns');
        $p1->setValue($obj, wprs_br_in($in['raw']));
        $p2 = $ref->getProperty('registered_patterns_outside_init');
        $p2->setValue($obj, ['stale' => ['name' => 'stale']]);
        try {
            $obj->__wakeup();
            return ['ok' => wprs_br_out($obj->get_all_registered(true))];
        } catch (Throwable $e) {
            return ['thrown' => [get_class($e), $e->getMessage()]];
        }
    }
    $hook_cb = null;
    if (!empty($in['hook'])) {
        $hook_cb = static function ($types, $position, $anchor) {
            if ('core/paragraph' === $anchor && 'after' === $position) {
                $types[] = 'my-plugin/hooked';
            }
            return $types;
        };
        add_filter('hooked_block_types', $hook_cb, 10, 3);
    }
    $reg = 'singleton' === $in['mode'] ? WP_Block_Patterns_Registry::get_instance() : new WP_Block_Patterns_Registry();
    $res = [];
    if ('singleton' === $in['mode']) {
        $res[] = (WP_Block_Patterns_Registry::get_instance() === $reg);
    }
    foreach ($in['ops'] as $op) {
        $notices = [];
        $r = match ($op['op']) {
            'register' => wprs_br_in_action($op['action'], fn() => $reg->register(wprs_br_in($op['name']), wprs_br_in($op['props']))),
            'register_fn' => wprs_br_in_action($op['action'], fn() => register_block_pattern(wprs_br_in($op['name']), wprs_br_in($op['props']))),
            'unregister' => $reg->unregister(wprs_br_in($op['name'])),
            'unregister_fn' => unregister_block_pattern(wprs_br_in($op['name'])),
            'get_registered' => $reg->get_registered(wprs_br_in($op['name'])),
            'get_all' => $reg->get_all_registered($op['outside']),
            'is_registered' => $reg->is_registered(wprs_br_in($op['name'])),
        };
        $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
    }
    if (null !== $hook_cb) { remove_filter('hooked_block_types', $hook_cb, 10); }
    return $res;
}

function wprs_br_run_bindings($in) {
    $notices = &$GLOBALS['wprs_br_notices'];
    if ('source_wakeup' === $in['mode']) {
        $s = new WP_Block_Bindings_Source('a/b', ['label' => 'L', 'get_value_callback' => 'wprs_br_cb_const']);
        try {
            $s->__wakeup();
            return ['ok' => true];
        } catch (Throwable $e) {
            return ['thrown' => [get_class($e), $e->getMessage()]];
        }
    }
    if ('registry_wakeup' === $in['mode']) {
        $ref = new ReflectionClass(WP_Block_Bindings_Registry::class);
        $obj = $ref->newInstanceWithoutConstructor();
        $raw = wprs_br_in($in['raw']);
        if (is_array($raw)) {
            foreach ($raw as $k => $v) {
                if ('source_obj' === $v) {
                    $raw[$k] = new WP_Block_Bindings_Source('a/b', ['label' => 'L', 'get_value_callback' => 'wprs_br_cb_const']);
                }
            }
        }
        $ref->getProperty('sources')->setValue($obj, $raw);
        try {
            $obj->__wakeup();
            return ['ok' => true];
        } catch (Throwable $e) {
            return ['thrown' => [get_class($e), $e->getMessage()]];
        }
    }
    if ('supported_attrs' === $in['mode']) {
        $bt = wprs_br_in($in['block_type']);
        $cb1 = null;
        $cb2 = null;
        if ('global' === $in['filter'] || 'both' === $in['filter']) {
            $cb1 = static function ($attrs, $b) { $attrs[] = 'extra-global'; return $attrs; };
            add_filter('block_bindings_supported_attributes', $cb1, 10, 2);
        }
        if ('specific' === $in['filter'] || 'both' === $in['filter']) {
            $cb2 = static function ($attrs) { $attrs[] = 'extra-specific'; return $attrs; };
            add_filter("block_bindings_supported_attributes_{$bt}", $cb2, 10, 1);
        }
        $r = get_block_bindings_supported_attributes($bt);
        if ($cb1) { remove_filter('block_bindings_supported_attributes', $cb1, 10); }
        if ($cb2) { remove_filter("block_bindings_supported_attributes_{$bt}", $cb2, 10); }
        return wprs_br_out($r);
    }
    $reg = 'singleton' === $in['mode'] ? WP_Block_Bindings_Registry::get_instance() : new WP_Block_Bindings_Registry();
    $res = [];
    if ('singleton' === $in['mode']) {
        $res[] = (WP_Block_Bindings_Registry::get_instance() === $reg);
    }
    foreach ($in['ops'] as $op) {
        $notices = [];
        $r = match ($op['op']) {
            'register' => $reg->register(wprs_br_in($op['name']), wprs_br_map_props_cbs(wprs_br_in($op['props']))),
            'register_fn' => register_block_bindings_source(wprs_br_in($op['name']), wprs_br_map_props_cbs(wprs_br_in($op['props']))),
            'unregister' => $reg->unregister(wprs_br_in($op['name'])),
            'unregister_fn' => unregister_block_bindings_source(wprs_br_in($op['name'])),
            'get_registered' => $reg->get_registered(wprs_br_in($op['name'])),
            'get_fn' => get_block_bindings_source(wprs_br_in($op['name'])),
            'get_all' => $reg->get_all_registered(),
            'has_in_all_fn' => array_key_exists(wprs_br_in($op['name']), get_all_registered_block_bindings_sources()),
            'is_registered' => $reg->is_registered(wprs_br_in($op['name'])),
            'get_value' => (static function () use ($reg, $op) {
                $s = $reg->get_registered(wprs_br_in($op['name']));
                if (!$s) { return null; }
                $fcb = null;
                if (!empty($op['filter'])) {
                    $fcb = static function ($val, $name, $sargs, $blk, $attr) {
                        return "F[{$val}|{$name}|{$attr}]";
                    };
                    add_filter('block_bindings_source_value', $fcb, 10, 5);
                }
                $v = $s->get_value(wprs_br_in($op['args']), wprs_br_in($op['block']), wprs_br_in($op['attr']));
                if ($fcb) { remove_filter('block_bindings_source_value', $fcb, 10); }
                return $v;
            })(),
        };
        $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
    }
    return $res;
}

function wprs_br_run_editor_ctx($in) {
    $ctx = new WP_Block_Editor_Context(wprs_br_in($in['settings']));
    return wprs_br_out(['name' => $ctx->name, 'post' => $ctx->post]);
}

function wprs_br_run_parser_parts($in) {
    if ('block_frame' === $in['kind']) {
        $b = new WP_Block_Parser_Block(wprs_br_in($in['name']), wprs_br_in($in['attrs']), [], wprs_br_in($in['inner_html']), [wprs_br_in($in['inner_html'])]);
        $f = new WP_Block_Parser_Frame($b, $in['token_start'], $in['token_length'], $in['prev_offset'], $in['leading_html_start']);
        return ['block' => wprs_br_out($b), 'frame' => wprs_br_out($f)];
    }
    if ('freeform' === $in['kind']) {
        $p = new WP_Block_Parser();
        $p->document = wprs_br_in($in['doc']);
        $p->offset = $in['offset'];
        $p->output = [];
        $p->stack = [];
        $direct = $p->freeform($p->document);
        $p->add_freeform($in['length']);
        return ['direct' => wprs_br_out($direct), 'output' => wprs_br_out($p->output)];
    }
    $p = new WP_Block_Parser();
    $p->document = wprs_br_in($in['doc']);
    $p->offset = 0;
    $p->output = [];
    $parent_blk = new WP_Block_Parser_Block(wprs_br_in($in['parent_name']), [], [], '', []);
    $p->stack = [new WP_Block_Parser_Frame($parent_blk, $in['t_start'], $in['t_len'], $in['t_start'] + $in['t_len'], $in['leading'])];
    $child_blk = new WP_Block_Parser_Block(wprs_br_in($in['child_name']), [], [], '', []);
    $p->add_inner_block($child_blk, $in['child_start'], $in['child_len'], $in['last_off']);
    $after_inner = wprs_br_out($p->stack);
    $p->add_block_from_stack($in['end_off']);
    return ['after_inner' => $after_inner, 'output' => wprs_br_out($p->output)];
}

function wprs_br_run_block_type($in) {
    $notices = &$GLOBALS['wprs_br_notices'];
    if ('wakeup' === $in['mode']) {
        $ref = new ReflectionClass(WP_Block_Type_Registry::class);
        $obj = $ref->newInstanceWithoutConstructor();
        $raw = wprs_br_in($in['raw']);
        if (is_array($raw)) {
            foreach ($raw as $k => $v) {
                if ('bt_obj' === $v) { $raw[$k] = new WP_Block_Type('a/b'); }
            }
        }
        $ref->getProperty('registered_block_types')->setValue($obj, $raw);
        try {
            $obj->__wakeup();
            return ['ok' => true];
        } catch (Throwable $e) {
            return ['thrown' => [get_class($e), $e->getMessage()]];
        }
    }
    if ('block_type' === $in['mode']) {
        $cb_args = null; $cb_vars = null; $cb_ctx = null;
        if (!empty($in['filter_args'])) {
            $cb_args = static function ($args, $name) { $args['description'] = "filtered:{$name}"; return $args; };
            add_filter('register_block_type_args', $cb_args, 10, 2);
        }
        if (!empty($in['filter_vars'])) {
            $cb_vars = static function ($vars, $bt) { if (is_array($vars)) { $vars[] = ['name' => 'v-filt', 'for' => $bt->name]; } return $vars; };
            add_filter('get_block_type_variations', $cb_vars, 10, 2);
        }
        if (!empty($in['filter_ctx'])) {
            $cb_ctx = static function ($ctx, $bt) { if (is_array($ctx)) { $ctx[] = "ctx:{$bt->name}"; } return $ctx; };
            add_filter('get_block_type_uses_context', $cb_ctx, 10, 2);
        }
        $notices = [];
        $args = wprs_br_map_props_cbs(wprs_br_in($in['args']));
        $bt = new WP_Block_Type(wprs_br_in($in['name']), $args);
        $res = [['init' => wprs_br_out($bt), 'n' => $notices]];
        foreach ($in['ops'] as $op) {
            $notices = [];
            $prop = $op['prop'] ?? '';
            $r = match ($op['op']) {
                'get' => $bt->$prop,
                'isset' => isset($bt->$prop),
                'set' => (static function () use ($bt, $prop, $op) { $bt->$prop = wprs_br_in($op['val']); return null; })(),
                'is_dynamic' => $bt->is_dynamic(),
                'get_attributes' => $bt->get_attributes(),
                'get_variations' => $bt->get_variations(),
                'get_uses_context' => $bt->get_uses_context(),
                'render' => $bt->render(wprs_br_in($op['attrs']), wprs_br_in($op['content'])),
                'set_props' => (static function () use ($bt, $op) { $bt->set_props(wprs_br_map_props_cbs(wprs_br_in($op['args']))); return $bt; })(),
            };
            $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
        }
        if ($cb_args) { remove_filter('register_block_type_args', $cb_args, 10); }
        if ($cb_vars) { remove_filter('get_block_type_variations', $cb_vars, 10); }
        if ($cb_ctx) { remove_filter('get_block_type_uses_context', $cb_ctx, 10); }
        return $res;
    }
    $reg = 'singleton' === $in['mode'] ? WP_Block_Type_Registry::get_instance() : new WP_Block_Type_Registry();
    $res = [];
    if ('singleton' === $in['mode']) {
        $res[] = (WP_Block_Type_Registry::get_instance() === $reg);
    }
    foreach ($in['ops'] as $op) {
        $notices = [];
        $r = match ($op['op']) {
            'register' => $reg->register(wprs_br_in($op['name']), wprs_br_map_props_cbs(wprs_br_in($op['args']))),
            'register_fn' => register_block_type(wprs_br_in($op['name']), wprs_br_map_props_cbs(wprs_br_in($op['args']))),
            'register_obj' => $reg->register(new WP_Block_Type(wprs_br_in($op['name']), ['title' => wprs_br_in($op['title'])])),
            'unregister' => $reg->unregister(wprs_br_in($op['name'])),
            'unregister_fn' => unregister_block_type(wprs_br_in($op['name'])),
            'unregister_obj' => $reg->unregister(new WP_Block_Type(wprs_br_in($op['name']))),
            'get_registered' => $reg->get_registered(wprs_br_in($op['name'])),
            'get_all' => $reg->get_all_registered(),
            'is_registered' => $reg->is_registered(wprs_br_in($op['name'])),
        };
        $res[] = ['r' => wprs_br_out($r), 'n' => $notices];
    }
    return $res;
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $notices = [];
    $value = match ($function) {
        'WP_Block_Styles_Registry::register' => wprs_br_run_styles($in),
        'WP_Block_Pattern_Categories_Registry::register' => wprs_br_run_pattern_cats($in),
        'WP_Block_Patterns_Registry::register' => wprs_br_run_patterns($in),
        'WP_Block_Bindings_Registry::register' => wprs_br_run_bindings($in),
        'WP_Block_Editor_Context::__construct' => wprs_br_run_editor_ctx($in),
        'WP_Block_Parser::freeform' => wprs_br_run_parser_parts($in),
        'WP_Block_Type_Registry::register' => wprs_br_run_block_type($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$sources = [
    'WP_Block_Styles_Registry::register' => 'wp-includes/class-wp-block-styles-registry.php',
    'WP_Block_Pattern_Categories_Registry::register' => 'wp-includes/class-wp-block-pattern-categories-registry.php',
    'WP_Block_Patterns_Registry::register' => 'wp-includes/class-wp-block-patterns-registry.php',
    'WP_Block_Bindings_Registry::register' => 'wp-includes/class-wp-block-bindings-registry.php',
    'WP_Block_Editor_Context::__construct' => 'wp-includes/class-wp-block-editor-context.php',
    'WP_Block_Parser::freeform' => 'wp-includes/class-wp-block-parser.php',
    'WP_Block_Type_Registry::register' => 'wp-includes/class-wp-block-type-registry.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $sources[$function] . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
