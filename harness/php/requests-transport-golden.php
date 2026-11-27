<?php
// Offline differential oracle for WpOrg\Requests\Transport, Curl, and Fsockopen.
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/Requests/src/Autoload.php';
\WpOrg\Requests\Autoload::register();

use WpOrg\Requests\Hooks;
use WpOrg\Requests\Transport;
use WpOrg\Requests\Transport\Curl;
use WpOrg\Requests\Transport\Fsockopen;

function wprs_run_transport($function, $prog) {
    try {
        switch ($function) {
            case 'WpOrg\\Requests\\Transport::test': {
                $cls = $prog['transport'] === 'curl' ? Curl::class : Fsockopen::class;
                $obj = new $cls();
                $fn = function (Transport $t, $caps) {
                    return $t::test($caps);
                };
                return ['implements' => $obj instanceof Transport, 'ok' => $fn($obj, $prog['capabilities'])];
            }

            case 'WpOrg\\Requests\\Transport::request': {
                $obj = $prog['transport'] === 'curl' ? new Curl() : new Fsockopen();
                $fn = function (Transport $t, $u, $h, $d, $o) {
                    return $t->request($u, $h, $d, $o);
                };
                return ['result' => $fn($obj, $prog['url'], $prog['headers'], $prog['data'], $prog['options'])];
            }

            case 'WpOrg\\Requests\\Transport::request_multiple': {
                $obj = $prog['transport'] === 'curl' ? new Curl() : new Fsockopen();
                $fn = function (Transport $t, $reqs, $opts) {
                    return $t->request_multiple($reqs, $opts);
                };
                return ['result' => $fn($obj, $prog['requests'], $prog['options'])];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::__construct': {
                $c = new Curl();
                return ['has_version' => is_int($c->version) && $c->version >= Curl::CURL_7_16_2, 'headers' => $c->headers, 'response_data' => $c->response_data];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::__destruct': {
                $c = new Curl();
                $c->__destruct();
                return ['ok' => true];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::test':
                return ['ok' => Curl::test($prog['capabilities'])];

            case 'WpOrg\\Requests\\Transport\\Curl::format_get': {
                $ref = new ReflectionMethod(Curl::class, 'format_get');
                $ref->setAccessible(true);
                return ['url' => $ref->invoke(null, $prog['url'], $prog['data'])];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::get_expect_header': {
                $c = new Curl();
                $ref = new ReflectionMethod(Curl::class, 'get_expect_header');
                $ref->setAccessible(true);
                if ($prog['kind'] === 'str') {
                    $data = str_repeat('a', $prog['len']);
                } elseif ($prog['kind'] === 'arr') {
                    $data = array_map(fn($n) => str_repeat('b', $n), $prog['sizes']);
                } else {
                    $data = ['outer' => array_map(fn($n) => str_repeat('c', $n), $prog['sizes'])];
                }
                return ['expect' => $ref->invoke($c, $data)];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::stream_headers': {
                $c = new Curl();
                $lens = [];
                foreach ($prog['chunks'] as $chunk) {
                    $lens[] = $c->stream_headers(null, $chunk);
                }
                return ['lens' => $lens, 'headers' => $c->headers];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::stream_body': {
                $c = new Curl();
                $hooks_prop = new ReflectionProperty(Curl::class, 'hooks');
                $hooks_prop->setAccessible(true);
                $hooks_prop->setValue($c, new Hooks());
                $bytes_prop = new ReflectionProperty(Curl::class, 'response_bytes');
                $bytes_prop->setAccessible(true);
                $bytes_prop->setValue($c, 0);
                $limit_prop = new ReflectionProperty(Curl::class, 'response_byte_limit');
                $limit_prop->setAccessible(true);
                $limit_prop->setValue($c, $prog['limit']);
                $lens = [];
                foreach ($prog['chunks'] as $chunk) {
                    $lens[] = $c->stream_body(null, $chunk);
                }
                return ['lens' => $lens, 'data' => $c->response_data, 'bytes' => $bytes_prop->getValue($c)];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::process_response': {
                $c = new Curl();
                $c->headers = $prog['headers'];
                $opts = [
                    'blocking' => $prog['blocking'],
                    'filename' => false,
                    'hooks' => new Hooks(),
                ];
                return ['result' => $c->process_response($prog['response'], $opts)];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::setup_handle': {
                $c = new Curl();
                $opts = $prog['options'];
                $opts['hooks'] = new Hooks();
                $ref = new ReflectionMethod(Curl::class, 'setup_handle');
                $ref->setAccessible(true);
                $ref->invoke($c, $prog['url'], $prog['headers'], $prog['data'], $opts);
                return ['ok' => true];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::get_subrequest_handle': {
                $c = new Curl();
                $opts = $prog['options'];
                $opts['hooks'] = new Hooks();
                $h = $c->get_subrequest_handle($prog['url'], $prog['headers'], $prog['data'], $opts);
                return ['is_handle' => $h instanceof \CurlHandle];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::request': {
                $c = new Curl();
                return ['result' => $c->request($prog['url'], $prog['headers'], $prog['data'], $prog['options'])];
            }

            case 'WpOrg\\Requests\\Transport\\Curl::request_multiple': {
                $c = new Curl();
                return ['result' => $c->request_multiple($prog['requests'], $prog['options'])];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::test':
                return ['ok' => Fsockopen::test($prog['capabilities'])];

            case 'WpOrg\\Requests\\Transport\\Fsockopen::accept_encoding': {
                $ref = new ReflectionMethod(Fsockopen::class, 'accept_encoding');
                $ref->setAccessible(true);
                return ['encoding' => $ref->invoke(null)];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::format_get': {
                $ref = new ReflectionMethod(Fsockopen::class, 'format_get');
                $ref->setAccessible(true);
                return ['path' => $ref->invoke(null, $prog['parts'], $prog['data'])];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::connect_error_handler': {
                $f = new Fsockopen();
                $rets = [];
                foreach ($prog['calls'] as $call) {
                    $rets[] = $f->connect_error_handler($call[0], $call[1]);
                }
                $prop = new ReflectionProperty(Fsockopen::class, 'connect_error');
                $prop->setAccessible(true);
                return ['rets' => $rets, 'error' => $prop->getValue($f)];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::verify_certificate_from_context': {
                $f = new Fsockopen();
                foreach ($prog['errors'] as $call) {
                    $f->connect_error_handler($call[0], $call[1]);
                }
                $ctx = stream_context_create();
                return ['ok' => $f->verify_certificate_from_context($prog['host'], $ctx)];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::request': {
                $f = new Fsockopen();
                $opts = $prog['options'];
                if (is_array($opts) && !isset($opts['hooks'])) {
                    $opts['hooks'] = new Hooks();
                }
                return ['result' => $f->request($prog['url'], $prog['headers'], $prog['data'], $opts)];
            }

            case 'WpOrg\\Requests\\Transport\\Fsockopen::request_multiple': {
                $f = new Fsockopen();
                return ['result' => $f->request_multiple($prog['requests'], $prog['options'])];
            }
        }
        throw new RuntimeException("Unknown function: $function");
    } catch (\Throwable $e) {
        return ['exception' => get_class($e), 'message' => $e->getMessage()];
    }
}

$document = json_decode(file_get_contents($args[0]), true);
$function = $document['function'];
foreach ($document['cases'] as &$case) {
    $case['expected'] = wprs_run_transport($function, $case['input']);
}
unset($case);
$cls = substr($function, 0, strpos($function, '::'));
$source_map = [
    'WpOrg\\Requests\\Transport' => 'wp-includes/Requests/src/Transport.php',
    'WpOrg\\Requests\\Transport\\Curl' => 'wp-includes/Requests/src/Transport/Curl.php',
    'WpOrg\\Requests\\Transport\\Fsockopen' => 'wp-includes/Requests/src/Transport/Fsockopen.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source_map[$cls] . '::' . $function,
    'function' => $function,
    'cases' => $document['cases'],
]);
