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

function wprs_sodium_chacha_ctx(array $spec): array {
    $cls = !empty($spec['ietf'])
        ? ParagonIE_Sodium_Core_ChaCha20_IetfCtx::class
        : ParagonIE_Sodium_Core_ChaCha20_Ctx::class;
    $ctor = array_map('wprs_sodium_in', $spec['ctor']);
    set_error_handler(static fn() => true);
    try {
        $ctx = new $cls(...$ctor);
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
    $results = [];
    foreach ($spec['ops'] as $op) {
        $name = $op[0];
        $results[] = wprs_sodium_run(static function () use ($ctx, $name, $op) {
            return match ($name) {
                'set' => (static function () use ($ctx, $op) {
                    $ctx->offsetSet(wprs_sodium_in($op[1]), wprs_sodium_in($op[2]));
                    return null;
                })(),
                'get' => $ctx->offsetGet(wprs_sodium_in($op[1])),
                'exists' => $ctx->offsetExists(wprs_sodium_in($op[1])),
                'unset' => (static function () use ($ctx, $op) {
                    $ctx->offsetUnset(wprs_sodium_in($op[1]));
                    return null;
                })(),
                'initCounter' => $ctx->initCounter(wprs_sodium_in($op[1])),
                'encrypt' => ParagonIE_Sodium_Core_ChaCha20::encryptBytes($ctx, wprs_sodium_in($op[1])),
            };
        });
    }
    $state = [];
    for ($i = 0; $i < 16; ++$i) {
        $state[] = $ctx->offsetGet($i);
    }
    return ['results' => $results, 'state' => $state];
}

function wprs_sodium_poly_state(array $spec): array {
    $ctor = array_map('wprs_sodium_in', $spec['ctor']);
    set_error_handler(static fn() => true);
    try {
        $st = new ParagonIE_Sodium_Core_Poly1305_State(...$ctor);
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
    $results = [];
    foreach ($spec['ops'] as $op) {
        $name = $op[0];
        $results[] = wprs_sodium_run(static function () use ($st, $name, $op) {
            return match ($name) {
                'update' => (static function () use ($st, $op) {
                    $st->update(wprs_sodium_in($op[1]));
                    return null;
                })(),
                'blocks' => (static function () use ($st, $op) {
                    $st->blocks(wprs_sodium_in($op[1]), wprs_sodium_in($op[2]));
                    return null;
                })(),
                'finish' => $st->finish(),
                'destruct' => (static function () use ($st) {
                    $st->__destruct();
                    return null;
                })(),
            };
        });
    }
    return [
        'results' => $results,
        'r' => array_values($st->r),
        'h' => array_values($st->h),
        'pad' => array_values($st->pad),
    ];
}

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$is_method = str_contains($function, '::');
[$class, $method] = $is_method ? explode('::', $function, 2) : [null, $function];

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if (isset($in['chacha_ctx'])) {
        $value = wprs_sodium_chacha_ctx($in['chacha_ctx']);
    } elseif (isset($in['poly_state'])) {
        $value = wprs_sodium_poly_state($in['poly_state']);
    } elseif ($function === 'ParagonIE_Sodium_Core_Util::hash_update') {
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
