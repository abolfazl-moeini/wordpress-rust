<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . WPINC . '/sodium_compat/autoload.php';
require_once ABSPATH . WPINC . '/PHPMailer/Exception.php';
require_once ABSPATH . WPINC . '/PHPMailer/OAuthTokenProvider.php';
require_once ABSPATH . WPINC . '/PHPMailer/OAuth.php';
require_once ABSPATH . WPINC . '/PHPMailer/POP3.php';
require_once ABSPATH . WPINC . '/PHPMailer/SMTP.php';
require_once ABSPATH . WPINC . '/PHPMailer/PHPMailer.php';
require_once ABSPATH . WPINC . '/ID3/getid3.php';
require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';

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


function wprs_c32_in($v) {
    if (is_array($v) && isset($v['list'])) { return array_map('wprs_c32_in', $v['list']); }
    if (is_array($v) && isset($v['i32'])) {
        [$l, $u, $o] = $v['i32'];
        $x = new ParagonIE_Sodium_Core32_Int32($l, $u);
        $x->overflow = $o;
        return $x;
    }
    if (is_array($v) && isset($v['i64'])) {
        [$l, $u, $o] = $v['i64'];
        $x = new ParagonIE_Sodium_Core32_Int64($l, $u);
        $x->overflow = $o;
        return $x;
    }
    return wprs_sodium_in($v);
}

function wprs_c32_out($v) {
    if ($v instanceof ParagonIE_Sodium_Core32_Int32) { return ['i32' => [array_values($v->limbs), $v->unsignedInt, $v->overflow]]; }
    if ($v instanceof ParagonIE_Sodium_Core32_Int64) { return ['i64' => [array_values($v->limbs), $v->unsignedInt, $v->overflow]]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) { $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, wprs_c32_out($item)]; }
        return ['array' => $out];
    }
    return wprs_sodium_out($v);
}

/** One Core32 Int32/Int64 call: `this` (an object or null for static), the method, its arguments, and the fastMult flag. */
function wprs_sodium_c32(array $spec): array {
    $cls = 'ParagonIE_Sodium_Core32_' . $spec['cls'];
    $m = $spec['m'];
    ParagonIE_Sodium_Compat::$fastMult = !empty($spec['fast']);
    $args = array_map('wprs_c32_in', $spec['a'] ?? []);
    $this_ = isset($spec['this']) ? wprs_c32_in($spec['this']) : null;
    set_error_handler(static fn() => true);
    try {
        if ($m === '__construct') {
            $r = new $cls(...$args);
            $this_ = $r;
        } elseif ($m === '__toString') {
            $r = (string) $this_;
        } elseif ($this_ === null) {
            $r = (Closure::bind(static fn() => $cls::$m(...$args), null, $cls))();
        } else {
            $r = $this_->$m(...$args);
        }
        $result = ['ok' => wprs_c32_out($r)];
    } catch (Throwable $e) {
        $result = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
        ParagonIE_Sodium_Compat::$fastMult = false;
    }
    return ['result' => $result, 'this' => $this_ === null ? null : wprs_c32_out($this_)];
}

function wprs_sodium_chacha_ctx(array $spec): array {
    $core32 = !empty($spec['core32']);
    $cls = $core32
        ? (!empty($spec['ietf'])
            ? ParagonIE_Sodium_Core32_ChaCha20_IetfCtx::class
            : ParagonIE_Sodium_Core32_ChaCha20_Ctx::class)
        : (!empty($spec['ietf'])
            ? ParagonIE_Sodium_Core_ChaCha20_IetfCtx::class
            : ParagonIE_Sodium_Core_ChaCha20_Ctx::class);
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
        $fn = static function () use ($ctx, $name, $op, $core32) {
            return match ($name) {
                'set' => (static function () use ($ctx, $op, $core32) {
                    $val = ($core32 && is_array($op[2]) && isset($op[2]['i32']))
                        ? wprs_c32_in($op[2])
                        : wprs_sodium_in($op[2]);
                    $ctx->offsetSet(wprs_sodium_in($op[1]), $val);
                    return null;
                })(),
                'get' => $ctx->offsetGet(wprs_sodium_in($op[1])),
                'exists' => $ctx->offsetExists(wprs_sodium_in($op[1])),
                'unset' => (static function () use ($ctx, $op) {
                    $ctx->offsetUnset(wprs_sodium_in($op[1]));
                    return null;
                })(),
                'initCounter' => $ctx->initCounter(wprs_sodium_in($op[1])),
                'encrypt' => $core32
                    ? ParagonIE_Sodium_Core32_ChaCha20::encryptBytes($ctx, wprs_sodium_in($op[1]))
                    : ParagonIE_Sodium_Core_ChaCha20::encryptBytes($ctx, wprs_sodium_in($op[1])),
            };
        };
        if ($core32) {
            set_error_handler(static fn() => true);
            try {
                $results[] = ['ok' => wprs_c32_out($fn())];
            } catch (Throwable $e) {
                $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
            } finally {
                restore_error_handler();
            }
        } else {
            $results[] = wprs_sodium_run($fn);
        }
    }
    $state = [];
    for ($i = 0; $i < 16; ++$i) {
        $v = $ctx->offsetGet($i);
        $state[] = ($core32 && $v instanceof ParagonIE_Sodium_Core32_Int32) ? wprs_c32_out($v) : $v;
    }
    return ['results' => $results, 'state' => $state];
}

function wprs_sodium_poly_state(array $spec): array {
    $core32 = !empty($spec['core32']);
    $cls = $core32 ? ParagonIE_Sodium_Core32_Poly1305_State::class : ParagonIE_Sodium_Core_Poly1305_State::class;
    $ctor = array_map('wprs_sodium_in', $spec['ctor']);
    set_error_handler(static fn() => true);
    try {
        $st = new $cls(...$ctor);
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
        'r' => $core32 ? array_map('wprs_c32_out', array_values($st->r)) : array_values($st->r),
        'h' => $core32 ? array_map('wprs_c32_out', array_values($st->h)) : array_values($st->h),
        'pad' => $core32 ? array_map('wprs_c32_out', array_values($st->pad)) : array_values($st->pad),
    ];
}

