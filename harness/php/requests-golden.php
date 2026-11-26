<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the real pinned classes of wp-includes/Requests/src.
class Wprs_Rq_Stringable { public function __toString(): string { return 'stringable'; } }
class Wprs_Rq_ArrayAccess implements ArrayAccess {
    public function offsetExists($o): bool { return false; }
    public function offsetGet($o): mixed { return null; }
    public function offsetSet($o, $v): void {}
    public function offsetUnset($o): void {}
}
class Wprs_Rq_Traversable implements IteratorAggregate { public function getIterator(): Iterator { return new ArrayIterator([]); } }
/** A tagged JSON value decoded to PHP: {hex}, {array}, {obj}. */
function wprs_rq_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    if (isset($v['obj'])) {
        return match ($v['obj']) {
            'stringable' => new Wprs_Rq_Stringable(),
            'arrayaccess' => new Wprs_Rq_ArrayAccess(),
            'traversable' => new Wprs_Rq_Traversable(),
            'curlhandle' => curl_init(),
            default => new stdClass(),
        };
    }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_rq_in($key)] = wprs_rq_in($item); }
    return $array;
}
/** A PHP value in the same tagged form. */
function wprs_rq_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $key => $item) { $out[] = [is_string($key) ? ['hex' => bin2hex($key)] : $key, wprs_rq_out($item)]; }
        return ['array' => $out];
    }
    if (is_float($v) && !is_finite($v)) { return ['float' => is_nan($v) ? 'NAN' : ($v < 0 ? '-INF' : 'INF')]; }
    if (is_object($v)) { return ['object' => get_class($v)]; }
    return $v;
}
/** Runs $fn; a thrown exception is the case's result. */
function wprs_rq_run(callable $fn) {
    set_error_handler(static fn() => true);
    try {
        return ['ok' => wprs_rq_out($fn())];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), $e->getMessage()]];
    } finally {
        restore_error_handler();
    }
}
/** One dictionary/headers program: constructor, then each op; reports every result and the final contents. */
function wprs_rq_program(array $in) {
    $cls = $in['headers'] ? \WpOrg\Requests\Response\Headers::class : \WpOrg\Requests\Utility\CaseInsensitiveDictionary::class;
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(wprs_rq_in($in['data']));
    } catch (Throwable $e) {
        restore_error_handler();
        // A TypeError from a user function also names the call site: drop it.
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($o, $op, $a) {
            switch ($op[0]) {
                case 'set': $o[$a[0]] = $a[1]; return null;
                case 'get': return $o[$a[0]];
                case 'exists': return isset($o[$a[0]]);
                case 'unset': unset($o[$a[0]]); return null;
                case 'getall': return $o->getAll();
                case 'iter': return iterator_to_array($o->getIterator(), true);
                case 'values': return $o->getValues($a[0]);
                case 'flatten': return $o->flatten($a[0]);
            }
        });
    }
    return ['results' => $results, 'all' => wprs_rq_out($o->getAll())];
}
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
[$class, $method] = explode('::', $function);
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if (isset($in['ops'])) {
        $value = wprs_rq_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    $call = array_map('wprs_rq_in', $in['args'] ?? []);
    $value = wprs_rq_run(static fn() => $class::$method(...$call));
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => str_replace(ABSPATH, '', (new ReflectionMethod($class, $method))->getFileName()) . '::' . $function, 'cases' => $output]);
