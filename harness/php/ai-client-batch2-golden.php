<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/php-ai-client/autoload.php';

use WordPress\AiClient\AiClient;
use WordPress\AiClient\Files\DTO\File;
use WordPress\AiClient\Files\Enums\FileTypeEnum;
use WordPress\AiClient\Files\Enums\MediaOrientationEnum;
use WordPress\AiClient\Messages\DTO\Message;
use WordPress\AiClient\Messages\DTO\MessagePart;
use WordPress\AiClient\Messages\Enums\MessagePartChannelEnum;
use WordPress\AiClient\Messages\Enums\MessageRoleEnum;
use WordPress\AiClient\Messages\Enums\ModalityEnum;
use WordPress\AiClient\Providers\DTO\ProviderMetadata;
use WordPress\AiClient\Providers\Enums\ProviderTypeEnum;
use WordPress\AiClient\Providers\Http\Contracts\HttpTransporterInterface;
use WordPress\AiClient\Providers\Http\DTO\ApiKeyRequestAuthentication;
use WordPress\AiClient\Providers\Http\DTO\Request;
use WordPress\AiClient\Providers\Http\DTO\RequestOptions;
use WordPress\AiClient\Providers\Http\DTO\Response;
use WordPress\AiClient\Providers\Http\Enums\HttpMethodEnum;
use WordPress\AiClient\Providers\Models\DTO\ModelConfig;
use WordPress\AiClient\Providers\Models\DTO\ModelMetadata;
use WordPress\AiClient\Providers\Models\Enums\CapabilityEnum;
use WordPress\AiClient\Providers\OpenAiCompatibleImplementation\AbstractOpenAiCompatibleImageGenerationModel;
use WordPress\AiClient\Providers\OpenAiCompatibleImplementation\AbstractOpenAiCompatibleModelMetadataDirectory;
use WordPress\AiClient\Providers\OpenAiCompatibleImplementation\AbstractOpenAiCompatibleTextGenerationModel;
use WordPress\AiClient\Tools\DTO\FunctionCall;
use WordPress\AiClient\Tools\DTO\FunctionDeclaration;
use WordPress\AiClient\Tools\DTO\FunctionResponse;
use WordPress\AiClientDependencies\Http\Discovery\ClassDiscovery;
use WordPress\AiClientDependencies\Http\Discovery\Exception\DiscoveryFailedException;
use WordPress\AiClientDependencies\Http\Discovery\Exception\NoCandidateFoundException;
use WordPress\AiClientDependencies\Http\Discovery\Psr17FactoryDiscovery;
use WordPress\AiClientDependencies\Http\Discovery\Psr18ClientDiscovery;
use WordPress\AiClientDependencies\Http\Discovery\Strategy\CommonClassesStrategy;
use WordPress\AiClientDependencies\Http\Discovery\Strategy\CommonPsr17ClassesStrategy;
use WordPress\AiClientDependencies\Http\Discovery\Strategy\DiscoveryStrategy;
use WordPress\AiClientDependencies\Http\Discovery\Strategy\PuliBetaStrategy;
use WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory;
use WordPress\AiClientDependencies\Psr\Http\Message\RequestFactoryInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\ResponseFactoryInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\ServerRequestFactoryInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\StreamFactoryInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\UploadedFileFactoryInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\UriFactoryInterface;

class WprsOaiMockTransporter implements HttpTransporterInterface {
    public ?Request $lastRequest = null;
    public function __construct(private Response $resp) {}
    public function send(Request $request, ?RequestOptions $options = null): Response {
        $this->lastRequest = $request;
        return $this->resp;
    }
}

class WprsOaiTextModelImpl extends AbstractOpenAiCompatibleTextGenerationModel {
    protected function createRequest(HttpMethodEnum $method, string $path, array $headers = [], $data = null): Request {
        return new Request($method, 'https://api.example.test/v1/' . $path, $headers, $data);
    }
    public function callPrepareModalities(array $mods): array {
        return $this->prepareOutputModalitiesParam($mods);
    }
}