function wprs_sodium_blake2b(array $spec): array {
    $core32 = !empty($spec['core32']);
    if ($core32) {
        if (!class_exists('Wprs_Sodium_Core32_BLAKE2b_Expose', false)) {
            eval('
                class Wprs_Sodium_Core32_BLAKE2b_Expose extends ParagonIE_Sodium_Core32_BLAKE2b {
                    public static function run_op(array $spec) {
                        self::pseudoConstructor();
                        $op = $spec["op"];
                        $to_i64 = static fn(array $pair) => ParagonIE_Sodium_Core32_Int64::fromInts(
                            (int) wprs_sodium_in($pair[1]),
                            (int) wprs_sodium_in($pair[0])
                        );
                        $from_i64 = static fn(ParagonIE_Sodium_Core32_Int64 $s) => [
                            ((int) $s->limbs[0] << 16) | (int) $s->limbs[1],
                            ((int) $s->limbs[2] << 16) | (int) $s->limbs[3],
                        ];
                        return match ($op) {
                            "new64" => $from_i64(self::new64(wprs_sodium_in($spec["hi"]), wprs_sodium_in($spec["lo"]))),
                            "to64" => $from_i64(self::to64(wprs_sodium_in($spec["num"]))),
                            "add64" => $from_i64(self::add64($to_i64($spec["x"]), $to_i64($spec["y"]))),
                            "add364" => $from_i64(self::add364($to_i64($spec["x"]), $to_i64($spec["y"]), $to_i64($spec["z"]))),
                            "xor64" => $from_i64(self::xor64($to_i64($spec["x"]), $to_i64($spec["y"]))),
                            "rotr64" => $from_i64(self::rotr64($to_i64($spec["x"]), wprs_sodium_in($spec["c"]))),
                            "load64" => $from_i64(self::load64(self::stringToSplFixedArray(hex2bin($spec["bytes"])), $spec["i"])),
                            "store64" => (static function () use ($spec, $to_i64) {
                                $out = SplFixedArray::fromArray(array_fill(0, $spec["len"], 0));
                                self::store64($out, $spec["i"], $to_i64($spec["u"]));
                                return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                            })(),
                            "pseudoConstructor" => (static function () { self::pseudoConstructor(); return null; })(),
                            "context" => ["hex" => bin2hex(self::contextToString(self::context()))],
                            "G" => (static function () use ($spec, $to_i64, $from_i64) {
                                $v = SplFixedArray::fromArray(array_map($to_i64, $spec["v"]));
                                $m = SplFixedArray::fromArray(array_map($to_i64, $spec["m"]));
                                $res = self::G($spec["r"], $spec["i"], $spec["a"], $spec["b"], $spec["c"], $spec["d"], $v, $m);
                                $out = [];
                                for ($k = 0; $k < 16; ++$k) { $out[] = $from_i64($res[$k]); }
                                return $out;
                            })(),
                            "compress" => (static function () use ($spec) {
                                $ctx = self::context();
                                self::compress($ctx, self::stringToSplFixedArray(hex2bin($spec["block"])));
                                return ["hex" => bin2hex(self::contextToString($ctx))];
                            })(),
                            "increment_counter" => (static function () use ($spec) {
                                $ctx = self::context();
                                foreach ($spec["incs"] as $inc) {
                                    self::increment_counter($ctx, wprs_sodium_in($inc));
                                }
                                return ["hex" => bin2hex(self::contextToString($ctx))];
                            })(),
                            "init" => (static function () use ($spec) {
                                $key = isset($spec["key"]) ? self::stringToSplFixedArray(hex2bin($spec["key"])) : null;
                                $outlen = $spec["outlen"] ?? 64;
                                $salt = isset($spec["salt"]) ? self::stringToSplFixedArray(hex2bin($spec["salt"])) : null;
                                $pers = isset($spec["personal"]) ? self::stringToSplFixedArray(hex2bin($spec["personal"])) : null;
                                return ["hex" => bin2hex(self::contextToString(self::init($key, $outlen, $salt, $pers)))];
                            })(),
                            "update", "finish", "contextToString", "stringToContext", "hash" => (static function () use ($spec, $op) {
                                $key = isset($spec["key"]) ? self::stringToSplFixedArray(hex2bin($spec["key"])) : null;
                                $outlen = $spec["outlen"] ?? 64;
                                $salt = isset($spec["salt"]) ? self::stringToSplFixedArray(hex2bin($spec["salt"])) : null;
                                $pers = isset($spec["personal"]) ? self::stringToSplFixedArray(hex2bin($spec["personal"])) : null;
                                $ctx = self::init($key, $outlen, $salt, $pers);
                                foreach ($spec["chunks"] ?? [] as $ch) {
                                    $b = hex2bin($ch);
                                    self::update($ctx, self::stringToSplFixedArray($b), strlen($b));
                                }
                                if ($op === "contextToString" || $op === "update") {
                                    return ["hex" => bin2hex(self::contextToString($ctx))];
                                }
                                if ($op === "stringToContext") {
                                    $raw = isset($spec["raw"]) ? hex2bin($spec["raw"]) : self::contextToString($ctx);
                                    $restored = self::stringToContext($raw);
                                    if (isset($spec["tail"])) {
                                        $b = hex2bin($spec["tail"]);
                                        self::update($restored, self::stringToSplFixedArray($b), strlen($b));
                                    }
                                    $out = new SplFixedArray($outlen);
                                    self::finish($restored, $out);
                                    return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                                }
                                $out = new SplFixedArray($outlen);
                                self::finish($ctx, $out);
                                return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                            })(),
                            "stringToSplFixedArray" => array_values(self::stringToSplFixedArray(hex2bin($spec["bytes"]))->toArray()),
                            "SplFixedArrayToString" => ["hex" => bin2hex(self::SplFixedArrayToString(SplFixedArray::fromArray($spec["ints"])))],
                        };
                    }
                }
            ');
        }
    } else {
        if (!class_exists('Wprs_Sodium_BLAKE2b_Expose', false)) {
            eval('
                class Wprs_Sodium_BLAKE2b_Expose extends ParagonIE_Sodium_Core_BLAKE2b {
                    public static function run_op(array $spec) {
                        self::pseudoConstructor();
                        $op = $spec["op"];
                        $to_spl2 = static fn(array $pair) => SplFixedArray::fromArray([wprs_sodium_in($pair[0]), wprs_sodium_in($pair[1])]);
                        $from_spl2 = static fn(SplFixedArray $s) => [(int) $s[0], (int) $s[1]];
                        return match ($op) {
                            "new64" => $from_spl2(self::new64(wprs_sodium_in($spec["hi"]), wprs_sodium_in($spec["lo"]))),
                            "to64" => $from_spl2(self::to64(wprs_sodium_in($spec["num"]))),
                            "add64" => $from_spl2(self::add64($to_spl2($spec["x"]), $to_spl2($spec["y"]))),
                            "add364" => $from_spl2(self::add364($to_spl2($spec["x"]), $to_spl2($spec["y"]), $to_spl2($spec["z"]))),
                            "xor64" => $from_spl2(self::xor64($to_spl2($spec["x"]), $to_spl2($spec["y"]))),
                            "rotr64" => $from_spl2(self::rotr64($to_spl2($spec["x"]), wprs_sodium_in($spec["c"]))),
                            "flatten64" => self::flatten64($to_spl2($spec["x"])),
                            "load64" => $from_spl2(self::load64(self::stringToSplFixedArray(hex2bin($spec["bytes"])), $spec["i"])),
                            "store64" => (static function () use ($spec, $to_spl2) {
                                $out = SplFixedArray::fromArray(array_fill(0, $spec["len"], 0));
                                self::store64($out, $spec["i"], $to_spl2($spec["u"]));
                                return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                            })(),
                            "pseudoConstructor" => (static function () { self::pseudoConstructor(); return null; })(),
                            "context" => ["hex" => bin2hex(self::contextToString(self::context()))],
                            "G" => (static function () use ($spec, $to_spl2, $from_spl2) {
                                $v = SplFixedArray::fromArray(array_map($to_spl2, $spec["v"]));
                                $m = SplFixedArray::fromArray(array_map($to_spl2, $spec["m"]));
                                $res = self::G($spec["r"], $spec["i"], $spec["a"], $spec["b"], $spec["c"], $spec["d"], $v, $m);
                                $out = [];
                                for ($k = 0; $k < 16; ++$k) { $out[] = $from_spl2($res[$k]); }
                                return $out;
                            })(),
                            "compress" => (static function () use ($spec) {
                                $ctx = self::context();
                                self::compress($ctx, self::stringToSplFixedArray(hex2bin($spec["block"])));
                                return ["hex" => bin2hex(self::contextToString($ctx))];
                            })(),
                            "increment_counter" => (static function () use ($spec) {
                                $ctx = self::context();
                                foreach ($spec["incs"] as $inc) {
                                    self::increment_counter($ctx, wprs_sodium_in($inc));
                                }
                                return ["hex" => bin2hex(self::contextToString($ctx))];
                            })(),
                            "init" => (static function () use ($spec) {
                                $key = isset($spec["key"]) ? self::stringToSplFixedArray(hex2bin($spec["key"])) : null;
                                $outlen = $spec["outlen"] ?? 64;
                                $salt = isset($spec["salt"]) ? self::stringToSplFixedArray(hex2bin($spec["salt"])) : null;
                                $pers = isset($spec["personal"]) ? self::stringToSplFixedArray(hex2bin($spec["personal"])) : null;
                                return ["hex" => bin2hex(self::contextToString(self::init($key, $outlen, $salt, $pers)))];
                            })(),
                            "update", "finish", "contextToString", "stringToContext", "hash" => (static function () use ($spec, $op) {
                                $key = isset($spec["key"]) ? self::stringToSplFixedArray(hex2bin($spec["key"])) : null;
                                $outlen = $spec["outlen"] ?? 64;
                                $salt = isset($spec["salt"]) ? self::stringToSplFixedArray(hex2bin($spec["salt"])) : null;
                                $pers = isset($spec["personal"]) ? self::stringToSplFixedArray(hex2bin($spec["personal"])) : null;
                                $ctx = self::init($key, $outlen, $salt, $pers);
                                foreach ($spec["chunks"] ?? [] as $ch) {
                                    $b = hex2bin($ch);
                                    self::update($ctx, self::stringToSplFixedArray($b), strlen($b));
                                }
                                if ($op === "contextToString" || $op === "update") {
                                    return ["hex" => bin2hex(self::contextToString($ctx))];
                                }
                                if ($op === "stringToContext") {
                                    $raw = isset($spec["raw"]) ? hex2bin($spec["raw"]) : self::contextToString($ctx);
                                    $restored = self::stringToContext($raw);
                                    if (isset($spec["tail"])) {
                                        $b = hex2bin($spec["tail"]);
                                        self::update($restored, self::stringToSplFixedArray($b), strlen($b));
                                    }
                                    $out = new SplFixedArray($outlen);
                                    self::finish($restored, $out);
                                    return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                                }
                                $out = new SplFixedArray($outlen);
                                self::finish($ctx, $out);
                                return ["hex" => bin2hex(self::SplFixedArrayToString($out))];
                            })(),
                            "stringToSplFixedArray" => array_values(self::stringToSplFixedArray(hex2bin($spec["bytes"]))->toArray()),
                            "SplFixedArrayToString" => ["hex" => bin2hex(self::SplFixedArrayToString(SplFixedArray::fromArray($spec["ints"])))],
                        };
                    }
                }
            ');
        }
    }
    set_error_handler(static fn() => true);
    try {
        $cls = $core32 ? 'Wprs_Sodium_Core32_BLAKE2b_Expose' : 'Wprs_Sodium_BLAKE2b_Expose';
        return ['ok' => $cls::run_op($spec)];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}

function wprs_sodium_secretstream(array $spec): array {
    $cls = !empty($spec['core32'])
        ? ParagonIE_Sodium_Core32_SecretStream_State::class
        : ParagonIE_Sodium_Core_SecretStream_State::class;
    set_error_handler(static fn() => true);
    try {
        if (isset($spec['fromString'])) {
            $st = $cls::fromString(hex2bin($spec['fromString']));
        } else {
            $key = hex2bin($spec['key']);
            $nonce = isset($spec['nonce']) ? hex2bin($spec['nonce']) : null;
            $st = new $cls($key, $nonce);
        }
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
                'counterReset' => (static function () use ($st) { $st->counterReset(); return null; })(),
                'getKey' => $st->getKey(),
                'getCounter' => $st->getCounter(),
                'getNonce' => $st->getNonce(),
                'getCombinedNonce' => $st->getCombinedNonce(),
                'incrementCounter' => (static function () use ($st, $op) {
                    $times = $op[1] ?? 1;
                    for ($i = 0; $i < $times; ++$i) { $st->incrementCounter(); }
                    return null;
                })(),
                'needsRekey' => $st->needsRekey(),
                'rekey' => (static function () use ($st, $op) { $st->rekey(hex2bin($op[1])); return null; })(),
                'xorNonce' => (static function () use ($st, $op) { $st->xorNonce(hex2bin($op[1])); return null; })(),
                'toString' => $st->toString(),
            };
        });
    }
    return [
        'results' => $results,
        'serialized' => ['hex' => bin2hex($st->toString())],
    ];
}

class Wprs_Sodium_AES_Expose extends ParagonIE_Sodium_Core_AES {
    public static function call_processInversion(ParagonIE_Sodium_Core_AES_Block $q): void {
        self::processInversion($q);
    }
}

function wprs_sodium_aes_block_state(ParagonIE_Sodium_Core_AES_Block $b): array {
    $out = [];
    for ($i = 0; $i < 8; ++$i) {
        $out[] = $b->offsetExists($i) ? $b->offsetGet($i) : null;
    }
    return $out;
}

