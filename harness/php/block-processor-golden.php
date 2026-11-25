<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Replays WP_Block_Processor (class-wp-block-processor.php)
// over generated documents; strings travel as hex.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$types = ['*', 'paragraph', 'core/paragraph', 'freeform', 'core/freeform', 'group', 'core/group', 'my-plugin/block-1', 'p', 'core/p', 'image'];
function wprs_bp_snapshot(WP_Block_Processor $p, bool $ret, array $types): array {
    $span = $p->get_span();
    $is = [];
    foreach ($types as $t) { $is[] = $p->is_block_type($t); }
    $html = $p->get_html_content();
    $printable = $p->get_printable_block_type();
    $type = $p->get_block_type();
    $attrs = $p->allocate_and_return_parsed_attributes();
    return [
        'ret' => $ret,
        'delimiter' => $p->get_delimiter_type(),
        'type' => null === $type ? null : bin2hex($type),
        'printable' => null === $printable ? null : bin2hex($printable),
        'closing' => $p->has_closing_flag(),
        'html' => $p->is_html(),
        'non_ws' => $p->is_non_whitespace_html(),
        'content' => null === $html ? null : bin2hex($html),
        'depth' => $p->get_depth(),
        'crumbs' => array_map('bin2hex', $p->get_breadcrumbs()),
        'span' => $span ? [$span->start, $span->length] : null,
        'error' => $p->get_last_error(),
        'is' => $is,
        'opens' => [$p->opens_block(), $p->opens_block('paragraph', 'group'), $p->opens_block('core/freeform')],
        'attrs' => wprs_url_transport($attrs),
        'json_error' => $p->get_last_json_error(),
    ];
}
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    switch ($function) {
        case 'WP_Block_Processor::next_token':
            $p = new WP_Block_Processor(hex2bin($in['doc']));
            $steps = [];
            for ($i = 0; $i < 400; $i++) {
                if ('extract' === ($in['plan'][$i] ?? null)) {
                    $block = $p->extract_full_block_and_advance();
                    $steps[] = ['extract' => wprs_url_transport($block), 'after' => wprs_bp_snapshot($p, true, $types)];
                    continue;
                }
                switch ($in['mode']) {
                    case 'delimiter': $ret = $p->next_delimiter($in['arg']); break;
                    case 'block': $ret = $p->next_block($in['arg']); break;
                    default: $ret = $p->next_token();
                }
                $steps[] = wprs_bp_snapshot($p, $ret, $types);
                if (!$ret) { break; }
            }
            try { $p->get_attributes(); $exception = null; } catch (Exception $e) { $exception = $e->getMessage(); }
            $value = ['steps' => $steps, 'exception' => $exception];
            break;
        case 'WP_Block_Processor::allocate_and_return_parsed_attributes':
            $p = new WP_Block_Processor(hex2bin($in['doc']));
            $p->next_delimiter();
            $value = [wprs_url_transport($p->allocate_and_return_parsed_attributes()), $p->get_last_json_error(), $p->get_last_error()];
            break;
        case 'WP_Block_Processor::are_equal_block_types':
            $value = WP_Block_Processor::are_equal_block_types(hex2bin($in['a']), $in['a_at'], $in['a_length'], hex2bin($in['b']), $in['b_at'], $in['b_length']);
            break;
        case 'WP_Block_Processor::normalize_block_type':
            $value = bin2hex(WP_Block_Processor::normalize_block_type(hex2bin($in['type'])));
            break;
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/class-wp-block-processor.php::' . $function, 'cases' => $output]);
