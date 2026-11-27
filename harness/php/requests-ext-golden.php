<?php
// Offline differential oracle for WpOrg\Requests core classes, interfaces, and Session methods.
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/Requests/src/Autoload.php';

if (!defined('REQUESTS_SILENCE_PSR0_DEPRECATIONS')) {
    define('REQUESTS_SILENCE_PSR0_DEPRECATIONS', true);
}
\WpOrg\Requests\Autoload::register();

use WpOrg\Requests\Auth;
use WpOrg\Requests\Auth\Basic;
use WpOrg\Requests\Autoload;
use WpOrg\Requests\Capability;
use WpOrg\Requests\HookManager;
use WpOrg\Requests\Hooks;
use WpOrg\Requests\Proxy;
use WpOrg\Requests\Proxy\Http as ProxyHttp;
use WpOrg\Requests\Requests;
use WpOrg\Requests\Response;
use WpOrg\Requests\Session;
use WpOrg\Requests\Transport;

class Wprs_Mock_Transport implements Transport {
    public $responses = [];
    public $cursor = 0;
    public $recorded = [];

    public function __construct($responses = []) {
        $this->responses = array_values($responses);
    }

    public function request($url, $headers = [], $data = [], $options = []) {
        $this->recorded[] = [
            'url' => (string) $url,
            'headers' => $headers,
            'data' => $data,
            'method' => isset($options['type']) ? (string) $options['type'] : '',
            'data_format' => isset($options['data_format']) ? (string) $options['data_format'] : '',
        ];
        if ($this->cursor < count($this->responses)) {
            $r = $this->responses[$this->cursor];
            $this->cursor++;
            return $r;
        }
        return empty($this->responses) ? '' : end($this->responses);
    }

    public function request_multiple($requests, $options) {
        $responses = [];
        foreach ($requests as $id => $req) {
            $responses[$id] = $this->request(
                $req['url'],
                $req['headers'],
                $req['data'],
                $req['options']
            );
        }
        return $responses;
    }

    public static function test($capabilities = []) {
        return empty($capabilities) || (isset($capabilities['ssl']) && count($capabilities) === 1);
    }
}

function wprs_dump_response($resp) {
    if ($resp instanceof Response) {
        $headers = [];
        foreach ($resp->headers->getAll() as $k => $v) {
            $headers[$k] = $v;
        }
        $history = [];
        foreach ($resp->history as $h) {
            $history[] = wprs_dump_response($h);
        }
        return [
            'body' => $resp->body,
            'raw' => $resp->raw,
            'headers' => $headers,
            'status_code' => $resp->status_code,
            'protocol_version' => $resp->protocol_version,
            'success' => $resp->success,
            'redirects' => $resp->redirects,
            'url' => (string) $resp->url,
            'history' => $history,
        ];
    }
    if ($resp instanceof \Throwable) {
        return [
            'exception' => get_class($resp),
            'message' => $resp->getMessage(),
        ];
    }
    return $resp;
}

function wprs_dump_hooks(Hooks $hooks) {
    $ref = new ReflectionProperty(Hooks::class, 'hooks');
    $ref->setAccessible(true);
    $raw = $ref->getValue($hooks);
    $out = [];
    foreach ($raw as $hook => $priorities) {
        $p_out = [];
        foreach ($priorities as $prio => $cbs) {
            $c_out = [];
            foreach ($cbs as $cb) {
                if (is_array($cb) && isset($cb[0]) && is_object($cb[0])) {
                    $c_out[] = [get_class($cb[0]), $cb[1]];
                } elseif (is_string($cb)) {
                    $c_out[] = $cb;
                } else {
                    $c_out[] = 'callable';
                }
            }
            $p_out[(string) $prio] = $c_out;
        }
        $out[$hook] = $p_out;
    }
    return $out;
}

function wprs_reset_requests_static() {
    Requests::$transport = [];
    $ref = new ReflectionProperty(Requests::class, 'transports');
    $ref->setAccessible(true);
    $ref->setValue(null, []);
}