function wprs_sodium_aes(array $spec): array {
    set_error_handler(static fn() => true);
    try {
        $op = $spec['op'];
        $res = match ($op) {
            'block_ops' => (static function () use ($spec) {
                if (isset($spec['fromArray'])) {
                    $blk = ParagonIE_Sodium_Core_AES_Block::fromArray($spec['fromArray']);
                } elseif (!empty($spec['init'])) {
                    $blk = ParagonIE_Sodium_Core_AES_Block::init();
                } else {
                    $blk = new ParagonIE_Sodium_Core_AES_Block($spec['size'] ?? 8);
                }
                $results = [];
                foreach ($spec['ops'] as $step) {
                    $name = $step[0];
                    set_error_handler(static fn() => true);
                    try {
                        $val = match ($name) {
                            'set' => (static function () use ($blk, $step) { $blk->offsetSet($step[1], wprs_sodium_in($step[2])); return null; })(),
                            'get' => $blk->offsetGet($step[1]),
                            'exists' => $blk->offsetExists($step[1]),
                            'unset' => (static function () use ($blk, $step) { $blk->offsetUnset($step[1]); return null; })(),
                            'debugInfo' => $blk->__debugInfo(),
                            'swapN' => (static function () use ($blk, $step) { $blk->swapN($step[1], $step[2], $step[3], $step[4], $step[5]); return null; })(),
                            'swap2' => (static function () use ($blk, $step) { $blk->swap2($step[1], $step[2]); return null; })(),
                            'swap4' => (static function () use ($blk, $step) { $blk->swap4($step[1], $step[2]); return null; })(),
                            'swap8' => (static function () use ($blk, $step) { $blk->swap8($step[1], $step[2]); return null; })(),
                            'orthogonalize' => (static function () use ($blk) { $blk->orthogonalize(); return null; })(),
                            'shiftRows' => (static function () use ($blk) { $blk->shiftRows(); return null; })(),
                            'inverseShiftRows' => (static function () use ($blk) { $blk->inverseShiftRows(); return null; })(),
                            'mixColumns' => (static function () use ($blk) { $blk->mixColumns(); return null; })(),
                            'inverseMixColumns' => (static function () use ($blk) { $blk->inverseMixColumns(); return null; })(),
                            'sbox' => (static function () use ($blk) { ParagonIE_Sodium_Core_AES::sbox($blk); return null; })(),
                            'invSbox' => (static function () use ($blk) { ParagonIE_Sodium_Core_AES::invSbox($blk); return null; })(),
                            'processInversion' => (static function () use ($blk) { Wprs_Sodium_AES_Expose::call_processInversion($blk); return null; })(),
                        };
                        $results[] = ['ok' => $val];
                    } catch (Throwable $e) {
                        $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                    } finally {
                        restore_error_handler();
                    }
                }
                return ['results' => $results, 'state' => wprs_sodium_aes_block_state($blk)];
            })(),
            'rotr16' => ParagonIE_Sodium_Core_AES_Block::rotr16($spec['x']),
            'subWord' => ParagonIE_Sodium_Core_AES::subWord($spec['x']),
            'keySchedule' => (static function () use ($spec) {
                $ks = ParagonIE_Sodium_Core_AES::keySchedule(hex2bin($spec['key']));
                $exp = $ks->expand();
                $n = ($ks->getNumRounds() + 1) << 2;
                $skey = [];
                for ($i = 0; $i < $n; ++$i) { $skey[] = $ks->get($i); }
                $eskey = [];
                for ($i = 0; $i < 120; ++$i) { $eskey[] = $exp->get($i); }
                return ['rounds' => $ks->getNumRounds(), 'skey' => $skey, 'expanded' => $eskey];
            })(),
            'ks_ops' => (static function () use ($spec) {
                $ks = new ParagonIE_Sodium_Core_AES_KeySchedule($spec['skey'], $spec['rounds']);
                $exp = $ks->expand();
                $eskey = [];
                for ($i = 0; $i < 120; ++$i) { $eskey[] = $exp->get($i); }
                return [
                    'get' => $ks->get($spec['get']),
                    'rounds' => $ks->getNumRounds(),
                    'roundKey' => wprs_sodium_aes_block_state($ks->getRoundKey($spec['offset'])),
                    'expanded' => $eskey,
                ];
            })(),
            'addRoundKey' => (static function () use ($spec) {
                $exp = ParagonIE_Sodium_Core_AES::keySchedule(hex2bin($spec['key']))->expand();
                $q = ParagonIE_Sodium_Core_AES_Block::fromArray($spec['q']);
                ParagonIE_Sodium_Core_AES::addRoundKey($q, $exp, $spec['offset']);
                return wprs_sodium_aes_block_state($q);
            })(),
            'bitsliceEncryptBlock', 'bitsliceDecryptBlock' => (static function () use ($spec, $op) {
                $exp = ParagonIE_Sodium_Core_AES::keySchedule(hex2bin($spec['key']))->expand();
                $q = ParagonIE_Sodium_Core_AES_Block::fromArray($spec['q']);
                if ($op === 'bitsliceEncryptBlock') {
                    ParagonIE_Sodium_Core_AES::bitsliceEncryptBlock($exp, $q);
                } else {
                    ParagonIE_Sodium_Core_AES::bitsliceDecryptBlock($exp, $q);
                }
                return wprs_sodium_aes_block_state($q);
            })(),
            'encryptBlockECB' => ['hex' => bin2hex(ParagonIE_Sodium_Core_AES::encryptBlockECB(hex2bin($spec['msg']), hex2bin($spec['key'])))],
            'decryptBlockECB' => ['hex' => bin2hex(ParagonIE_Sodium_Core_AES::decryptBlockECB(hex2bin($spec['msg']), hex2bin($spec['key'])))],
            'aesRound' => ['hex' => bin2hex(ParagonIE_Sodium_Core_AES::aesRound(hex2bin($spec['x']), hex2bin($spec['y'])))],
            'doubleRound' => (static function () use ($spec) {
                [$o0, $o1] = ParagonIE_Sodium_Core_AES::doubleRound(hex2bin($spec['b0']), hex2bin($spec['rk0']), hex2bin($spec['b1']), hex2bin($spec['rk1']));
                return [['hex' => bin2hex($o0)], ['hex' => bin2hex($o1)]];
            })(),
        };
        return ['ok' => $res];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}

function wprs_sodium_aegis_hexlist(array $items): array {
    return array_map(static fn($v) => bin2hex($v), array_values($items));
}

function wprs_sodium_aegis(array $spec): array {
    set_error_handler(static fn() => true);
    try {
        $op = $spec['op'];
        $kind = $spec['kind'];
        $cls = $kind === '128L' ? 'ParagonIE_Sodium_Core_AEGIS_State128L' : 'ParagonIE_Sodium_Core_AEGIS_State256';
        $core = $kind === '128L' ? 'ParagonIE_Sodium_Core_AEGIS128L' : 'ParagonIE_Sodium_Core_AEGIS256';
        if (!empty($spec['core'])) {
            // Autoloading the core class is what defines SODIUM_COMPAT_AEGIS_C0/C1.
            class_exists($core);
        }
        $res = match ($op) {
            'state_ops' => (static function () use ($spec, $cls) {
                $start = $spec['start'];
                if (isset($start['init'])) {
                    $st = $cls::init(hex2bin($start['init']['key']), hex2bin($start['init']['nonce']));
                } elseif (isset($start['unit'])) {
                    $st = $cls::initForUnitTests(array_map('hex2bin', $start['unit']));
                } else {
                    $st = new $cls();
                }
                $results = [];
                foreach ($spec['ops'] as $step) {
                    try {
                        $val = match ($step[0]) {
                            'getState' => wprs_sodium_aegis_hexlist($st->getState()),
                            'absorb' => (static function () use ($st, $step) { $st->absorb(hex2bin($step[1])); return null; })(),
                            'dec' => bin2hex($st->dec(hex2bin($step[1]))),
                            'decPartial' => bin2hex($st->decPartial(hex2bin($step[1]))),
                            'enc' => bin2hex($st->enc(hex2bin($step[1]))),
                            'finalize' => bin2hex($st->finalize($step[1], $step[2])),
                            'update' => (static function () use ($st, $step) {
                                if (count($step) === 3) { $st->update(hex2bin($step[1]), hex2bin($step[2])); } else { $st->update(hex2bin($step[1])); }
                                return null;
                            })(),
                        };
                        $results[] = ['ok' => $val];
                    } catch (Throwable $e) {
                        $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                    }
                }
                return ['results' => $results, 'state' => wprs_sodium_aegis_hexlist($st->getState())];
            })(),
            'init' => wprs_sodium_aegis_hexlist($core::init(hex2bin($spec['key']), hex2bin($spec['nonce']))->getState()),
            'encrypt' => (static function () use ($spec, $core) {
                [$ct, $tag] = $core::encrypt(hex2bin($spec['msg']), hex2bin($spec['ad']), hex2bin($spec['key']), hex2bin($spec['nonce']));
                return ['ct' => bin2hex($ct), 'tag' => bin2hex($tag)];
            })(),
            'roundtrip' => (static function () use ($spec, $core) {
                $key = hex2bin($spec['key']);
                $nonce = hex2bin($spec['nonce']);
                $ad = hex2bin($spec['ad']);
                [$ct, $tag] = $core::encrypt(hex2bin($spec['msg']), $ad, $key, $nonce);
                $t = $spec['tamper'] ?? null;
                if ($t !== null) {
                    $flip = static function (string $s, int $i): string {
                        if ($s === '') { return $s; }
                        $i %= strlen($s);
                        $s[$i] = chr(ord($s[$i]) ^ 1);
                        return $s;
                    };
                    if ($t[0] === 'ct') { $ct = $flip($ct, $t[1]); }
                    elseif ($t[0] === 'tag') { $tag = $flip($tag, $t[1]); }
                    elseif ($t[0] === 'ad') { $ad = $flip($ad, $t[1]); }
                    elseif ($t[0] === 'trunc') { $tag = substr($tag, 0, $t[1]); }
                }
                try {
                    $dec = ['ok' => bin2hex($core::decrypt($ct, $tag, $ad, $key, $nonce))];
                } catch (Throwable $e) {
                    $dec = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                }
                return ['ct' => bin2hex($ct), 'tag' => bin2hex($tag), 'dec' => $dec];
            })(),
            'decrypt' => ['hex' => bin2hex($core::decrypt(hex2bin($spec['ct']), hex2bin($spec['tag']), hex2bin($spec['ad']), hex2bin($spec['key']), hex2bin($spec['nonce'])))],
        };
        return ['ok' => $res];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}

class Wprs_Ristretto_Expose extends ParagonIE_Sodium_Core_Ristretto255 {
    public static function h2c_string_to_hash_sha256($hLen, $ctx, $msg) { return parent::h2c_string_to_hash_sha256($hLen, $ctx, $msg); }
    public static function h2c_string_to_hash_sha512($hLen, $ctx, $msg) { return parent::h2c_string_to_hash_sha512($hLen, $ctx, $msg); }
    public static function _string_to_element($ctx, $msg, $hash_alg) { return parent::_string_to_element($ctx, $msg, $hash_alg); }
}

class Wprs_Crypto_Expose extends ParagonIE_Sodium_Crypto {
    public static function scalarmult_throw_if_zero($q) { return parent::scalarmult_throw_if_zero($q); }
}

class Wprs_Crypto32_Expose extends ParagonIE_Sodium_Crypto32 {
    public static function scalarmult_throw_if_zero($q) { return parent::scalarmult_throw_if_zero($q); }
}

class Wprs_Compat_Expose extends ParagonIE_Sodium_Compat {
    public static function use_fallback($sodium_func_name = '') { return parent::use_fallback($sodium_func_name); }
    public static function useNewSodiumAPI() { return parent::useNewSodiumAPI(); }
}

function wprs_refs(array &$a): array {
    $r = [];
    foreach ($a as $k => &$v) { $r[$k] = &$v; }
    return $r;
}

function wprs_compat_summarize(string $fn, $ret, array $args, array $spec) {
    $K = 'ParagonIE_Sodium_Crypto';
    $C = 'ParagonIE_Sodium_Compat';
    if (str_ends_with($fn, '_keygen')) { return ['len' => strlen($ret)]; }
    switch ($fn) {
        case 'randombytes_buf': return ['len' => strlen($ret)];
        case 'randombytes_uniform': return ['in_range' => $ret >= 0 && $ret < (int) $args[0]];
        case 'randombytes_random16': return ['in_range' => $ret >= 0 && $ret <= 65535];
        case 'crypto_sign_keypair':
            $pk = ParagonIE_Sodium_Core_Ed25519::publickey_from_secretkey(substr($ret, 0, 32));
            return ['len' => strlen($ret), 'consistent' => substr($ret, 32, 32) === $pk && substr($ret, 64, 32) === $pk];
        case 'crypto_box_keypair':
        case 'crypto_kx_keypair':
            return ['len' => strlen($ret), 'consistent' => $K::scalarmult_base(substr($ret, 0, 32)) === substr($ret, 32, 32)];
        case 'ristretto255_random': return ['len' => strlen($ret), 'valid' => $C::ristretto255_is_valid_point($ret)];
        case 'ristretto255_scalar_random':
            return ['len' => strlen($ret), 'lt_l' => ParagonIE_Sodium_Core_Ed25519::check_S_lt_L($ret), 'top_clear' => (ord($ret[31]) & 0xe0) === 0, 'nonzero' => $ret !== str_repeat("\0", 32)];
        case 'crypto_secretstream_xchacha20poly1305_init_push':
            return ['hlen' => strlen($ret[1]), 'same' => $C::crypto_secretstream_xchacha20poly1305_init_pull($ret[1], $args[0]) === $ret[0]];
        case 'crypto_box_seal':
            $o = ['len' => strlen($ret)];
            if (isset($spec['open_seed'])) {
                $o['opens'] = $C::crypto_box_seal_open($ret, $C::crypto_box_seed_keypair(hex2bin($spec['open_seed']))) === $args[0];
            }
            return $o;
    }
    return wprs_curve_out($ret);
}

function wprs_lib_load(): void {
    static $loaded = false;
    if ($loaded) { return; }
    $loaded = true;
    $base = ABSPATH . WPINC . '/sodium_compat/lib/';
    foreach ([['php72compat.php', 'wprs_lib_'], ['sodium_compat.php', 'wprs_lib_ns_'], ['ristretto255.php', 'wprs_lib_'], ['stream-xchacha20.php', 'wprs_lib_'], ['php84compat.php', 'wprs_lib_']] as [$file, $prefix]) {
        // The polyfills only define their functions when ext-sodium lacks them; load renamed copies.
        $code = file_get_contents($base . $file);
        $code = preg_replace('/^namespace Sodium;\s*$/m', '', $code);
        $code = preg_replace('/^use ParagonIE_Sodium_Compat;\s*$/m', '', $code);
        $code = preg_replace('/^require_once .*$/m', '', $code);
        $code = preg_replace('/^if \(!is_callable\([^\n]*\)\) \{\s*$/m', '{', $code);
        $code = preg_replace('/^(\s*)function (\w+)\(/m', '$1function ' . $prefix . '$2(', $code);
        eval('?>' . $code);
    }
}

class Wprs_SMTP extends \PHPMailer\PHPMailer\SMTP {
    public function wprs_set(string $prop, $v): void { $this->$prop = $v; }
    public function wprs_get(string $prop) { return $this->$prop; }
    public function wprs_call(string $m, array $a) {
        $r = new ReflectionMethod(\PHPMailer\PHPMailer\SMTP::class, $m);
        $r->setAccessible(true);
        return $r->invokeArgs($this, $a);
    }
}

function wprs_mock_tcp_start(array $server_spec): array {
    $py = <<<'PY'
import json, socket, sys
spec = json.loads(sys.stdin.read())
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(('127.0.0.1', 0))
s.listen(1)
s.settimeout(5.0)
print(s.getsockname()[1], flush=True)
received = bytearray()
try:
    conn, _ = s.accept()
    conn.settimeout(2.0)
    g = spec.get('greeting', '')
    if g:
        conn.sendall(g.encode('latin1'))
    buf = bytearray()
    def read_line():
        while True:
            idx = buf.find(b'\n')
            if idx != -1:
                line = bytes(buf[:idx+1])
                del buf[:idx+1]
                return line
            chunk = conn.recv(4096)
            if not chunk:
                line = bytes(buf)
                buf.clear()
                return line
            buf.extend(chunk)
    for step in spec.get('replies', []):
        mode, reply = step[0], step[1]
        if mode == 'line':
            line = read_line()
            received.extend(line)
        elif mode == 'dot':
            while True:
                line = read_line()
                received.extend(line)
                if not line or line == b'.\r\n' or line == b'.\n':
                    break
        elif mode == 'raw':
            chunk = conn.recv(4096)
            received.extend(chunk)
        if reply:
            conn.sendall(reply.encode('latin1'))
        if mode == 'close':
            break
    conn.close()
except Exception:
    pass
s.close()
print(received.hex(), flush=True)
PY;
    $proc = proc_open(
        ['python3', '-u', '-c', $py],
        [0 => ['pipe', 'r'], 1 => ['pipe', 'w'], 2 => ['pipe', 'w']],
        $pipes
    );
    fwrite($pipes[0], json_encode($server_spec));
    fclose($pipes[0]);
    $port = (int) trim(fgets($pipes[1]));
    return ['proc' => $proc, 'stdout' => $pipes[1], 'stderr' => $pipes[2], 'port' => $port];
}

function wprs_mock_tcp_finish(array $srv): string {
    $hex = trim((string) stream_get_contents($srv['stdout']));
    fclose($srv['stdout']);
    fclose($srv['stderr']);
    proc_close($srv['proc']);
    return $hex;
}

function wprs_ensure_oauth_stubs(): void {
    if (!class_exists('League\\OAuth2\\Client\\Grant\\RefreshToken', false)) {
        eval('namespace League\\OAuth2\\Client\\Grant; class RefreshToken { public function __toString() { return "refresh_token"; } }');
    }
    if (!class_exists('Wprs_Mock_AccessToken', false)) {
        eval('
            class Wprs_Mock_AccessToken {
                public string $val;
                public bool $expired;
                public function __construct(string $val, bool $expired = false) { $this->val = $val; $this->expired = $expired; }
                public function hasExpired(): bool { return $this->expired; }
                public function __toString(): string { return $this->val; }
            }
            class Wprs_Mock_OAuthProvider {
                public array $queue;
                public array $calls = [];
                public function __construct(array $queue) { $this->queue = $queue; }
                public function getAccessToken($grant, array $opts = []) {
                    $this->calls[] = [get_class($grant), $opts["refresh_token"] ?? ""];
                    $item = array_shift($this->queue);
                    if (isset($item["throw"])) { throw new \\RuntimeException($item["throw"]); }
                    return new Wprs_Mock_AccessToken($item["token"], !empty($item["expired"]));
                }
            }
            class Wprs_Static_OAuthTokenProvider implements \\PHPMailer\\PHPMailer\\OAuthTokenProvider {
                public ?string $tok;
                public ?string $err;
                public function __construct(?string $tok, ?string $err = null) { $this->tok = $tok; $this->err = $err; }
                public function getOauth64() {
                    if ($this->err !== null) { throw new \\RuntimeException($this->err); }
                    return $this->tok;
                }
            }
            class Wprs_OAuth_Expose extends \\PHPMailer\\PHPMailer\\OAuth {
                public function expose_getGrant() { return $this->getGrant(); }
                public function expose_getToken() { return $this->getToken(); }
                public function expose_expire(): void { if ($this->oauthToken !== null) { $this->oauthToken->expired = true; } }
            }
        ');
    }
}

class Wprs_Test_ID3_Handler extends getid3_handler {
    public function Analyze() {
        $this->getid3->info['analyzed_end'] = $this->getid3->info['avdataend'];
        return true;
    }
    public function expose_call(string $m, array $a) {
        $r = new ReflectionMethod($this, $m);
        $r->setAccessible(true);
        return $r->invokeArgs($this, $a);
    }
}

function wprs_id3_make_tmp(array $files): string {
    $dir = sys_get_temp_dir() . '/wprs-id3-' . getmypid() . '-' . uniqid('', true);
    mkdir($dir, 0777, true);
    foreach ($files as $name => $content) {
        $bytes = is_array($content) && isset($content['hex']) ? hex2bin($content['hex']) : (string) $content;
        file_put_contents($dir . '/' . $name, $bytes);
    }
    return $dir;
}

function wprs_id3_rm_tmp(string $dir): void {
    if (!is_dir($dir)) { return; }
    foreach (scandir($dir) as $f) {
        if ($f === '.' || $f === '..') { continue; }
        $p = $dir . '/' . $f;
        if (is_dir($p)) { wprs_id3_rm_tmp($p); } else { @unlink($p); }
    }
    @rmdir($dir);
}

function wprs_id3_sub_tmp($val, string $dir) {
    if (is_string($val)) { return str_replace('<TMP>', $dir, $val); }
    if (is_array($val)) {
        if (isset($val['hex'])) { return hex2bin($val['hex']); }
        if (isset($val['array'])) {
            $out = [];
            foreach ($val['array'] as $pair) {
                $out[$pair[0]] = wprs_id3_sub_tmp($pair[1], $dir);
            }
            return $out;
        }
        return array_map(static fn($x) => wprs_id3_sub_tmp($x, $dir), $val);
    }
    return $val;
}

function wprs_id3_norm_tmp($val, string $dir, string $real) {
    if (is_string($val)) {
        $v = str_replace([$real, $dir], ['<TMP>', '<TMP>'], $val);
        return $v;
    }
    if (is_array($val)) {
        foreach ($val as $k => $v) {
            $val[$k] = wprs_id3_norm_tmp($v, $dir, $real);
        }
    }
    return $val;
}

function wprs_id3_lib_program(array $spec): array {
    $dir = wprs_id3_make_tmp($spec['files'] ?? []);
    $real = realpath($dir) ?: $dir;
    $fn = $spec['fn'];
    $args = array_map(static fn($x) => wprs_id3_sub_tmp($x, $dir), $spec['args'] ?? []);
    $extra = [];
    try {
        if ($fn === 'CopyTagsToComments') {
            $info = $args[0];
            $opt = $args[1] ?? true;
            $ret = wprs_sodium_run(static function () use (&$info, $opt) {
                return getid3_lib::CopyTagsToComments($info, $opt);
            });
            $extra['info'] = wprs_curve_out($info);
        } elseif ($fn === 'IncludeDependency') {
            $GLOBALS['GETID3_ERRORARRAY'] = [];
            $ret = wprs_sodium_run(static fn() => getid3_lib::IncludeDependency(...$args));
            $extra['errors'] = wprs_curve_out(wprs_id3_norm_tmp($GLOBALS['GETID3_ERRORARRAY'], $dir, $real));
        } elseif ($fn === 'SimpleXMLelement2array' && !empty($spec['from_xml'])) {
            $xml = simplexml_load_string($args[0], 'SimpleXMLElement', LIBXML_NOENT | LIBXML_NOCDATA);
            $ret = wprs_sodium_run(static fn() => getid3_lib::SimpleXMLelement2array($xml));
        } else {
            $ret = wprs_sodium_run(static fn() => getid3_lib::$fn(...$args));
            if ($fn === 'CopyFileParts' && isset($ret['ok']) && $ret['ok'] === true && isset($args[1]) && is_file($args[1])) {
                $extra['dest'] = bin2hex(file_get_contents($args[1]));
            }
        }
    } finally {
        wprs_id3_rm_tmp($dir);
    }
    if (isset($ret['ok'])) {
        // Normalize <TMP> in hex-encoded string returns
        if (is_array($ret['ok']) && isset($ret['ok']['hex'])) {
            $raw = hex2bin($ret['ok']['hex']);
            $ret['ok']['hex'] = bin2hex(str_replace([$real, $dir], ['<TMP>', '<TMP>'], $raw));
        }
    } elseif (isset($ret['thrown'])) {
        $ret['thrown'][1] = str_replace([$real, $dir], ['<TMP>', '<TMP>'], $ret['thrown'][1]);
    }
    return ['result' => $ret, 'extra' => $extra];
}

function wprs_id3_handler_program(array $spec): array {
    $dir = wprs_id3_make_tmp($spec['files'] ?? []);
    $real = realpath($dir) ?: $dir;
    $g = new getID3();
    $g->info = ['avdataoffset' => 0, 'avdataend' => 0];
    if (isset($spec['memory_limit'])) { $g->memory_limit = $spec['memory_limit']; }
    if (array_key_exists('save_attachments', $spec)) {
        $sa = $spec['save_attachments'];
        $g->option_save_attachments = is_string($sa) ? str_replace('<TMP>', $dir, $sa) : $sa;
    }
    if (isset($spec['open_file'])) {
        $p = str_replace('<TMP>', $dir, $spec['open_file']);
        $g->fp = fopen($p, 'rb');
        $sz = filesize($p);
        $g->info['filesize'] = $sz;
        $g->info['avdataoffset'] = 0;
        $g->info['avdataend'] = $sz;
    }
    $h = new Wprs_Test_ID3_Handler($g, $spec['call_module'] ?? null);
    $results = [];
    try {
        foreach ($spec['ops'] as $step) {
            $m = $step[0];
            $args = array_map(static fn($x) => wprs_id3_sub_tmp($x, $dir), array_slice($step, 1));
            $res = wprs_sodium_run(static function () use ($h, $m, $args) {
                return $h->expose_call($m, $args);
            });
            if (isset($res['ok']) && is_array($res['ok']) && isset($res['ok']['hex'])) {
                $raw = hex2bin($res['ok']['hex']);
                $res['ok']['hex'] = bin2hex(str_replace([$real, $dir], ['<TMP>', '<TMP>'], $raw));
            } elseif (isset($res['thrown'])) {
                $res['thrown'][1] = str_replace([$real, $dir], ['<TMP>', '<TMP>'], $res['thrown'][1]);
            }
            $results[] = $res;
        }
        $saved_files = [];
        if (!empty($spec['check_file'])) {
            $cp = str_replace('<TMP>', $dir, $spec['check_file']);
            $saved_files[$spec['check_file']] = is_file($cp) ? bin2hex(file_get_contents($cp)) : null;
        }
    } finally {
        if (is_resource($g->fp)) { fclose($g->fp); }
        wprs_id3_rm_tmp($dir);
    }
    $info_norm = wprs_id3_norm_tmp($g->info, $dir, $real);
    return ['results' => $results, 'info' => wprs_curve_out($info_norm), 'saved' => $saved_files];
}

function wprs_ensure_mailer_stubs(): void {
    wprs_ensure_oauth_stubs();
    if (!function_exists('PHPMailer\\PHPMailer\\mail')) {
        eval('
            namespace PHPMailer\\PHPMailer;
            function mail($to, $subject, $body, $header = "", $params = "") {
                if (array_key_exists("wprs_mail_stub", $GLOBALS) && $GLOBALS["wprs_mail_stub"] !== null) {
                    $GLOBALS["wprs_mail_calls"][] = [$to, $subject, $body, $header, func_num_args() >= 5 ? $params : null];
                    return (bool) $GLOBALS["wprs_mail_stub"];
                }
                return func_num_args() >= 5 ? \\mail($to, $subject, $body, $header, $params) : \\mail($to, $subject, $body, $header);
            }
            function time() {
                if (isset($GLOBALS["wprs_fixed_time"])) {
                    return (int) $GLOBALS["wprs_fixed_time"];
                }
                return \\time();
            }
        ');
    }
}

function wprs_mailer_send_program(array $spec): array {
    wprs_ensure_mailer_stubs();
    $pm = \PHPMailer\PHPMailer\PHPMailer::class;
    (static function () { self::$validator = 'php'; self::$language = []; self::$LE = "\r\n"; })->bindTo(null, $pm)();
    $GLOBALS['wprs_fixed_time'] = (int) ($spec['now'] ?? 1700000000);
    $GLOBALS['wprs_mail_stub'] = $spec['mail_result'] ?? true;
    $GLOBALS['wprs_mail_calls'] = [];

    $srv = isset($spec['server']) ? wprs_mock_tcp_start($spec['server']) : null;
    $port = $srv ? $srv['port'] : 0;

    $m = new \PHPMailer\PHPMailer\PHPMailer($spec['exceptions'] ?? false);
    $results = [];
    $all_out = '';
    foreach ($spec['ops'] as $step) {
        try {
            $kind = $step[0];
            if ($kind === 'set') {
                $prop = $step[1];
                $val = $step[2];
                if (is_array($val) && isset($val['port'])) {
                    $val = $port;
                } elseif (is_string($val) && $port > 0) {
                    $val = str_replace('<PORT>', (string) $port, $val);
                } else {
                    $val = wprs_sodium_in($val);
                }
                (function () use ($prop, $val) { $this->$prop = $val; })->call($m);
                $results[] = ['ok' => null];
                continue;
            }
            if ($kind === 'smtp_error') {
                $s = $m->getSMTPInstance();
                $r = new ReflectionMethod(\PHPMailer\PHPMailer\SMTP::class, 'setError');
                $r->setAccessible(true);
                $r->invokeArgs($s, array_slice($step, 1));
                $results[] = ['ok' => null];
                continue;
            }
            if ($kind === 'state') {
                $keys = $step[1] ?? ['ErrorInfo', 'error_count', 'MIMEHeader', 'MIMEBody', 'mailHeader', 'UseSMTPUTF8'];
                $st = [];
                foreach ($keys as $k) {
                    $v = (function () use ($k) { return $this->$k; })->call($m);
                    if (is_object($v)) { $v = true; }
                    $st[$k] = wprs_curve_out($v);
                }
                $results[] = ['ok' => $st];
                continue;
            }
            $method = $step[1];
            $args = array_map(static function ($x) use ($port) {
                if (is_array($x) && isset($x['port'])) { return $port; }
                if (is_array($x) && isset($x['oauth'])) {
                    $o = $x['oauth'];
                    return new Wprs_Static_OAuthTokenProvider($o['ok'] ?? null, $o['throw'] ?? null);
                }
                if (is_array($x) && isset($x['smtp_new'])) {
                    return new \PHPMailer\PHPMailer\SMTP();
                }
                return wprs_sodium_in($x);
            }, array_slice($step, 2));
            ob_start();
            try {
                if ($method === '__destruct') {
                    $m->__destruct();
                    $val = null;
                } else {
                    $r = new ReflectionMethod(\PHPMailer\PHPMailer\PHPMailer::class, $method);
                    $r->setAccessible(true);
                    $val = $r->invokeArgs($m, $args);
                }
            } finally {
                $o = ob_get_clean();
                $all_out .= preg_replace('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/m', 'TS', $o);
            }
            if ($val instanceof \PHPMailer\PHPMailer\SMTP) {
                $val = 'SMTP';
            } elseif ($val instanceof \PHPMailer\PHPMailer\OAuthTokenProvider) {
                $val = 'OAuthTokenProvider';
            }
            $results[] = ['ok' => wprs_curve_out($val)];
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
    }
    ob_start();
    $m->smtpClose();
    ob_end_clean();
    $sent = $srv ? wprs_mock_tcp_finish($srv) : '';
    if ($port > 0) {
        $all_out = str_replace((string) $port, '<PORT>', $all_out);
    }
    $mail_calls = $GLOBALS['wprs_mail_calls'];
    unset($GLOBALS['wprs_fixed_time'], $GLOBALS['wprs_mail_stub'], $GLOBALS['wprs_mail_calls']);
    (static function () { self::$validator = 'php'; self::$language = []; self::$LE = "\r\n"; })->bindTo(null, $pm)();
    return [
        'results' => $results,
        'output' => $all_out,
        'sent' => $sent,
        'mail_calls' => wprs_curve_out($mail_calls),
    ];
}

function wprs_oauth_program(array $spec): array {
    wprs_ensure_oauth_stubs();
    if (array_key_exists('provider_token', $spec)) {
        $p = new Wprs_Static_OAuthTokenProvider($spec['provider_token'], $spec['provider_err'] ?? null);
        return ['results' => [wprs_sodium_run(static fn() => $p->getOauth64())]];
    }
    $prov = new Wprs_Mock_OAuthProvider($spec['tokens'] ?? []);
    $opts = [
        'provider' => $prov,
        'userName' => $spec['userName'] ?? '',
        'clientSecret' => $spec['clientSecret'] ?? '',
        'clientId' => $spec['clientId'] ?? '',
        'refreshToken' => $spec['refreshToken'] ?? '',
    ];
    $oauth = new Wprs_OAuth_Expose($opts);
    $results = [];
    foreach ($spec['ops'] as $op) {
        $results[] = wprs_sodium_run(static function () use ($oauth, $op) {
            return match ($op[0]) {
                'getGrant' => get_class($oauth->expose_getGrant()),
                'getToken' => (string) $oauth->expose_getToken(),
                'getOauth64' => $oauth->getOauth64(),
                'expire' => (static function () use ($oauth) { $oauth->expose_expire(); return null; })(),
            };
        });
    }
    return ['results' => $results, 'calls' => $prov->calls];
}

function wprs_pop3_net_program(array $spec): array {
    $srv = isset($spec['server']) ? wprs_mock_tcp_start($spec['server']) : null;
    $port = $srv ? $srv['port'] : 0;
    $pop = new \PHPMailer\PHPMailer\POP3();
    $results = [];
    ob_start();
    try {
        foreach ($spec['ops'] as $step) {
            try {
                if ($step[0] === 'set') {
                    $v = wprs_sodium_in($step[2]);
                    (function () use ($step, $v) { $this->{$step[1]} = $v; })->call($pop);
                    $results[] = ['ok' => null];
                    continue;
                }
                $args = array_map(static function ($x) use ($port) {
                    if (is_array($x) && isset($x['port'])) { return $port; }
                    return wprs_sodium_in($x);
                }, array_slice($step, 2));
                if ($step[0] === 'static') {
                    $m = $step[1];
                    $val = \PHPMailer\PHPMailer\POP3::$m(...$args);
                } else {
                    $m = $step[1];
                    $r = new ReflectionMethod(\PHPMailer\PHPMailer\POP3::class, $m);
                    $r->setAccessible(true);
                    $val = $r->invokeArgs($pop, $args);
                }
                $results[] = ['ok' => wprs_curve_out($val)];
            } catch (Throwable $e) {
                $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
            }
        }
    } finally {
        $out = ob_get_clean();
    }
    $sent = $srv ? wprs_mock_tcp_finish($srv) : '';
    $state = (function () {
        $v = get_object_vars($this);
        $v['pop_conn'] = is_resource($v['pop_conn']) ? true : $v['pop_conn'];
        return $v;
    })->call($pop);
    if ($port > 0) {
        $out = str_replace((string) $port, '<PORT>', $out);
        if ($state['port'] === $port) { $state['port'] = '<PORT>'; }
    }
    return ['results' => $results, 'state' => wprs_curve_out($state), 'output' => $out, 'sent' => $sent];
}

function wprs_smtp_program(array $spec): array {
    wprs_ensure_oauth_stubs();
    $srv = isset($spec['server']) ? wprs_mock_tcp_start($spec['server']) : null;
    $port = $srv ? $srv['port'] : 0;
    $smtp = new Wprs_SMTP();
    $results = [];
    $all_out = '';
    foreach ($spec['ops'] as $step) {
        try {
            $val = match ($step[0]) {
                'set' => (static function () use ($smtp, $step) { $smtp->wprs_set($step[1], wprs_sodium_in($step[2])); return null; })(),
                'call' => (static function () use ($smtp, $step, $port, &$all_out) {
                    $args = array_map(static function ($x) use ($port) {
                        if (is_array($x) && isset($x['port'])) { return $port; }
                        if (is_array($x) && isset($x['oauth'])) {
                            $o = $x['oauth'];
                            return new Wprs_Static_OAuthTokenProvider($o['ok'] ?? null, $o['throw'] ?? null);
                        }
                        return wprs_sodium_in($x);
                    }, array_slice($step, 2));
                    if ($step[1] === 'iterateLines') {
                        return iterator_to_array($smtp->wprs_call('iterateLines', $args), false);
                    }
                    if ($step[1] === 'edebug') {
                        ob_start();
                        try { $smtp->wprs_call('edebug', $args); } finally { $o = ob_get_clean(); }
                        return preg_replace('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/m', 'TS', $o);
                    }
                    if ($step[1] === 'errorHandler') {
                        ob_start();
                        try { $smtp->wprs_call('errorHandler', $args); } finally { $o = ob_get_clean(); }
                        return preg_replace('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/m', 'TS', $o);
                    }
                    ob_start();
                    try {
                        $res = $smtp->wprs_call($step[1], $args);
                    } finally {
                        $o = ob_get_clean();
                        $all_out .= preg_replace('/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/m', 'TS', $o);
                    }
                    if ($step[1] === 'getSMTPConnection') {
                        if (is_resource($res)) {
                            $smtp->wprs_set('smtp_conn', $res);
                            return true;
                        }
                        return false;
                    }
                    return $res;
                })(),
                'state' => (static function () use ($smtp) {
                    $o = [];
                    foreach (['do_debug', 'Debugoutput', 'do_verp', 'do_smtputf8', 'Timeout', 'Timelimit', 'last_smtp_transaction_id', 'error', 'helo_rply', 'server_caps', 'last_reply'] as $p) {
                        $o[$p] = wprs_curve_out($smtp->wprs_get($p));
                    }
                    return $o;
                })(),
            };
            $results[] = ['ok' => in_array($step[0], ['state'], true) ? $val : wprs_curve_out($val)];
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
    }
    if ($srv) {
        ob_start();
        $smtp->close();
        ob_end_clean();
        $sent = wprs_mock_tcp_finish($srv);
        if ($port > 0) {
            $all_out = str_replace((string) $port, '<PORT>', $all_out);
        }
        return ['results' => $results, 'output' => $all_out, 'sent' => $sent];
    }
    return ['results' => $results];
}

function wprs_curve_limbs(ParagonIE_Sodium_Core_Curve25519_Fe $v): array {
    return [$v->e0, $v->e1, $v->e2, $v->e3, $v->e4, $v->e5, $v->e6, $v->e7, $v->e8, $v->e9];
}

function wprs_curve_arg($v, bool $core32 = false) {
    if (!is_array($v)) {
        return wprs_sodium_in($v);
    }
    $prefix = $core32 ? 'ParagonIE_Sodium_Core32_' : 'ParagonIE_Sodium_Core_';
    $fe = $core32
        ? static fn(array $limbs) => ParagonIE_Sodium_Core32_Curve25519_Fe::fromIntArray($limbs)
        : static fn(array $limbs) => ParagonIE_Sodium_Core_Curve25519_Fe::fromArray($limbs);
    if (isset($v['fe'])) {
        return $fe($v['fe']);
    }
    $C = $prefix . 'Curve25519';
    if (isset($v['p3'])) { $cls = $C . '_Ge_P3'; return new $cls(...array_map($fe, $v['p3'])); }
    if (isset($v['p2'])) { $cls = $C . '_Ge_P2'; return new $cls(...array_map($fe, $v['p2'])); }
    if (isset($v['p1p1'])) { $cls = $C . '_Ge_P1p1'; return new $cls(...array_map($fe, $v['p1p1'])); }
    if (isset($v['cached'])) { $cls = $C . '_Ge_Cached'; return new $cls(...array_map($fe, $v['cached'])); }
    if (isset($v['precomp'])) { $cls = $C . '_Ge_Precomp'; return new $cls(...array_map($fe, $v['precomp'])); }
    if (isset($v['scalarbase'])) { return $C::ge_scalarmult_base(hex2bin($v['scalarbase'])); }
    $E = $prefix . 'Ed25519';
    $tamper = static function (string $s, $idx): string {
        if ($idx === null || $s === '') { return $s; }
        $idx %= strlen($s);
        $s[$idx] = chr(ord($s[$idx]) ^ 1);
        return $s;
    };
    $K = $core32 ? 'ParagonIE_Sodium_Crypto32' : 'ParagonIE_Sodium_Crypto';
    $flip = static function (string $s, $idx): string {
        if ($idx === null || $s === '') { return $s; }
        $idx %= strlen($s);
        $s[$idx] = chr(ord($s[$idx]) ^ 1);
        return $s;
    };
    if (isset($v['call'])) {
        $c = $v['call'];
        $cargs = array_map('wprs_curve_arg', $c['args']);
        $r = call_user_func_array(['ParagonIE_Sodium_Compat', $c['fn']], wprs_refs($cargs));
        if (isset($c['pick'])) { $r = $r[$c['pick']]; }
        return $flip($r, $c['tamper'] ?? null);
    }
    if (isset($v['seed_keypair'])) { return $K::box_seed_keypair(hex2bin($v['seed_keypair'])); }
    if (isset($v['bsk_of'])) { return substr($K::box_seed_keypair(hex2bin($v['bsk_of'])), 0, 32); }
    if (isset($v['bpk_of'])) { return substr($K::box_seed_keypair(hex2bin($v['bpk_of'])), 32, 32); }
    if (isset($v['keypair_of'])) {
        [$a, $b] = $v['keypair_of'];
        return substr($K::box_seed_keypair(hex2bin($a)), 0, 32) . substr($K::box_seed_keypair(hex2bin($b)), 32, 32);
    }
    if (isset($v['secretbox_of'])) {
        [$m, $n, $k, $t] = $v['secretbox_of'];
        return $flip($K::secretbox(hex2bin($m), hex2bin($n), hex2bin($k)), $t);
    }
    if (isset($v['xsecretbox_of'])) {
        [$m, $n, $k, $t] = $v['xsecretbox_of'];
        return $flip($K::secretbox_xchacha20poly1305(hex2bin($m), hex2bin($n), hex2bin($k)), $t);
    }
    if (isset($v['box_of'])) {
        [$m, $n, $sa, $sb, $t] = $v['box_of'];
        $kp = substr($K::box_seed_keypair(hex2bin($sa)), 0, 32) . substr($K::box_seed_keypair(hex2bin($sb)), 32, 32);
        return $flip($K::box(hex2bin($m), hex2bin($n), $kp), $t);
    }
    if (isset($v['aead_of'])) {
        [$kind, $m, $ad, $n, $k, $t] = $v['aead_of'];
        $fn = ['chacha' => 'aead_chacha20poly1305_encrypt', 'ietf' => 'aead_chacha20poly1305_ietf_encrypt', 'xchacha' => 'aead_xchacha20poly1305_ietf_encrypt'][$kind];
        return $flip($K::$fn(hex2bin($m), hex2bin($ad), hex2bin($n), hex2bin($k)), $t);
    }
    if (isset($v['auth_of'])) {
        [$m, $k, $t] = $v['auth_of'];
        return $flip($K::auth(hex2bin($m), hex2bin($k)), $t);
    }
    if (isset($v['sealed_of'])) {
        [$m, $seed, $t] = $v['sealed_of'];
        $pk = substr($K::box_seed_keypair(hex2bin($seed)), 32, 32);
        return $flip($K::box_seal(hex2bin($m), $pk), $t);
    }
    if (isset($v['gh_ctx'])) {
        [$key, $outlen, $msgs] = $v['gh_ctx'];
        $ctx = $K::generichash_init(hex2bin($key), $outlen);
        foreach ($msgs as $m) { $ctx = $K::generichash_update($ctx, hex2bin($m)); }
        return $ctx;
    }
    if (isset($v['stream_state'])) {
        [$key, $header] = $v['stream_state'];
        return $K::secretstream_xchacha20poly1305_init_pull(hex2bin($key), hex2bin($header));
    }
    if (isset($v['rpoint_of'])) { return ParagonIE_Sodium_Core_Ristretto255::scalarmult_ristretto255_base(hex2bin($v['rpoint_of'])); }
    if (isset($v['pk_of'])) { return $E::publickey_from_secretkey(hex2bin($v['pk_of'])); }
    if (isset($v['sk_of'])) { $seed = hex2bin($v['sk_of']); return $seed . $E::publickey_from_secretkey($seed); }
    if (isset($v['sig_msg'])) {
        [$seed, $msg, $t] = $v['sig_msg'];
        $seed = hex2bin($seed);
        return $tamper($E::sign(hex2bin($msg), $seed . $E::publickey_from_secretkey($seed)), $t);
    }
    if (isset($v['sig_of'])) {
        [$seed, $msg, $t] = $v['sig_of'];
        $seed = hex2bin($seed);
        return $tamper($E::sign_detached(hex2bin($msg), $seed . $E::publickey_from_secretkey($seed)), $t);
    }
    if (isset($v['p3bytes_of'])) { return $C::ge_p3_tobytes(wprs_curve_arg($v['p3bytes_of'], $core32)); }
    if (isset($v['cached_of'])) { return $C::ge_p3_to_cached(wprs_curve_arg($v['cached_of'], $core32)); }
    if (isset($v['p2_of'])) { return $C::ge_p3_to_p2(wprs_curve_arg($v['p2_of'], $core32)); }
    if (isset($v['p1p1_dbl_of'])) { return $C::ge_p3_dbl(wprs_curve_arg($v['p1p1_dbl_of'], $core32)); }
    if (isset($v['cachedlist'])) {
        return array_map(static fn($k) => $C::ge_p3_to_cached($C::ge_scalarmult_base(hex2bin($k))), $v['cachedlist']);
    }
    if (isset($v['precomp_select'])) { return $C::ge_select($v['precomp_select'][0], $v['precomp_select'][1]); }
    return wprs_sodium_in($v);
}

function wprs_c32_fe_limbs(ParagonIE_Sodium_Core32_Curve25519_Fe $v): array {
    $limbs = [];
    for ($i = 0; $i < 10; ++$i) {
        $n = $v->offsetExists($i) ? (int) $v->offsetGet($i)->toInt() : 0;
        if ($n >= 0x80000000) {
            $n -= 0x100000000;
        }
        $limbs[] = $n;
    }
    return $limbs;
}

function wprs_curve_out($v) {
    if ($v instanceof ParagonIE_Sodium_Core_Curve25519_Fe) {
        return ['fe' => wprs_curve_limbs($v)];
    }
    if ($v instanceof ParagonIE_Sodium_Core32_Curve25519_Fe) {
        return ['fe' => wprs_c32_fe_limbs($v)];
    }
    foreach ([
        'P3' => ['p3', ['X', 'Y', 'Z', 'T']],
        'P2' => ['p2', ['X', 'Y', 'Z']],
        'P1p1' => ['p1p1', ['X', 'Y', 'Z', 'T']],
        'Cached' => ['cached', ['YplusX', 'YminusX', 'Z', 'T2d']],
        'Precomp' => ['precomp', ['yplusx', 'yminusx', 'xy2d']],
    ] as $cls => [$key, $props]) {
        if ($v instanceof ('ParagonIE_Sodium_Core_Curve25519_Ge_' . $cls)) {
            return [$key => array_map(static fn($p) => wprs_curve_limbs($v->$p), $props)];
        }
        if ($v instanceof ('ParagonIE_Sodium_Core32_Curve25519_Ge_' . $cls)) {
            return [$key => array_map(static fn($p) => wprs_c32_fe_limbs($v->$p), $props)];
        }
    }
    if (is_string($v)) {
        return ['hex' => bin2hex($v)];
    }
    if (is_array($v)) {
        return array_map('wprs_curve_out', $v);
    }
    return $v;
}

function wprs_curve_fe_limbs(ParagonIE_Sodium_Core_Curve25519_Fe $v): array {
    return [$v->e0, $v->e1, $v->e2, $v->e3, $v->e4, $v->e5, $v->e6, $v->e7, $v->e8, $v->e9];
}

function wprs_sodium_curve(array $spec): array {
    set_error_handler(static fn() => true);
    try {
        $op = $spec['op'];
        $res = match ($op) {
            'fe_ops' => (static function () use ($spec) {
                $init = $spec['init'];
                if (isset($init['ctor'])) {
                    $fe = new ParagonIE_Sodium_Core_Curve25519_Fe(...$init['ctor']);
                } else {
                    $fe = ParagonIE_Sodium_Core_Curve25519_Fe::fromArray(wprs_sodium_in($init['fromArray']));
                }
                $results = [];
                foreach ($spec['ops'] as $step) {
                    try {
                        $val = match ($step[0]) {
                            'set' => (static function () use ($fe, $step) { $fe->offsetSet(wprs_sodium_in($step[1]), wprs_sodium_in($step[2])); return null; })(),
                            'get' => $fe->offsetGet(wprs_sodium_in($step[1])),
                            'exists' => $fe->offsetExists(wprs_sodium_in($step[1])),
                            'unset' => (static function () use ($fe, $step) { $fe->offsetUnset(wprs_sodium_in($step[1])); return null; })(),
                            'debugInfo' => $fe->__debugInfo(),
                        };
                        $results[] = ['ok' => $val];
                    } catch (Throwable $e) {
                        $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                    }
                }
                return ['results' => $results, 'state' => wprs_curve_fe_limbs($fe)];
            })(),
            'fe_fn' => (static function () use ($spec) {
                $cls = $spec['cls'] ?? 'ParagonIE_Sodium_Core_Curve25519';
                $fn = $spec['fn'];
                $core32 = str_contains($cls, '32');
                $args = array_map(static fn($a) => wprs_curve_arg($a, $core32), $spec['args']);
                if ($fn === 'fe_cswap') {
                    [$f, $g, $b] = $args;
                    $cls::fe_cswap($f, $g, $b);
                    return ['f' => wprs_curve_out($f), 'g' => wprs_curve_out($g)];
                }
                if ($fn === 'seed_keypair') {
                    $pk = '';
                    $sk = '';
                    $ret = $cls::seed_keypair($pk, $sk, $args[0]);
                    return ['pk' => bin2hex($pk), 'sk' => bin2hex($sk), 'ret' => bin2hex($ret)];
                }
                if ($fn === 'keypair') {
                    $kp = $cls::keypair();
                    $pk = $cls::publickey_from_secretkey(substr($kp, 0, 32));
                    return ['len' => strlen($kp), 'consistent' => substr($kp, 32, 32) === $pk && substr($kp, 64, 32) === $pk];
                }
                if ($fn === 'scalar_random' || $fn === 'ristretto255_scalar_random') {
                    $r = $cls::{$fn}();
                    return ['len' => strlen($r), 'lt_l' => $cls::check_S_lt_L($r), 'top_clear' => (ord($r[31]) & 0xe0) === 0, 'nonzero' => $r !== str_repeat("\0", 32)];
                }
                if ($fn === 'box_keypair') {
                    $kp = $cls::box_keypair();
                    return ['len' => strlen($kp), 'consistent' => $cls::scalarmult_base(substr($kp, 0, 32)) === substr($kp, 32, 32)];
                }
                if ($fn === 'box_seal') {
                    $sealed = $cls::box_seal($args[0], $args[1]);
                    $out = ['len' => strlen($sealed)];
                    if (isset($spec['open_seed'])) {
                        $out['opens'] = $cls::box_seal_open($sealed, $cls::box_seed_keypair(hex2bin($spec['open_seed']))) === $args[0];
                    }
                    return $out;
                }
                if ($fn === 'secretstream_xchacha20poly1305_init_push') {
                    [$state, $header] = $cls::secretstream_xchacha20poly1305_init_push($args[0]);
                    return ['hlen' => strlen($header), 'same' => $cls::secretstream_xchacha20poly1305_init_pull($args[0], $header) === $state];
                }
                if ($fn === 'secretstream_xchacha20poly1305_rekey') {
                    $state = $args[0];
                    $cls::secretstream_xchacha20poly1305_rekey($state);
                    return ['hex' => bin2hex($state)];
                }
                if ($fn === 'ristretto255_random') {
                    $r = $cls::ristretto255_random();
                    return ['len' => strlen($r), 'valid' => $cls::is_valid_point($r)];
                }
                return wprs_curve_out($cls::{$fn}(...$args));
            })(),
            'compat_fn' => (static function () use ($spec) {
                $fn = $spec['fn'];
                $args = array_map('wprs_curve_arg', $spec['args']);
                $refs = wprs_refs($args);
                $ret = call_user_func_array(['Wprs_Compat_Expose', $fn], $refs);
                $out = ['ret' => wprs_compat_summarize($fn, $ret, $args, $spec)];
                if (in_array($fn, ['add', 'sub', 'increment', 'memzero', 'crypto_generichash_final', 'crypto_generichash_update', 'crypto_secretstream_xchacha20poly1305_push', 'crypto_secretstream_xchacha20poly1305_pull', 'crypto_secretstream_xchacha20poly1305_rekey'], true)) {
                    $out['after'] = wprs_curve_out($args[0]);
                }
                return $out;
            })(),
            'lib_fn' => (static function () use ($spec) {
                wprs_lib_load();
                $sym = $spec['fn'];
                $fn = str_starts_with($sym, 'Sodium\\') ? 'wprs_lib_ns_' . substr($sym, 7) : 'wprs_lib_' . $sym;
                $args = array_map('wprs_curve_arg', $spec['args']);
                $refs = wprs_refs($args);
                $ret = call_user_func_array($fn, $refs);
                $target = $spec['target'];
                $out = ['ret' => wprs_compat_summarize($target, $ret, $args, $spec)];
                if (in_array($target, ['add', 'sub', 'increment', 'memzero', 'crypto_generichash_final', 'crypto_generichash_update', 'crypto_secretstream_xchacha20poly1305_push', 'crypto_secretstream_xchacha20poly1305_pull', 'crypto_secretstream_xchacha20poly1305_rekey'], true)) {
                    $out['after'] = wprs_curve_out($args[0]);
                }
                return $out;
            })(),
            'stream_ops' => (static function () use ($spec) {
                $K = !empty($spec['core32']) ? 'ParagonIE_Sodium_Crypto32' : 'ParagonIE_Sodium_Crypto';
                $key = hex2bin($spec['key']);
                $header = hex2bin($spec['header']);
                $push = $K::secretstream_xchacha20poly1305_init_pull($key, $header);
                $pull = $push;
                $last = '';
                $results = [];
                foreach ($spec['ops'] as $step) {
                    try {
                        $val = match ($step[0]) {
                            'push' => (static function () use ($K, &$push, &$last, $step) {
                                $last = $K::secretstream_xchacha20poly1305_push($push, hex2bin($step[1]), hex2bin($step[2]), $step[3]);
                                return ['ct' => bin2hex($last)];
                            })(),
                            'pull' => (static function () use ($K, &$pull, &$last, $step) {
                                $ct = $step[1] === 'last' ? $last : hex2bin($step[1]);
                                if (isset($step[3]) && $step[3] !== null && $ct !== '') {
                                    $i = $step[3] % strlen($ct);
                                    $ct[$i] = chr(ord($ct[$i]) ^ 1);
                                }
                                $r = $K::secretstream_xchacha20poly1305_pull($pull, $ct, hex2bin($step[2]));
                                return $r === false ? ['failed' => true] : ['msg' => bin2hex($r[0]), 'tag' => $r[1]];
                            })(),
                            'rekey' => (static function () use ($K, &$push, &$pull, $step) {
                                if ($step[1] === 'push') { $K::secretstream_xchacha20poly1305_rekey($push); return ['hex' => bin2hex($push)]; }
                                $K::secretstream_xchacha20poly1305_rekey($pull);
                                return ['hex' => bin2hex($pull)];
                            })(),
                        };
                        $results[] = ['ok' => $val];
                    } catch (Throwable $e) {
                        $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                    }
                }
                return ['results' => $results, 'push' => bin2hex($push), 'pull' => bin2hex($pull)];
            })(),
            'c32_fe_ops' => (static function () use ($spec) {
                $init = $spec['init'];
                if (isset($init['fromIntArray'])) {
                    $arr = [];
                    foreach ($init['fromIntArray'] as [$k, $v]) {
                        $arr[wprs_sodium_in($k)] = wprs_sodium_in($v);
                    }
                    $fe = ParagonIE_Sodium_Core32_Curve25519_Fe::fromIntArray($arr, !empty($init['save']));
                } elseif (isset($init['fromArray'])) {
                    $arr = [];
                    foreach ($init['fromArray'] as [$k, $v]) {
                        $arr[wprs_sodium_in($k)] = (is_array($v) && isset($v['i32'])) ? wprs_c32_in($v) : wprs_sodium_in($v);
                    }
                    $fe = ParagonIE_Sodium_Core32_Curve25519_Fe::fromArray($arr, !empty($init['save']));
                } else {
                    $fe = new ParagonIE_Sodium_Core32_Curve25519_Fe();
                }
                $results = [];
                foreach ($spec['ops'] as $step) {
                    try {
                        $val = match ($step[0]) {
                            'set' => (static function () use ($fe, $step) {
                                $v = (is_array($step[2]) && isset($step[2]['i32'])) ? wprs_c32_in($step[2]) : wprs_sodium_in($step[2]);
                                $fe->offsetSet(wprs_sodium_in($step[1]), $v);
                                return null;
                            })(),
                            'get' => wprs_c32_out($fe->offsetGet(wprs_sodium_in($step[1]))),
                            'exists' => $fe->offsetExists(wprs_sodium_in($step[1])),
                            'unset' => (static function () use ($fe, $step) {
                                $fe->offsetUnset(wprs_sodium_in($step[1]));
                                return null;
                            })(),
                            'debugInfo' => $fe->__debugInfo(),
                        };
                        $results[] = ['ok' => $val];
                    } catch (Throwable $e) {
                        $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
                    }
                }
                $limbs = [];
                for ($i = 0; $i < 10; ++$i) {
                    $limbs[] = $fe->offsetExists($i) ? (int) $fe->offsetGet($i)->toInt() : 0;
                }
                return ['results' => $results, 'state' => $limbs];
            })(),
            'c32_ge_ctor' => (static function () use ($spec) {
                $cls = 'ParagonIE_Sodium_Core32_Curve25519_Ge_' . $spec['class'];
                $args = array_map(static function ($a) {
                    if (is_array($a) && isset($a['fe'])) {
                        return ParagonIE_Sodium_Core32_Curve25519_Fe::fromIntArray($a['fe']);
                    }
                    return wprs_sodium_in($a);
                }, $spec['args']);
                $obj = new $cls(...$args);
                $out = [];
                foreach (get_object_vars($obj) as $fe) {
                    $limbs = [];
                    for ($i = 0; $i < 10; ++$i) {
                        $limbs[] = $fe->offsetExists($i) ? (int) $fe->offsetGet($i)->toInt() : 0;
                    }
                    $out[] = $limbs;
                }
                return ['fields' => $out];
            })(),
            'ge_ctor' => (static function () use ($spec) {
                $cls = 'ParagonIE_Sodium_Core_Curve25519_Ge_' . $spec['class'];
                $args = array_map('wprs_curve_arg', $spec['args']);
                $obj = new $cls(...$args);
                $out = [];
                foreach (get_object_vars($obj) as $fe) {
                    $out[] = wprs_curve_fe_limbs($fe);
                }
                return ['fields' => $out];
            })(),
        };
        return ['ok' => $res];
    } catch (Throwable $e) {
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}

function wprs_sodium_file(array $spec): array {
    $op = $spec['op'];
    $F = ParagonIE_Sodium_File::class;
    $K = ParagonIE_Sodium_Crypto::class;
    $tmpDir = sys_get_temp_dir();
    $inFile = null;
    $outFile = null;
    $decFile = null;
    $fpIn = null;
    $fpOut = null;
    try {
        $inBytes = null;
        if (array_key_exists('in_hex', $spec)) {
            $inBytes = hex2bin($spec['in_hex']);
            $mode = $spec['in_mode'] ?? 'raw';
            if ($mode === 'box') {
                $inBytes = $K::box($inBytes, hex2bin($spec['enc_nonce']), hex2bin($spec['enc_kp']));
            } elseif ($mode === 'secretbox') {
                $inBytes = $K::secretbox($inBytes, hex2bin($spec['enc_nonce']), hex2bin($spec['enc_key']));
            } elseif ($mode === 'box_seal') {
                $ephSk = hex2bin($spec['eph_sk']);
                $ephPk = $K::scalarmult_base($ephSk);
                $recPk = hex2bin($spec['rec_pk']);
                $nonce = ParagonIE_Sodium_Compat::crypto_generichash($ephPk . $recPk, '', 24);
                $inBytes = $ephPk . $K::box($inBytes, $nonce, $ephSk . $recPk);
            }
            if (isset($spec['flip_in']) && strlen($inBytes) > $spec['flip_in']) {
                $p = (int) $spec['flip_in'];
                $inBytes[$p] = chr(ord($inBytes[$p]) ^ 1);
            }
            $inFile = tempnam($tmpDir, 'wprs_sf_in_');
            file_put_contents($inFile, $inBytes);
        }
        if (!empty($spec['need_out'])) {
            $outFile = tempnam($tmpDir, 'wprs_sf_out_');
        }
        if (!empty($spec['open_kp'])) {
            $decFile = tempnam($tmpDir, 'wprs_sf_dec_');
        }
        $resolve = static function ($v) use ($inFile, $outFile, $inBytes, $K) {
            if (is_array($v) && isset($v['tmp'])) {
                return $v['tmp'] === 'in' ? $inFile : $outFile;
            }
            if (is_array($v) && isset($v['ed_sig_seed'])) {
                $kp = ParagonIE_Sodium_Compat::crypto_sign_seed_keypair(hex2bin($v['ed_sig_seed']));
                $sig = $K::sign_detached($inBytes ?? '', substr($kp, 0, 64));
                if (isset($v['flip'])) {
                    $p = (int) $v['flip'];
                    $sig[$p] = chr(ord($sig[$p]) ^ 1);
                }
                return $sig;
            }
            if (is_array($v) && isset($v['ed_pk_seed'])) {
                $kp = ParagonIE_Sodium_Compat::crypto_sign_seed_keypair(hex2bin($v['ed_pk_seed']));
                return substr($kp, 64, 32);
            }
            if (is_array($v) && isset($v['ed_sk_seed'])) {
                $kp = ParagonIE_Sodium_Compat::crypto_sign_seed_keypair(hex2bin($v['ed_sk_seed']));
                return substr($kp, 0, 64);
            }
            if (is_array($v) && isset($v['box_kp_seed'])) {
                return $K::box_seed_keypair(hex2bin($v['box_kp_seed']));
            }
            if (is_array($v) && isset($v['box_pk_seed'])) {
                return substr($K::box_seed_keypair(hex2bin($v['box_pk_seed'])), 32, 32);
            }
            return wprs_sodium_in($v);
        };
        $args = array_map($resolve, $spec['args'] ?? []);

        return wprs_sodium_run(static function () use ($F, $op, $args, $spec, $inFile, $outFile, $decFile, $inBytes, &$fpIn, &$fpOut) {
            switch ($op) {
                case 'box':
                case 'box_open':
                case 'box_seal_open':
                case 'secretbox':
                case 'secretbox_open':
                    $res = $F::$op(...$args);
                    return ['res' => $res, 'out' => file_get_contents($outFile)];
                case 'box_seal':
                    $res = $F::box_seal(...$args);
                    $sealed = file_get_contents($outFile);
                    $out = ['res' => $res, 'len' => strlen($sealed)];
                    if (!empty($spec['open_kp'])) {
                        $opened = $F::box_seal_open($outFile, $decFile, hex2bin($spec['open_kp']));
                        $out['opens'] = $opened && file_get_contents($decFile) === hex2bin($spec['in_hex']);
                    }
                    return $out;
                case 'generichash':
                case 'sign':
                case 'verify':
                case 'verify_core32':
                    return $F::$op(...$args);
                case 'sign_core32':
                    return Closure::bind(static fn() => $F::sign_core32(...$args), null, $F)();
                case 'box_encrypt':
                case 'box_decrypt':
                case 'secretbox_encrypt':
                case 'secretbox_decrypt':
                case 'secretbox_encrypt_core32':
                case 'secretbox_decrypt_core32':
                    $fpIn = fopen($inFile, 'rb');
                    $fpOut = fopen($outFile, 'wb');
                    $mlen = (int) ($spec['mlen'] ?? strlen($inBytes ?? ''));
                    $res = Closure::bind(static fn() => $F::$op($fpIn, $fpOut, $mlen, ...$args), null, $F)();
                    fclose($fpIn); $fpIn = null;
                    fclose($fpOut); $fpOut = null;
                    return ['res' => $res, 'out' => file_get_contents($outFile)];
                case 'onetimeauth_verify':
                case 'onetimeauth_verify_core32':
                    $fpIn = fopen($inFile, 'rb');
                    $key = hex2bin($spec['key']);
                    $mlen = (int) ($spec['mlen'] ?? strlen($inBytes ?? ''));
                    if (isset($spec['tag'])) {
                        $tag = hex2bin($spec['tag']);
                    } else {
                        $tag = ParagonIE_Sodium_Core_Poly1305::onetimeauth(substr($inBytes ?? '', 0, $mlen), $key);
                        if (!empty($spec['flip_tag'])) {
                            $tag[0] = chr(ord($tag[0]) ^ 1);
                        }
                    }
                    $st = $op === 'onetimeauth_verify_core32'
                        ? new ParagonIE_Sodium_Core32_Poly1305_State($key)
                        : new ParagonIE_Sodium_Core_Poly1305_State($key);
                    $res = Closure::bind(static fn() => $F::$op($st, $fpIn, $tag, $mlen), null, $F)();
                    $pos = ftell($fpIn);
                    fclose($fpIn); $fpIn = null;
                    return ['res' => $res, 'pos' => $pos];
                case 'updateHashWithFile':
                    $fpIn = fopen($inFile, 'rb');
                    fseek($fpIn, (int) ($spec['seek'] ?? 0), SEEK_SET);
                    $hs = hash_init('sha512');
                    $F::updateHashWithFile($hs, $fpIn, (int) $spec['size']);
                    $pos = ftell($fpIn);
                    fclose($fpIn); $fpIn = null;
                    return ['hash' => hash_final($hs, true), 'pos' => $pos];
                case 'ftell':
                    $fpIn = fopen($inFile, 'rb');
                    fseek($fpIn, (int) ($spec['seek'] ?? 0), SEEK_SET);
                    $pos = Closure::bind(static fn() => $F::ftell($fpIn), null, $F)();
                    fclose($fpIn); $fpIn = null;
                    return $pos;
            }
            throw new RuntimeException('unknown file op ' . $op);
        });
    } finally {
        if (is_resource($fpIn)) { @fclose($fpIn); }
        if (is_resource($fpOut)) { @fclose($fpOut); }
        if ($inFile && file_exists($inFile)) { @unlink($inFile); }
        if ($outFile && file_exists($outFile)) { @unlink($outFile); }
        if ($decFile && file_exists($decFile)) { @unlink($decFile); }
    }
}

function wprs_spl_load(): void {
    static $loaded = false;
    if ($loaded) { return; }
    $loaded = true;
    $code = file_get_contents(ABSPATH . WPINC . '/sodium_compat/src/PHP52/SplFixedArray.php');
    $code = preg_replace('/if \(class_exists\(\'SplFixedArray\'\)\) \{\s*return;\s*\}/s', '', $code);
    $code = str_replace('class SplFixedArray', 'class Wprs_PHP52_SplFixedArray', $code);
    $code = str_replace('new SplFixedArray(', 'new Wprs_PHP52_SplFixedArray(', $code);
    eval('?>' . $code);
}

function wprs_sodium_spl(array $spec): array {
    wprs_spl_load();
    $cls = 'Wprs_PHP52_SplFixedArray';
    if (!empty($spec['from_array'])) {
        $fa = array_map('wprs_sodium_in', $spec['from_array']);
        $obj = $cls::fromArray(...$fa);
    } else {
        $ctor = array_map('wprs_sodium_in', $spec['ctor'] ?? []);
        $obj = new $cls(...$ctor);
    }
    $results = [];
    foreach ($spec['ops'] as $op) {
        $m = $op[0];
        $args = array_map('wprs_sodium_in', array_slice($op, 1));
        $results[] = wprs_sodium_run(static function () use ($obj, $cls, $m, $args) {
            if ($m === 'fromArray') {
                $r = $cls::fromArray(...$args);
                return ['size' => $r->getSize(), 'arr' => $r->__sleep()];
            }
            return $obj->$m(...$args);
        });
    }
    return [
        'results' => $results,
        'size' => wprs_sodium_out($obj->getSize()),
        'arr' => wprs_sodium_out($obj->__sleep()),
        'key' => wprs_sodium_out($obj->key()),
        'cur' => wprs_sodium_out($obj->current()),
    ];
}

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$is_method = str_contains($function, '::');
[$class, $method] = $is_method ? explode('::', $function, 2) : [null, $function];

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if (isset($in['c32'])) {
        $value = wprs_sodium_c32($in['c32']);
    } elseif (isset($in['autoload'])) {
        $cls_name = $in['autoload'];
        $ns = 'ParagonIE_Sodium_';
        if (strncmp($ns, $cls_name, strlen($ns)) !== 0) {
            $value = ['ok' => false];
        } else {
            $rel = substr($cls_name, strlen($ns));
            $file = ABSPATH . WPINC . '/sodium_compat/src/' . str_replace('_', '/', $rel) . '.php';
            $value = ['ok' => file_exists($file)];
        }
    } elseif (isset($in['id3_lib'])) {
        $value = ['ok' => wprs_id3_lib_program($in['id3_lib'])];
    } elseif (isset($in['id3_handler'])) {
        $value = ['ok' => wprs_id3_handler_program($in['id3_handler'])];
    } elseif (isset($in['mailer_send'])) {
        $value = ['ok' => wprs_mailer_send_program($in['mailer_send'])];
    } elseif (isset($in['oauth'])) {
        $value = ['ok' => wprs_oauth_program($in['oauth'])];
    } elseif (isset($in['pop3_net'])) {
        $value = ['ok' => wprs_pop3_net_program($in['pop3_net'])];
    } elseif (isset($in['smtp'])) {
        $value = ['ok' => wprs_smtp_program($in['smtp'])];
    } elseif (isset($in['spl'])) {
        $value = wprs_sodium_spl($in['spl']);
    } elseif (isset($in['file'])) {
        $value = wprs_sodium_file($in['file']);
    } elseif (isset($in['curve'])) {
        $value = wprs_sodium_curve($in['curve']);
    } elseif (isset($in['aegis'])) {
        $value = wprs_sodium_aegis($in['aegis']);
    } elseif (isset($in['aes'])) {
        $value = wprs_sodium_aes($in['aes']);
    } elseif (isset($in['blake2b'])) {
        $value = wprs_sodium_blake2b($in['blake2b']);
    } elseif (isset($in['secretstream'])) {
        $value = wprs_sodium_secretstream($in['secretstream']);
    } elseif (isset($in['chacha_ctx'])) {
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

$libfile = $inputs['cases'][0]['input']['curve']['file'] ?? null;
$is_spl = isset($inputs['cases'][0]['input']['spl']);
$is_autoload = isset($inputs['cases'][0]['input']['autoload']);
$source = $is_autoload
    ? ABSPATH . WPINC . '/sodium_compat/autoload.php'
    : ($is_spl
    ? ABSPATH . WPINC . '/sodium_compat/src/PHP52/SplFixedArray.php'
    : ($libfile !== null
        ? ABSPATH . WPINC . '/sodium_compat/lib/' . $libfile
        : ($is_method
            ? (new ReflectionMethod($class, $method))->getFileName()
            : (new ReflectionFunction($method))->getFileName())));
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => str_replace(ABSPATH, '', $source) . '::' . $function,
    'cases' => $output,
]);
