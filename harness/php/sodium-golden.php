<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . WPINC . '/sodium_compat/autoload.php';

// Always test the pinned pure-PHP sodium_compat implementation, not ext-sodium.
ParagonIE_Sodium_Compat::$disableFallbackForUnitTests = true;

class Wprs_Sodium_ArrayAccess implements ArrayAccess {
    public function offsetExists($offset): bool { return false; }
    public function offsetGet($offset): mixed { return null; }
    public function offsetSet($offset, $value): void {}
    public function offsetUnset($offset): void {}
}

class Wprs_Sodium_Util_Expose extends ParagonIE_Sodium_Core_Util {
    public static function call_hash_update(string $algo, array $chunks): string {
        $hs = hash_init($algo);
        foreach ($chunks as $chunk) {
            self::hash_update($hs, $chunk);
        }
        return hash_final($hs, true);
    }
}

function wprs_sodium_in($v) {
    if (!is_array($v)) {
        return $v;
    }
    if (isset($v['hex'])) {
        return hex2bin($v['hex']);
    }
    if (isset($v['obj'])) {
        return match ($v['obj']) {
            'arrayaccess' => new Wprs_Sodium_ArrayAccess(),
            default => new stdClass(),
        };
    }
    if (isset($v['array'])) {
        $out = [];
        foreach ($v['array'] as [$k, $item]) {
            $out[wprs_sodium_in($k)] = wprs_sodium_in($item);
        }
        return $out;
    }
    return $v;
}

function wprs_sodium_out($v) {
    if (is_string($v)) {
        return ['hex' => bin2hex($v)];
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, wprs_sodium_out($item)];
        }
        return ['array' => $out];
    }
    if (is_float($v) && !is_finite($v)) {
        return ['float' => is_nan($v) ? 'NAN' : ($v < 0 ? '-INF' : 'INF')];
    }
    if (is_object($v)) {
        return ['object' => get_class($v)];
    }
    return $v;
}

function wprs_sodium_run(callable $fn): array {
    set_error_handler(static fn() => true);
    try {
        return ['ok' => wprs_sodium_out($fn())];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$is_method = str_contains($function, '::');
[$class, $method] = $is_method ? explode('::', $function, 2) : [null, $function];

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if ($function === 'ParagonIE_Sodium_Core_Util::hash_update') {
        $algo = $in['algo'];
        $chunks = array_map('wprs_sodium_in', $in['chunks']);
        $value = wprs_sodium_run(static fn() => Wprs_Sodium_Util_Expose::call_hash_update($algo, $chunks));
    } elseif ($function === 'ParagonIE_Sodium_Core_Util::declareScalarType') {
        $call = array_map('wprs_sodium_in', $in['args'] ?? []);
        $value = wprs_sodium_run(static function () use ($call) {
            $n = count($call);
            if ($n === 0) {
                ParagonIE_Sodium_Core_Util::declareScalarType();
                return null;
            }
            $var = $call[0];
            if ($n === 1) {
                ParagonIE_Sodium_Core_Util::declareScalarType($var);
            } elseif ($n === 2) {
                ParagonIE_Sodium_Core_Util::declareScalarType($var, $call[1]);
            } else {
                ParagonIE_Sodium_Core_Util::declareScalarType($var, $call[1], $call[2]);
            }
            return $var;
        });
    } elseif ($is_method) {
        $call = array_map('wprs_sodium_in', $in['args'] ?? []);
        $invoke = Closure::bind(static fn() => $class::$method(...$call), null, $class);
        $value = wprs_sodium_run($invoke);
    } else {
        $call = array_map('wprs_sodium_in', $in['args'] ?? []);
        $value = wprs_sodium_run(static fn() => $method(...$call));
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

$source = $is_method
    ? (new ReflectionMethod($class, $method))->getFileName()
    : (new ReflectionFunction($method))->getFileName();
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => str_replace(ABSPATH, '', $source) . '::' . $function,
    'cases' => $output,
]);