function wprs_run_one($function, $prog) {
    $saved_cert = Requests::get_certificate_path();
    try {
        switch ($function) {
            case 'WpOrg\\Requests\\Capability':
                return ['ssl' => Capability::SSL, 'all' => Capability::ALL];

            case 'WpOrg\\Requests\\Auth::register': {
                $auth = new Basic($prog['args']);
                $hooks = new Hooks();
                $fn = function (Auth $a, Hooks $h) {
                    $a->register($h);
                };
                $fn($auth, $hooks);
                return ['implements' => $auth instanceof Auth, 'hooks' => wprs_dump_hooks($hooks)];
            }

            case 'WpOrg\\Requests\\Proxy::register': {
                $proxy = new ProxyHttp($prog['args']);
                $hooks = new Hooks();
                $fn = function (Proxy $p, Hooks $h) {
                    $p->register($h);
                };
                $fn($proxy, $hooks);
                return ['implements' => $proxy instanceof Proxy, 'hooks' => wprs_dump_hooks($hooks)];
            }

            case 'WpOrg\\Requests\\HookManager::register': {
                $hooks = new Hooks();
                $cb = function () {};
                $fn = function (HookManager $hm, $hook, $cb, $prio) {
                    $hm->register($hook, $cb, $prio);
                };
                $fn($hooks, $prog['hook'], $cb, $prog['priority']);
                return ['implements' => $hooks instanceof HookManager, 'hooks' => wprs_dump_hooks($hooks)];
            }

            case 'WpOrg\\Requests\\HookManager::dispatch': {
                $hooks = new Hooks();
                $calls = [];
                foreach ($prog['register'] as $idx => $spec) {
                    $tag = 'cb' . $idx;
                    $hooks->register($spec[0], function (...$args) use (&$calls, $tag) {
                        $calls[] = [$tag, $args];
                    }, $spec[1]);
                }
                $fn = function (HookManager $hm, $hook, $params) {
                    return $hm->dispatch($hook, $params);
                };
                $ok = $fn($hooks, $prog['dispatch'], $prog['params']);
                return ['implements' => $hooks instanceof HookManager, 'result' => $ok, 'calls' => $calls];
            }

            case 'WpOrg\\Requests\\Auth\\Basic::curl_before_send': {
                $basic = new Basic($prog['args']);
                if ($prog['handle'] === 'curl') {
                    $ch = curl_init();
                    $basic->curl_before_send($ch);
                    curl_close($ch);
                    return ['ok' => true, 'auth' => $basic->getAuthString()];
                }
                $h = $prog['handle'] === 'null' ? null : 42;
                $basic->curl_before_send($h);
                return ['ok' => true];
            }

            case 'WpOrg\\Requests\\Proxy\\Http::curl_before_send': {
                $proxy = new ProxyHttp($prog['args']);
                if ($prog['handle'] === 'curl') {
                    $ch = curl_init();
                    $proxy->curl_before_send($ch);
                    curl_close($ch);
                    return [
                        'ok' => true,
                        'proxy' => $proxy->proxy,
                        'use_auth' => (bool) $proxy->use_authentication,
                    ];
                }
                $h = $prog['handle'] === 'null' ? null : 'not-a-handle';
                $proxy->curl_before_send($h);
                return ['ok' => true];
            }

            case 'WpOrg\\Requests\\Autoload::register': {
                Autoload::register();
                return ['defined' => defined('REQUESTS_AUTOLOAD_REGISTERED') && REQUESTS_AUTOLOAD_REGISTERED === true];
            }

            case 'WpOrg\\Requests\\Autoload::load': {
                return ['loaded' => Autoload::load($prog['class'])];
            }

            case 'WpOrg\\Requests\\Requests::__construct': {
                $ref = new ReflectionMethod(Requests::class, '__construct');
                return ['private' => $ref->isPrivate()];
            }

            case 'WpOrg\\Requests\\Requests::add_transport': {
                wprs_reset_requests_static();
                Requests::add_transport($prog['transport']);
                $ref = new ReflectionProperty(Requests::class, 'transports');
                $ref->setAccessible(true);
                return ['transports' => array_values($ref->getValue(null))];
            }

            case 'WpOrg\\Requests\\Requests::get_transport_class': {
                wprs_reset_requests_static();
                $ref = new ReflectionMethod(Requests::class, 'get_transport_class');
                $ref->setAccessible(true);
                return ['class' => $ref->invoke(null, $prog['capabilities'])];
            }

            case 'WpOrg\\Requests\\Requests::get_transport': {
                wprs_reset_requests_static();
                $ref = new ReflectionMethod(Requests::class, 'get_transport');
                $ref->setAccessible(true);
                $t = $ref->invoke(null, $prog['capabilities']);
                return ['class' => get_class($t)];
            }

            case 'WpOrg\\Requests\\Requests::has_capabilities': {
                wprs_reset_requests_static();
                return ['has' => Requests::has_capabilities($prog['capabilities'])];
            }

            case 'WpOrg\\Requests\\Requests::get_certificate_path': {
                if (($prog['op'] ?? null) === 'default_suffix') {
                    $p = Requests::get_certificate_path();
                    return ['ends_with_cacert' => str_ends_with($p, 'wp-includes/Requests/src/../certificates/cacert.pem')];
                }
                Requests::set_certificate_path($prog['set']);
                return ['path' => Requests::get_certificate_path()];
            }

            case 'WpOrg\\Requests\\Requests::set_certificate_path': {
                Requests::set_certificate_path($prog['path']);
                return ['path' => Requests::get_certificate_path()];
            }

            case 'WpOrg\\Requests\\Requests::get_default_options': {
                Requests::set_certificate_path('/etc/ssl/cacert.pem');
                $ref = new ReflectionMethod(Requests::class, 'get_default_options');
                $ref->setAccessible(true);
                return ['options' => $ref->invoke(null, $prog['multirequest'])];
            }

            case 'WpOrg\\Requests\\Requests::set_defaults': {
                Requests::set_certificate_path('/etc/ssl/cacert.pem');
                $def_ref = new ReflectionMethod(Requests::class, 'get_default_options');
                $def_ref->setAccessible(true);
                $options = array_merge($def_ref->invoke(null, false), $prog['options']);
                $url = $prog['url'];
                $headers = [];
                $data = [];
                $type = $prog['type'];
                $ref = new ReflectionMethod(Requests::class, 'set_defaults');
                $ref->setAccessible(true);
                $ref->invokeArgs(null, [&$url, &$headers, &$data, &$type, &$options]);
                return [
                    'url' => $url,
                    'type' => $type,
                    'data_format' => $options['data_format'],
                    'auth_class' => is_object($options['auth']) ? get_class($options['auth']) : $options['auth'],
                    'proxy_class' => is_object($options['proxy']) ? get_class($options['proxy']) : $options['proxy'],
                    'cookies_class' => is_object($options['cookies']) ? get_class($options['cookies']) : $options['cookies'],
                    'hooks' => wprs_dump_hooks($options['hooks']),
                ];
            }

            case 'WpOrg\\Requests\\Requests::request': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $opts = $prog['options'];
                if (is_array($opts)) {
                    $opts['transport'] = $tr;
                }
                $resp = Requests::request($prog['url'], $prog['headers'], $prog['data'], $prog['type'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Requests::get':
            case 'WpOrg\\Requests\\Requests::head':
            case 'WpOrg\\Requests\\Requests::delete':
            case 'WpOrg\\Requests\\Requests::trace': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $opts = $prog['options'];
                $opts['transport'] = $tr;
                $m = substr($function, strrpos($function, '::') + 2);
                $resp = Requests::$m($prog['url'], $prog['headers'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Requests::post':
            case 'WpOrg\\Requests\\Requests::put':
            case 'WpOrg\\Requests\\Requests::options':
            case 'WpOrg\\Requests\\Requests::patch': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $opts = $prog['options'];
                $opts['transport'] = $tr;
                $m = substr($function, strrpos($function, '::') + 2);
                $resp = Requests::$m($prog['url'], $prog['headers'], $prog['data'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Requests::parse_multiple': {
                $raw = $prog['raw'];
                $req = $prog['request'];
                $req['options']['hooks'] = new Hooks();
                Requests::parse_multiple($raw, $req);
                return ['result' => wprs_dump_response($raw)];
            }

            case 'WpOrg\\Requests\\Requests::request_multiple': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $opts = $prog['options'];
                if (is_array($opts)) {
                    $opts['transport'] = $tr;
                }
                $resps = Requests::request_multiple($prog['requests'], $opts);
                $out = [];
                foreach ($resps as $k => $r) {
                    $out[$k] = wprs_dump_response($r);
                }
                return ['responses' => $out, 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Session::request': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $s = new Session($prog['base_url'], $prog['base_headers'], $prog['base_data'], $prog['base_options']);
                $opts = $prog['options'];
                $opts['transport'] = $tr;
                $resp = $s->request($prog['url'], $prog['headers'], $prog['data'], $prog['type'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Session::get':
            case 'WpOrg\\Requests\\Session::head':
            case 'WpOrg\\Requests\\Session::delete': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $s = new Session($prog['base_url'], $prog['base_headers']);
                $opts = $prog['options'];
                $opts['transport'] = $tr;
                $m = substr($function, strrpos($function, '::') + 2);
                $resp = $s->$m($prog['url'], $prog['headers'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Session::post':
            case 'WpOrg\\Requests\\Session::put':
            case 'WpOrg\\Requests\\Session::patch': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $s = new Session($prog['base_url'], $prog['base_headers']);
                $opts = $prog['options'];
                $opts['transport'] = $tr;
                $m = substr($function, strrpos($function, '::') + 2);
                $resp = $s->$m($prog['url'], $prog['headers'], $prog['data'], $opts);
                return ['response' => wprs_dump_response($resp), 'recorded' => $tr->recorded];
            }

            case 'WpOrg\\Requests\\Session::request_multiple': {
                $tr = new Wprs_Mock_Transport($prog['responses']);
                $s = new Session($prog['base_url'], $prog['base_headers']);
                $opts = $prog['options'];
                if (is_array($opts)) {
                    $opts['transport'] = $tr;
                }
                $resps = $s->request_multiple($prog['requests'], $opts);
                $out = [];
                foreach ($resps as $k => $r) {
                    $out[$k] = wprs_dump_response($r);
                }
                return ['responses' => $out, 'recorded' => $tr->recorded];
            }
        }
        throw new RuntimeException("Unknown function: $function");
    } catch (\Throwable $e) {
        return ['exception' => get_class($e), 'message' => $e->getMessage()];
    } finally {
        Requests::set_certificate_path($saved_cert);
        wprs_reset_requests_static();
    }
}

$document = json_decode(file_get_contents($args[0]), true);
$function = $document['function'];
foreach ($document['cases'] as &$case) {
    $case['expected'] = wprs_run_one($function, $case['input']);
}
unset($case);
$source_map = [
    'WpOrg\\Requests\\Capability' => 'wp-includes/Requests/src/Capability.php',
    'WpOrg\\Requests\\Auth' => 'wp-includes/Requests/src/Auth.php',
    'WpOrg\\Requests\\Proxy' => 'wp-includes/Requests/src/Proxy.php',
    'WpOrg\\Requests\\HookManager' => 'wp-includes/Requests/src/HookManager.php',
    'WpOrg\\Requests\\Auth\\Basic' => 'wp-includes/Requests/src/Auth/Basic.php',
    'WpOrg\\Requests\\Proxy\\Http' => 'wp-includes/Requests/src/Proxy/Http.php',
    'WpOrg\\Requests\\Autoload' => 'wp-includes/Requests/src/Autoload.php',
    'WpOrg\\Requests\\Requests' => 'wp-includes/Requests/src/Requests.php',
    'WpOrg\\Requests\\Session' => 'wp-includes/Requests/src/Session.php',
];
$cls = str_contains($function, '::') ? substr($function, 0, strpos($function, '::')) : $function;
$src = $source_map[$cls] ?? 'wp-includes/Requests/src/Requests.php';
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src . '::' . $function,
    'function' => $function,
    'cases' => $document['cases'],
]);
