<?php
// The constructor probes never transmit a request.
require_once ABSPATH . WPINC . '/class-IXR.php';
require_once ABSPATH . WPINC . '/class-wp-http-ixr-client.php';
require_once __DIR__ . '/golden-output.php';

$spec = json_decode(file_get_contents($args[0]), true, flags: JSON_THROW_ON_ERROR);
[$class, $method] = explode('::', $spec['function']);
$cases = [];
foreach ($spec['cases'] as $case) {
    $in = $case['input'];
    $endpoint = [$in['server'], $in['path'], $in['port']];
    $state = [];
    if ($class === 'WP_HTTP_IXR_Client') {
        $client = new $class(...[...$endpoint, $in['timeout']]);
        $state['scheme'] = $client->scheme;
    } else {
        $client = new $class('http://initial.test/initial');
        $client->useragent = 'custom';
        $client->headers = ['X-Example' => 'keep'];
        $client->debug = true;
        $client->response = ['stored'];
        $client->message = new IXR_Message('');
        $client->message->params = ['previous'];
        $client->error = new IXR_Error(42, 'old & error');
        if ($client instanceof IXR_ClientMulticall) {
            $client->addCall('sample.echo', 'argument');
            $client->$method(...$endpoint);
            $state['calls'] = $client->calls;
        } else {
            $client->$method(...[...$endpoint, $in['timeout']]);
        }
        $state += [
            'headers' => $client->headers,
            'debug' => $client->debug,
            'response' => $client->response,
            'value' => $client->getResponse(),
            'is_error' => $client->isError(),
            'error_code' => $client->getErrorCode(),
            'error_message' => $client->getErrorMessage(),
        ];
    }
    $case['expected'] = $state + [
        'server' => $client->server,
        'path' => $client->path,
        'port' => $client->port,
        'timeout' => $client->timeout,
        'agent' => $client->useragent,
    ];
    $cases[] = $case;
}
$source = (new ReflectionClass($class))->getFileName();
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => substr($source, strlen(ABSPATH)) . '::' . $spec['function'],
    'function' => $spec['function'],
    'cases' => $cases,
]);