class WprsOaiImageModelImpl extends AbstractOpenAiCompatibleImageGenerationModel {
    protected function createRequest(HttpMethodEnum $method, string $path, array $headers = [], $data = null): Request {
        return new Request($method, 'https://api.example.test/v1/' . $path, $headers, $data);
    }
}

class WprsOaiDirImpl extends AbstractOpenAiCompatibleModelMetadataDirectory {
    public ?Request $lastReq = null;
    protected function createRequest(HttpMethodEnum $method, string $path, array $headers = [], $data = null): Request {
        $this->lastReq = new Request($method, 'https://api.example.test/v1/' . $path, $headers, $data);
        return $this->lastReq;
    }
    protected function parseResponseToModelMetadataList(Response $response): array {
        $data = $response->getData();
        $out = [];
        foreach ($data['data'] ?? [] as $item) {
            $out[] = new ModelMetadata($item['id'], $item['id'], [CapabilityEnum::textGeneration()], []);
        }
        return $out;
    }
}

class WprsDiscoveryProbe extends ClassDiscovery {
    public static function evalCond($c): bool { return self::evaluateCondition($c); }
    public static function inst($c) { return self::instantiateClass($c); }
}

class WprsNyholmPsr17Strategy implements DiscoveryStrategy {
    public static function getCandidates($type) {
        $ifaces = [
            RequestFactoryInterface::class,
            ResponseFactoryInterface::class,
            ServerRequestFactoryInterface::class,
            StreamFactoryInterface::class,
            UploadedFileFactoryInterface::class,
            UriFactoryInterface::class,
        ];
        if (in_array($type, $ifaces, true)) {
            return [['class' => Psr17Factory::class]];
        }
        return [];
    }
}

function wprs_oai_build_messages(array $specs): array {
    $msgs = [];
    foreach ($specs as $ms) {
        $parts = [];
        foreach ($ms['parts'] as $ps) {
            $t = $ps['type'];
            if ($t === 'text') {
                $ch = ($ps['channel'] ?? 'content') === 'thought' ? MessagePartChannelEnum::thought() : MessagePartChannelEnum::content();
                $parts[] = new MessagePart($ps['text'], $ch);
            } elseif ($t === 'file') {
                $src = !empty($ps['is_remote']) ? $ps['url'] : $ps['b64'];
                $parts[] = new MessagePart(new File($src, $ps['mime']));
            } elseif ($t === 'function_call') {
                $parts[] = new MessagePart(new FunctionCall($ps['id'], $ps['name'], $ps['args']));
            } elseif ($t === 'function_response') {
                $parts[] = new MessagePart(new FunctionResponse($ps['id'], $ps['name'], $ps['response']));
            }
        }
        $msgs[] = new Message(MessageRoleEnum::from($ms['role']), $parts);
    }
    return $msgs;
}

function wprs_oai_build_config(array $cfg): ModelConfig {
    $c = new ModelConfig();
    if (isset($cfg['systemInstruction'])) $c->setSystemInstruction($cfg['systemInstruction']);
    if (isset($cfg['outputModalities'])) $c->setOutputModalities(array_map(fn($m) => ModalityEnum::from($m), $cfg['outputModalities']));
    if (isset($cfg['candidateCount'])) $c->setCandidateCount($cfg['candidateCount']);
    if (isset($cfg['maxTokens'])) $c->setMaxTokens($cfg['maxTokens']);
    if (isset($cfg['temperature'])) $c->setTemperature((float) $cfg['temperature']);
    if (isset($cfg['topP'])) $c->setTopP((float) $cfg['topP']);
    if (isset($cfg['stopSequences'])) $c->setStopSequences($cfg['stopSequences']);
    if (isset($cfg['presencePenalty'])) $c->setPresencePenalty((float) $cfg['presencePenalty']);
    if (isset($cfg['frequencyPenalty'])) $c->setFrequencyPenalty((float) $cfg['frequencyPenalty']);
    if (isset($cfg['logprobs'])) $c->setLogprobs((bool) $cfg['logprobs']);
    if (isset($cfg['topLogprobs'])) $c->setTopLogprobs((int) $cfg['topLogprobs']);
    if (isset($cfg['functionDeclarations'])) {
        $c->setFunctionDeclarations(array_map(
            fn($d) => new FunctionDeclaration($d['name'], $d['description'], $d['parameters'] ?? null),
            $cfg['functionDeclarations']
        ));
    }
    if (isset($cfg['outputMimeType'])) $c->setOutputMimeType($cfg['outputMimeType']);
    if (isset($cfg['outputSchema'])) $c->setOutputSchema($cfg['outputSchema']);
    if (isset($cfg['outputFileType'])) $c->setOutputFileType(FileTypeEnum::from($cfg['outputFileType']));
    if (isset($cfg['outputMediaOrientation'])) $c->setOutputMediaOrientation(MediaOrientationEnum::from($cfg['outputMediaOrientation']));
    if (isset($cfg['outputMediaAspectRatio'])) $c->setOutputMediaAspectRatio($cfg['outputMediaAspectRatio']);
    if (isset($cfg['customOptions'])) $c->setCustomOptions($cfg['customOptions']);
    return $c;
}

function wprs_oai_run_text(array $in): array {
    $results = [];
    foreach ($in['steps'] as $step) {
        $mm = new ModelMetadata($step['model_id'] ?? 'gpt-demo', 'Demo', [CapabilityEnum::textGeneration()], []);
        $pm = new ProviderMetadata('demo', $step['provider_name'] ?? 'DemoOpenAI', ProviderTypeEnum::cloud());
        $model = new WprsOaiTextModelImpl($mm, $pm);
        $model->setConfig(wprs_oai_build_config($step['config'] ?? []));
        $model->setRequestAuthentication(new ApiKeyRequestAuthentication('k'));

        if ($step['op'] === 'modalities_err') {
            try {
                $mods = array_map(fn($m) => ModalityEnum::from($m), $step['modalities']);
                $results[] = ['ok' => $model->callPrepareModalities($mods)];
            } catch (\Throwable $e) {
                $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
            continue;
        }

        $resp = new Response(
            (int) ($step['resp_status'] ?? 200),
            $step['resp_headers'] ?? [],
            isset($step['resp_data']) ? json_encode($step['resp_data']) : null
        );
        $transporter = new WprsOaiMockTransporter($resp);
        $model->setHttpTransporter($transporter);
        $msgs = wprs_oai_build_messages($step['prompt'] ?? []);
        try {
            $res = $model->generateTextResult($msgs);
            $cands = [];
            foreach ($res->getCandidates() as $cand) {
                $partsOut = [];
                foreach ($cand->getMessage()->getParts() as $p) {
                    if ($p->getType()->isText()) {
                        $partsOut[] = ['type' => 'text', 'channel' => $p->getChannel()->value, 'text' => $p->getText()];
                    } elseif ($p->getType()->isFunctionCall()) {
                        $fc = $p->getFunctionCall();
                        $partsOut[] = ['type' => 'function_call', 'id' => $fc->getId(), 'name' => $fc->getName(), 'args' => $fc->getArgs()];
                    }
                }
                $cands[] = [
                    'message' => ['role' => $cand->getMessage()->getRole()->value, 'parts' => $partsOut],
                    'finish_reason' => $cand->getFinishReason()->value,
                ];
            }
            $u = $res->getTokenUsage();
            $results[] = [
                'params' => $transporter->lastRequest->getData(),
                'result' => [
                    'id' => $res->getId(),
                    'candidates' => $cands,
                    'usage' => ['prompt' => $u->getPromptTokens(), 'completion' => $u->getCompletionTokens(), 'total' => $u->getTotalTokens()],
                    'additional' => (object) $res->getAdditionalData(),
                ],
            ];
        } catch (\Throwable $e) {
            if ($transporter->lastRequest !== null) {
                $results[] = [
                    'params' => $transporter->lastRequest->getData(),
                    'error' => ['error_class' => get_class($e), 'error_message' => $e->getMessage()],
                ];
            } else {
                $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
        }
    }
    return $results;
}

function wprs_oai_run_image(array $in): array {
    $results = [];
    $savedCache = AiClient::getCache();
    AiClient::setCache(null);
    try {
        foreach ($in['steps'] as $step) {
            if ($step['op'] === 'list_models') {
                $dir = new WprsOaiDirImpl();
                $resp = new Response((int) ($step['resp_status'] ?? 200), [], json_encode($step['resp_data'] ?? []));
                $dir->setHttpTransporter(new WprsOaiMockTransporter($resp));
                $dir->setRequestAuthentication(new ApiKeyRequestAuthentication('k'));
                try {
                    $list = $dir->listModelMetadata();
                    $ids = array_map(fn($m) => $m->getId(), $list);
                    $results[] = [
                        'path' => 'models',
                        'method' => $dir->lastReq->getMethod()->value,
                        'ids' => $ids,
                    ];
                } catch (\Throwable $e) {
                    $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
                }
                continue;
            }
            $mm = new ModelMetadata($step['model_id'] ?? 'img-demo', 'Demo', [CapabilityEnum::imageGeneration()], []);
            $pm = new ProviderMetadata('demo', $step['provider_name'] ?? 'DemoOpenAI', ProviderTypeEnum::cloud());
            $model = new WprsOaiImageModelImpl($mm, $pm);
            $model->setConfig(wprs_oai_build_config($step['config'] ?? []));
            $model->setRequestAuthentication(new ApiKeyRequestAuthentication('k'));
            $resp = new Response(
                (int) ($step['resp_status'] ?? 200),
                [],
                isset($step['resp_data']) ? json_encode($step['resp_data']) : null
            );
            $transporter = new WprsOaiMockTransporter($resp);
            $model->setHttpTransporter($transporter);
            $msgs = wprs_oai_build_messages($step['prompt'] ?? []);
            try {
                $res = $model->generateImageResult($msgs);
                $cands = [];
                foreach ($res->getCandidates() as $cand) {
                    $f = $cand->getMessage()->getParts()[0]->getFile();
                    $fOut = $f->isRemote()
                        ? ['file_type' => 'remote', 'url' => $f->getUrl(), 'mime' => $f->getMimeType()]
                        : ['file_type' => 'inline', 'b64' => $f->getBase64Data(), 'mime' => $f->getMimeType()];
                    $cands[] = ['file' => $fOut, 'finish_reason' => $cand->getFinishReason()->value];
                }
                $u = $res->getTokenUsage();
                $results[] = [
                    'params' => $transporter->lastRequest->getData(),
                    'result' => [
                        'id' => $res->getId(),
                        'candidates' => $cands,
                        'usage' => ['prompt' => $u->getPromptTokens(), 'completion' => $u->getCompletionTokens(), 'total' => $u->getTotalTokens()],
                        'additional' => (object) $res->getAdditionalData(),
                    ],
                ];
            } catch (\Throwable $e) {
                if ($transporter->lastRequest !== null) {
                    $results[] = [
                        'params' => $transporter->lastRequest->getData(),
                        'error' => ['error_class' => get_class($e), 'error_message' => $e->getMessage()],
                    ];
                } else {
                    $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
                }
            }
        }
    } finally {
        AiClient::setCache($savedCache);
    }
    return $results;
}

function wprs_oai_run_discovery(array $in): array {
    $results = [];
    $saved = ClassDiscovery::getStrategies();
    try {
        foreach ($in['steps'] as $step) {
            $op = $step['op'];
            if ($op === 'strategies_and_conditions') {
                ClassDiscovery::setStrategies(['StratA']);
                ClassDiscovery::appendStrategy('StratB');
                ClassDiscovery::prependStrategy('Strat0');
                $strats = array_values((array) ClassDiscovery::getStrategies());
                $conds = [
                    WprsDiscoveryProbe::evalCond(\stdClass::class),
                    WprsDiscoveryProbe::evalCond('NoSuchClassXYZ'),
                    WprsDiscoveryProbe::evalCond(true),
                    WprsDiscoveryProbe::evalCond(false),
                    WprsDiscoveryProbe::evalCond([\stdClass::class, true]),
                    WprsDiscoveryProbe::evalCond([\stdClass::class, false]),
                    WprsDiscoveryProbe::evalCond(fn() => true),
                    WprsDiscoveryProbe::evalCond(123),
                ];
                $results[] = [
                    'strategies' => $strats,
                    'conds' => $conds,
                    'safe_exists' => [
                        ClassDiscovery::safeClassExists(\stdClass::class),
                        ClassDiscovery::safeClassExists('NoSuchClassXYZ'),
                    ],
                ];
            } elseif ($op === 'psr17_and_psr18_not_found') {
                ClassDiscovery::setStrategies([]);
                $psr17Msgs = [];
                foreach ([
                    'findRequestFactory',
                    'findResponseFactory',
                    'findServerRequestFactory',
                    'findStreamFactory',
                    'findUploadedFileFactory',
                    'findUriFactory',
                    'findUrlFactory',
                ] as $m) {
                    try { Psr17FactoryDiscovery::$m(); } catch (\Throwable $e) { $psr17Msgs[] = $e->getMessage(); }
                }
                $psr18Msg = '';
                try { Psr18ClientDiscovery::find(); } catch (\Throwable $e) { $psr18Msg = $e->getMessage(); }

                $ncfEx = new NoCandidateFoundException('MyStrategy', [
                    ['class' => 'Foo\\Bar'],
                    ['class' => ['Baz', 'make']],
                    ['class' => 42],
                ]);
                $dfeEx = DiscoveryFailedException::create([$ncfEx]);
                $puliErr = null;
                try { PuliBetaStrategy::getCandidates('Any'); } catch (\Throwable $e) {
                    $puliErr = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
                }
                $rmStr = new ReflectionMethod($ncfEx, 'stringify');
                $rmStr->setAccessible(true);
                $results[] = [
                    'psr17_msgs' => $psr17Msgs,
                    'psr18_msg' => $psr18Msg,
                    'ncf' => $ncfEx->getMessage(),
                    'dfe' => $dfeEx->getMessage(),
                    'dfe_count' => count($dfeEx->getExceptions()),
                    'puli' => $puliErr,
                    'stringified' => [
                        $rmStr->invoke($ncfEx, 'Foo'),
                        $rmStr->invoke($ncfEx, ['Bar', 'create']),
                        $rmStr->invoke($ncfEx, new \stdClass()),
                        $rmStr->invoke($ncfEx, 123),
                    ],
                ];
            } elseif ($op === 'common_strategies') {
                $reqCands = array_map(fn($c) => $c['class'], CommonPsr17ClassesStrategy::getCandidates(RequestFactoryInterface::class));
                $respCands = array_map(fn($c) => $c['class'], CommonPsr17ClassesStrategy::getCandidates(ResponseFactoryInterface::class));
                $unkCands = CommonPsr17ClassesStrategy::getCandidates('Unknown\\Iface');
                $commonCounts = [
                    count(CommonClassesStrategy::getCandidates('WordPress\\AiClientDependencies\\Http\\Message\\MessageFactory')),
                    count(CommonClassesStrategy::getCandidates('WordPress\\AiClientDependencies\\Psr\\Http\\Client\\ClientInterface')),
                    count(CommonClassesStrategy::getCandidates('Unknown\\Iface')),
                ];
                ClassDiscovery::setStrategies([WprsNyholmPsr17Strategy::class]);
                $isInstalled = CommonClassesStrategy::isPsr17FactoryInstalled();
                $foundFactories = [
                    get_class(Psr17FactoryDiscovery::findRequestFactory()),
                    get_class(Psr17FactoryDiscovery::findResponseFactory()),
                    get_class(Psr17FactoryDiscovery::findServerRequestFactory()),
                    get_class(Psr17FactoryDiscovery::findStreamFactory()),
                    get_class(Psr17FactoryDiscovery::findUploadedFileFactory()),
                    get_class(Psr17FactoryDiscovery::findUriFactory()),
                    get_class(Psr17FactoryDiscovery::findUrlFactory()),
                ];
                $instInvalid = '';
                try { WprsDiscoveryProbe::inst(123); } catch (\Throwable $e) { $instInvalid = $e->getMessage(); }
                $instThrow = '';
                try { WprsDiscoveryProbe::inst(function () { throw new \Exception('boom'); }); } catch (\Throwable $e) { $instThrow = $e->getMessage(); }
                $results[] = [
                    'req_cands' => $reqCands,
                    'resp_cands' => $respCands,
                    'unk_cands' => $unkCands,
                    'common_counts' => $commonCounts,
                    'is_guzzle_psr18' => CommonClassesStrategy::isGuzzleImplementingPsr18(),
                    'is_symfony_httplug' => CommonClassesStrategy::isSymfonyImplementingHttpClient(),
                    'is_psr17_installed_with_nyholm' => $isInstalled,
                    'found_factories' => $foundFactories,
                    'instantiate_invalid_err' => $instInvalid,
                    'instantiate_throw_err' => $instThrow,
                ];
            }
        }
    } finally {
        ClassDiscovery::setStrategies($saved);
    }
    return $results;
}

function wprs_oai_run_httplug(array $in): array {
    // Define stub interfaces required by HttplugFactory.php guard when php-http/message-factory is absent.
    if (!interface_exists('WordPress\\AiClientDependencies\\Http\\Message\\MessageFactory')) {
        eval('namespace WordPress\\AiClientDependencies\\Http\\Message; interface MessageFactory {} interface StreamFactory {} interface UriFactory {}');
    }
    require_once ABSPATH . 'wp-includes/php-ai-client/third-party/Nyholm/Psr7/Factory/HttplugFactory.php';
    $factory = new \WordPress\AiClientDependencies\Nyholm\Psr7\Factory\HttplugFactory();
    $results = [];
    foreach ($in['steps'] as $step) {
        $req = $factory->createRequest($step['method'], $step['uri'], ['X-Custom' => 'val'], $step['body'], $step['version']);
        $resp = $factory->createResponse($step['status'], $step['reason'], ['Content-Type' => 'application/json'], $step['resp_body'], $step['version']);
        $stream = $factory->createStream($step['stream_body']);
        $u1 = $factory->createUri('https://example.test/u?a=1');
        $u2 = $factory->createUri($u1);
        $results[] = [
            'req' => [
                'method' => $req->getMethod(),
                'uri' => (string) $req->getUri(),
                'headers' => (object) $req->getHeaders(),
                'body' => (string) $req->getBody(),
                'protocol' => $req->getProtocolVersion(),
            ],
            'resp' => [
                'status' => $resp->getStatusCode(),
                'reason' => $resp->getReasonPhrase(),
                'headers' => (object) $resp->getHeaders(),
                'body' => (string) $resp->getBody(),
                'protocol' => $resp->getProtocolVersion(),
            ],
            'stream' => (string) $stream,
            'uri1' => (string) $u1,
            'uri2' => (string) $u2,
        ];
    }
    return $results;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$runners = [
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult' => [
        'wp-includes/php-ai-client/src/Providers/OpenAiCompatibleImplementation/AbstractOpenAiCompatibleTextGenerationModel.php',
        'wprs_oai_run_text',
    ],
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult' => [
        'wp-includes/php-ai-client/src/Providers/OpenAiCompatibleImplementation/AbstractOpenAiCompatibleImageGenerationModel.php',
        'wprs_oai_run_image',
    ],
    'WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies' => [
        'wp-includes/php-ai-client/third-party/Http/Discovery/ClassDiscovery.php',
        'wprs_oai_run_discovery',
    ],
    'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest' => [
        'wp-includes/php-ai-client/third-party/Nyholm/Psr7/Factory/HttplugFactory.php',
        'wprs_oai_run_httplug',
    ],
];

[$source, $runner] = $runners[$function];
$cases = [];
foreach ($entries as $entry) {
    $cases[] = [
        'id' => $entry['id'],
        'input' => $entry['input'],
        'expected' => $runner($entry['input']),
    ];
}

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo 'wrote ' . count($cases) . " cases for $function\n";
