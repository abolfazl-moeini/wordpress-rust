<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/php-ai-client/autoload.php';

use WordPress\AiClient\AiClient;
use WordPress\AiClient\Builders\PromptBuilder;
use WordPress\AiClient\Common\Traits\WithDataCachingTrait;
use WordPress\AiClient\Events\AfterGenerateResultEvent;
use WordPress\AiClient\Events\BeforeGenerateResultEvent;
use WordPress\AiClient\Files\DTO\File;
use WordPress\AiClient\Messages\DTO\Message;
use WordPress\AiClient\Messages\DTO\MessagePart;
use WordPress\AiClient\Messages\Enums\MessageRoleEnum;
use WordPress\AiClient\Messages\Enums\ModalityEnum;
use WordPress\AiClient\Providers\AbstractProvider;
use WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiBasedModel;
use WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiBasedModelMetadataDirectory;
use WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiProvider;
use WordPress\AiClient\Providers\ApiBasedImplementation\GenerateTextApiBasedProviderAvailability;
use WordPress\AiClient\Providers\ApiBasedImplementation\ListModelsApiBasedProviderAvailability;
use WordPress\AiClient\Providers\Contracts\ModelMetadataDirectoryInterface;
use WordPress\AiClient\Providers\Contracts\ProviderAvailabilityInterface;
use WordPress\AiClient\Providers\DTO\ProviderMetadata;
use WordPress\AiClient\Providers\Enums\ProviderTypeEnum;
use WordPress\AiClient\Providers\Http\Abstracts\AbstractClientDiscoveryStrategy;
use WordPress\AiClient\Providers\Http\Contracts\ClientWithOptionsInterface;
use WordPress\AiClient\Providers\Http\Contracts\HttpTransporterInterface;
use WordPress\AiClient\Providers\Http\Contracts\RequestAuthenticationInterface;
use WordPress\AiClient\Providers\Http\DTO\ApiKeyRequestAuthentication;
use WordPress\AiClient\Providers\Http\DTO\Request;
use WordPress\AiClient\Providers\Http\DTO\RequestOptions;
use WordPress\AiClient\Providers\Http\DTO\Response;
use WordPress\AiClient\Providers\Http\Enums\HttpMethodEnum;
use WordPress\AiClient\Providers\Http\HttpTransporter;
use WordPress\AiClient\Providers\Http\HttpTransporterFactory;
use WordPress\AiClient\Providers\Http\Traits\WithHttpTransporterTrait;
use WordPress\AiClient\Providers\Http\Traits\WithRequestAuthenticationTrait;
use WordPress\AiClient\Providers\Models\Contracts\ModelInterface;
use WordPress\AiClient\Providers\Models\DTO\ModelConfig;
use WordPress\AiClient\Providers\Models\DTO\ModelMetadata;
use WordPress\AiClient\Providers\Models\DTO\SupportedOption;
use WordPress\AiClient\Providers\Models\Enums\CapabilityEnum;
use WordPress\AiClient\Providers\Models\Enums\OptionEnum;
use WordPress\AiClient\Providers\Models\ImageGeneration\Contracts\ImageGenerationModelInterface;
use WordPress\AiClient\Providers\Models\SpeechGeneration\Contracts\SpeechGenerationModelInterface;
use WordPress\AiClient\Providers\Models\TextGeneration\Contracts\TextGenerationModelInterface;
use WordPress\AiClient\Providers\Models\TextToSpeechConversion\Contracts\TextToSpeechConversionModelInterface;
use WordPress\AiClient\Providers\Models\VideoGeneration\Contracts\VideoGenerationModelInterface;
use WordPress\AiClient\Providers\ProviderRegistry;
use WordPress\AiClient\Results\DTO\Candidate;
use WordPress\AiClient\Results\DTO\GenerativeAiResult;
use WordPress\AiClient\Results\DTO\TokenUsage;
use WordPress\AiClient\Results\Enums\FinishReasonEnum;
use WordPress\AiClientDependencies\Http\Discovery\Psr18ClientDiscovery;
use WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory;
use WordPress\AiClientDependencies\Nyholm\Psr7\Response as Psr7Response;
use WordPress\AiClientDependencies\Psr\EventDispatcher\EventDispatcherInterface;
use WordPress\AiClientDependencies\Psr\Http\Client\ClientExceptionInterface;
use WordPress\AiClientDependencies\Psr\Http\Client\ClientInterface;
use WordPress\AiClientDependencies\Psr\Http\Client\NetworkExceptionInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\RequestInterface;
use WordPress\AiClientDependencies\Psr\Http\Message\ResponseInterface;
use WordPress\AiClientDependencies\Psr\SimpleCache\CacheInterface;

function wprs_ai_make_opts(?array $spec): ?RequestOptions {
    if ($spec === null) {
        return null;
    }
    $o = new RequestOptions();
    if (array_key_exists('timeout', $spec) && $spec['timeout'] !== null) {
        $o->setTimeout((float) $spec['timeout']);
    }
    if (array_key_exists('connect_timeout', $spec) && $spec['connect_timeout'] !== null) {
        $o->setConnectTimeout((float) $spec['connect_timeout']);
    }
    if (array_key_exists('max_redirects', $spec) && $spec['max_redirects'] !== null) {
        $o->setMaxRedirects((int) $spec['max_redirects']);
    }
    return $o;
}

function wprs_ai_opts_out(?RequestOptions $o): ?array {
    if ($o === null) {
        return null;
    }
    return [
        'timeout' => $o->getTimeout(),
        'connect_timeout' => $o->getConnectTimeout(),
        'max_redirects' => $o->getMaxRedirects(),
    ];
}

function wprs_ai_make_result(string $kind, string $modelId, array $messages, ModelConfig $config, ProviderMetadata $pm, ModelMetadata $mm): GenerativeAiResult {
    $count = max(1, (int) ($config->getCandidateCount() ?? 1));
    $last = end($messages);
    $parts = $last ? $last->getParts() : [];
    $promptText = !empty($parts) ? (string) ($parts[0]->getText() ?? '') : '';
    $cands = [];
    for ($i = 0; $i < $count; $i++) {
        $tag = "$kind:$modelId:$promptText:$i";
        if ($kind === 'text') {
            $part = new MessagePart($tag);
        } else {
            $mime = $kind === 'image' ? 'image/png' : ($kind === 'video' ? 'video/mp4' : 'audio/mpeg');
            $part = new MessagePart(new File('https://example.test/' . rawurlencode($tag), $mime));
        }
        $cands[] = new Candidate(new Message(MessageRoleEnum::model(), [$part]), FinishReasonEnum::stop());
    }
    return new GenerativeAiResult('res-1', $cands, new TokenUsage(1, 1, 2), $pm, $mm);
}

class WprsAiRecordingDispatcher implements EventDispatcherInterface {
    public array $events = [];
    public function dispatch(object $event): object {
        if ($event instanceof BeforeGenerateResultEvent) {
            $this->events[] = 'before:' . $event->getModel()->metadata()->getId() . ':' . $event->getCapability()->value;
        } elseif ($event instanceof AfterGenerateResultEvent) {
            $this->events[] = 'after:' . $event->getModel()->metadata()->getId() . ':' . $event->getCapability()->value . ':' . count($event->getResult()->getCandidates());
        }
        return $event;
    }
}

class WprsAiTextModel extends AbstractApiBasedModel implements TextGenerationModelInterface {
    public bool $failOnGenerate = false;
    public static array $boundOpts = [];
    public function generateTextResult(array $prompt): GenerativeAiResult {
        if ($this->getRequestOptions() !== null) {
            self::$boundOpts[] = [$this->metadata()->getId(), wprs_ai_opts_out($this->getRequestOptions())];
        }
        if ($this->failOnGenerate) {
            throw new \RuntimeException('forced generation failure');
        }
        return wprs_ai_make_result('text', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
}

class WprsAiImageOnlyModel extends AbstractApiBasedModel implements ImageGenerationModelInterface {
    public function generateImageResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('image', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
}

class WprsAiOmniModel extends AbstractApiBasedModel implements
    TextGenerationModelInterface,
    ImageGenerationModelInterface,
    TextToSpeechConversionModelInterface,
    SpeechGenerationModelInterface,
    VideoGenerationModelInterface
{
    public function generateTextResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('text', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
    public function generateImageResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('image', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
    public function convertTextToSpeechResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('tts', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
    public function generateSpeechResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('speech', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
    public function generateVideoResult(array $prompt): GenerativeAiResult {
        return wprs_ai_make_result('video', $this->metadata()->getId(), $prompt, $this->getConfig(), $this->providerMetadata(), $this->metadata());
    }
}

class WprsAiTestModelMetadataDirectory extends AbstractApiBasedModelMetadataDirectory {
    public array $models = [];
    public bool $failOnList = false;
    public int $listCalls = 0;
    public function __construct(array $models = []) {
        $this->models = $models;
    }
    protected function sendListModelsRequest(): array {
        $this->listCalls++;
        if ($this->failOnList) {
            throw new \Exception('list models failed');
        }
        $map = [];
        foreach ($this->models as $m) {
            $map[$m->getId()] = $m;
        }
        return $map;
    }
    public function publicBaseCacheKey(): string {
        return $this->getBaseCacheKey();
    }
    public function publicCachedKeys(): array {
        return $this->getCachedKeys();
    }
}

function wprs_ai_supported_options(): array {
    return [
        new SupportedOption(OptionEnum::inputModalities(), [[ModalityEnum::text()]]),
        new SupportedOption(OptionEnum::outputModalities(), [
            [ModalityEnum::text()],
            [ModalityEnum::image()],
            [ModalityEnum::audio()],
            [ModalityEnum::video()],
        ]),
        new SupportedOption(OptionEnum::candidateCount()),
    ];
}

class WprsAiDemoDirA extends WprsAiTestModelMetadataDirectory {}
class WprsAiDemoDirB extends WprsAiTestModelMetadataDirectory {}

class WprsAiDemoProviderA extends AbstractApiProvider {
    public static array $specs = [];
    protected static function baseUrl(): string { return 'https://a.example.test/v1'; }
    protected static function createProviderMetadata(): ProviderMetadata {
        return new ProviderMetadata('prov-a', 'Prov A', ProviderTypeEnum::cloud());
    }
    protected static function createProviderAvailability(): ProviderAvailabilityInterface {
        return new class implements ProviderAvailabilityInterface {
            public function isConfigured(): bool { return true; }
        };
    }
    protected static function createModelMetadataDirectory(): ModelMetadataDirectoryInterface {
        $metas = [];
        foreach (self::$specs as $s) {
            $caps = array_map(fn($c) => CapabilityEnum::from($c), $s['capabilities']);
            $metas[] = new ModelMetadata($s['id'], $s['id'], $caps, wprs_ai_supported_options());
        }
        return new WprsAiDemoDirA($metas);
    }
    protected static function createModel(ModelMetadata $mm, ProviderMetadata $pm): ModelInterface {
        foreach (self::$specs as $s) {
            if ($s['id'] === $mm->getId()) {
                if (count($s['interfaces']) > 1) {
                    return new WprsAiOmniModel($mm, $pm);
                }
                if (in_array('ImageGenerationModelInterface', $s['interfaces'], true)) {
                    return new WprsAiImageOnlyModel($mm, $pm);
                }
                return new WprsAiTextModel($mm, $pm);
            }
        }
        return new WprsAiTextModel($mm, $pm);
    }
}

class WprsAiDemoProviderB extends AbstractApiProvider {
    public static array $specs = [];
    protected static function baseUrl(): string { return 'https://b.example.test/v1'; }
    protected static function createProviderMetadata(): ProviderMetadata {
        return new ProviderMetadata('prov-b', 'Prov B', ProviderTypeEnum::cloud());
    }
    protected static function createProviderAvailability(): ProviderAvailabilityInterface {
        return new class implements ProviderAvailabilityInterface {
            public function isConfigured(): bool { return true; }
        };
    }
    protected static function createModelMetadataDirectory(): ModelMetadataDirectoryInterface {
        $metas = [];
        foreach (self::$specs as $s) {
            $caps = array_map(fn($c) => CapabilityEnum::from($c), $s['capabilities']);
            $metas[] = new ModelMetadata($s['id'], $s['id'], $caps, wprs_ai_supported_options());
        }
        return new WprsAiDemoDirB($metas);
    }
    protected static function createModel(ModelMetadata $mm, ProviderMetadata $pm): ModelInterface {
        return new WprsAiTextModel($mm, $pm);
    }
}

class WprsAiApiProviderTest extends AbstractApiProvider {
    public static int $metaCreates = 0;
    public static int $availCreates = 0;
    public static ?WprsAiTestModelMetadataDirectory $lastDir = null;
    protected static function baseUrl(): string { return 'https://api.example.test/v1'; }
    protected static function createProviderMetadata(): ProviderMetadata {
        self::$metaCreates++;
        return new ProviderMetadata('demo-api', 'Demo API', ProviderTypeEnum::cloud());
    }
    protected static function createProviderAvailability(): ProviderAvailabilityInterface {
        self::$availCreates++;
        return new class implements ProviderAvailabilityInterface {
            public function isConfigured(): bool { return true; }
        };
    }
    protected static function createModelMetadataDirectory(): ModelMetadataDirectoryInterface {
        self::$lastDir = new WprsAiTestModelMetadataDirectory([
            new ModelMetadata('m-text', 'Text Model', [CapabilityEnum::textGeneration()], []),
            new ModelMetadata('m-img', 'Image Model', [CapabilityEnum::imageGeneration()], []),
        ]);
        return self::$lastDir;
    }
    protected static function createModel(ModelMetadata $mm, ProviderMetadata $pm): ModelInterface {
        if ($mm->getId() === 'm-img') {
            return new WprsAiImageOnlyModel($mm, $pm);
        }
        return new WprsAiTextModel($mm, $pm);
    }
}

class WprsAiSimpleCache implements CacheInterface {
    public array $store = [];
    public function get($key, $default = null) { return array_key_exists($key, $this->store) ? $this->store[$key] : $default; }
    public function set($key, $value, $ttl = null) { $this->store[$key] = $value; return true; }
    public function delete($key) { unset($this->store[$key]); return true; }
    public function clear() { $this->store = []; return true; }
    public function getMultiple($keys, $default = null) { return []; }
    public function setMultiple($values, $ttl = null) { return true; }
    public function deleteMultiple($keys) { return true; }
    public function has($key) { return array_key_exists($key, $this->store); }
}

class WprsAiCacheHolder {
    use WithDataCachingTrait;
    private string $base;
    public function __construct(string $base) { $this->base = $base; }
    protected function getBaseCacheKey(): string { return $this->base; }
    protected function getCachedKeys(): array { return ['alpha', 'beta']; }
    public function callHas(string $k): bool { return $this->hasCache($k); }
    public function callGet(string $k, $d = null) { return $this->getCache($k, $d); }
    public function callSet(string $k, $v, $ttl = null): bool { return $this->setCache($k, $v, $ttl); }
    public function callCached(string $k, callable $cb, $ttl = null) { return $this->cached($k, $cb, $ttl); }
    public function callBuildKey(string $k): string { return $this->buildCacheKey($k); }
}

class WprsAiMockNetworkException extends \RuntimeException implements NetworkExceptionInterface {
    private RequestInterface $req;
    public function __construct(string $msg, RequestInterface $req) { parent::__construct($msg); $this->req = $req; }
    public function getRequest(): RequestInterface { return $this->req; }
}

class WprsAiMockClientException extends \RuntimeException implements ClientExceptionInterface {}

class WprsAiTestDiscoveryStrategy extends AbstractClientDiscoveryStrategy {
    protected static function createClient(Psr17Factory $psr17Factory): ClientInterface {
        return new class implements ClientInterface {
            public function sendRequest(RequestInterface $request): ResponseInterface {
                return new Psr7Response(200);
            }
        };
    }
}

function wprs_ai_extract_file_tag(File $f): string {
    $url = (string) $f->getUrl();
    return rawurldecode(str_replace('https://example.test/', '', $url));
}

function wprs_ai_run_prompt_builder(array $in): array {
    $savedCache = AiClient::getCache();
    AiClient::setCache(null);
    try {
    WprsAiDemoProviderA::$specs = $in['providers'][0]['models'];
    WprsAiDemoProviderB::$specs = $in['providers'][1]['models'];
    $reg = new ProviderRegistry();
    $reg->registerProvider(WprsAiDemoProviderA::class);
    $reg->registerProvider(WprsAiDemoProviderB::class);
    $dummyTransporter = new class implements HttpTransporterInterface {
        public function send(Request $request, ?RequestOptions $options = null): Response {
            return new Response(200, [], '');
        }
    };
    $reg->setHttpTransporter($dummyTransporter);

    $results = [];
    foreach ($in['steps'] as $step) {
        WprsAiTextModel::$boundOpts = [];
        $disp = new WprsAiRecordingDispatcher();
        $pb = new PromptBuilder($reg, $step['prompt'] ?? null, $disp);
        if (!empty($step['provider'])) {
            $pb->usingProvider($step['provider']);
        }
        if (!empty($step['prefs'])) {
            $pb->usingModelPreference(...$step['prefs']);
        }
        if (!empty($step['explicit_model'])) {
            $em = $step['explicit_model'];
            $caps = array_map(fn($c) => CapabilityEnum::from($c), $em['capabilities']);
            $mm = new ModelMetadata($em['id'], $em['id'], $caps, wprs_ai_supported_options());
            $pm = new ProviderMetadata($em['provider_id'] ?? 'prov-a', 'Prov A', ProviderTypeEnum::cloud());
            $model = in_array('ImageGenerationModelInterface', $em['interfaces'], true)
                ? new WprsAiImageOnlyModel($mm, $pm)
                : new WprsAiTextModel($mm, $pm);
            $pb->usingModel($model);
        }
        if (!empty($step['request_options'])) {
            $pb->usingRequestOptions(wprs_ai_make_opts($step['request_options']));
        }
        $op = $step['op'];
        try {
            if ($op === 'support_matrix') {
                $results[] = [
                    'inferred' => $pb->isSupported(),
                    'text' => $pb->isSupportedForTextGeneration(),
                    'image' => $pb->isSupportedForImageGeneration(),
                    'tts' => $pb->isSupportedForTextToSpeechConversion(),
                    'video' => $pb->isSupportedForVideoGeneration(),
                    'speech' => $pb->isSupportedForSpeechGeneration(),
                    'music' => $pb->isSupportedForMusicGeneration(),
                    'embedding' => $pb->isSupportedForEmbeddingGeneration(),
                ];
            } elseif ($op === 'generate_text') {
                $t = $pb->generateText();
                $results[] = ['ok' => $t, 'events' => $disp->events, 'bound_opts' => WprsAiTextModel::$boundOpts];
            } elseif ($op === 'generate_texts') {
                $results[] = ['ok' => $pb->generateTexts($step['count'] ?? null), 'events' => $disp->events];
            } elseif ($op === 'generate_image') {
                $results[] = ['ok' => wprs_ai_extract_file_tag($pb->generateImage()), 'events' => $disp->events];
            } elseif ($op === 'generate_images') {
                $results[] = ['ok' => array_map('wprs_ai_extract_file_tag', $pb->generateImages($step['count'] ?? null)), 'events' => $disp->events];
            } elseif ($op === 'convert_tts') {
                $results[] = ['ok' => wprs_ai_extract_file_tag($pb->convertTextToSpeech()), 'events' => $disp->events];
            } elseif ($op === 'convert_tts_many') {
                $results[] = ['ok' => array_map('wprs_ai_extract_file_tag', $pb->convertTextToSpeeches($step['count'] ?? null)), 'events' => $disp->events];
            } elseif ($op === 'generate_speech') {
                $results[] = ['ok' => wprs_ai_extract_file_tag($pb->generateSpeech()), 'events' => $disp->events];
            } elseif ($op === 'generate_speeches') {
                $results[] = ['ok' => array_map('wprs_ai_extract_file_tag', $pb->generateSpeeches($step['count'] ?? null)), 'events' => $disp->events];
            } elseif ($op === 'generate_video') {
                $results[] = ['ok' => wprs_ai_extract_file_tag($pb->generateVideo()), 'events' => $disp->events];
            } elseif ($op === 'generate_videos') {
                $results[] = ['ok' => array_map('wprs_ai_extract_file_tag', $pb->generateVideos($step['count'] ?? null)), 'events' => $disp->events];
            } elseif ($op === 'generate_result_inferred') {
                $res = $pb->generateResult();
                $outs = array_map('wprs_ai_extract_file_tag', $res->toFiles());
                $results[] = ['model' => $res->getModelMetadata()->getId(), 'outs' => $outs, 'events' => $disp->events];
            } elseif ($op === 'generate_result_cap') {
                $res = $pb->generateResult(CapabilityEnum::from($step['capability']));
                $results[] = ['model' => $res->getModelMetadata()->getId(), 'outs' => $res->toTexts(), 'events' => $disp->events];
            }
        } catch (\Throwable $e) {
            $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
        }
    }
    return $results;
    } finally {
        AiClient::setCache($savedCache);
    }
}

function wprs_ai_run_caching(array $in): array {
    $results = [];
    $savedCache = AiClient::getCache();
    try {
        foreach ($in['steps'] as $step) {
            $psr = new WprsAiSimpleCache();
            AiClient::setCache($step['use_psr_cache'] ? $psr : null);
            $holder = new WprsAiCacheHolder($step['base_key']);
            $calls = 0;
            $hasBefore = $holder->callHas('alpha');
            $defVal = $holder->callGet('alpha', 'fallback');
            $c1 = $holder->callCached('alpha', function () use (&$calls) { $calls++; return ['v' => 1]; }, 60);
            $c2 = $holder->callCached('alpha', function () use (&$calls) { $calls++; return ['v' => 999]; }, 60);
            $hasAfter = $holder->callHas('alpha');
            $setBeta = $holder->callSet('beta', 'two', 120);
            $gotBeta = $holder->callGet('beta');
            $fullKey = $holder->callBuildKey('alpha');
            $psrKeysBefore = array_keys($psr->store);
            sort($psrKeysBefore);
            $holder->invalidateCaches();
            $results[] = [
                'has_before' => $hasBefore,
                'def_val' => $defVal,
                'c1' => $c1,
                'c2' => $c2,
                'compute_calls' => $calls,
                'has_after' => $hasAfter,
                'set_beta' => $setBeta,
                'got_beta' => $gotBeta,
                'full_key_alpha' => $fullKey,
                'psr_keys_before' => $psrKeysBefore,
                'has_alpha_after_inv' => $holder->callHas('alpha'),
                'has_beta_after_inv' => $holder->callHas('beta'),
            ];
        }
    } finally {
        AiClient::setCache($savedCache);
    }
    return $results;
}

function wprs_ai_run_provider(array $in): array {
    $results = [];
    $savedCache = AiClient::getCache();
    AiClient::setCache(null);
    try {
        foreach ($in['steps'] as $step) {
            $urlEmpty = WprsAiApiProviderTest::url();
            $urlSlash = WprsAiApiProviderTest::url('/chat/completions');
            $urlPlain = WprsAiApiProviderTest::url('models');
            $m1 = WprsAiApiProviderTest::metadata();
            $m2 = WprsAiApiProviderTest::metadata();
            WprsAiApiProviderTest::availability();
            $a1 = WprsAiApiProviderTest::$availCreates;
            WprsAiApiProviderTest::availability();
            $a2 = WprsAiApiProviderTest::$availCreates;

            /** @var WprsAiTestModelMetadataDirectory $dir */
            $dir = WprsAiApiProviderTest::modelMetadataDirectory();
            $baseCacheKey = $dir->publicBaseCacheKey();
            $cachedKeys = $dir->publicCachedKeys();
            $listed1 = array_map(fn($m) => $m->getId(), $dir->listModelMetadata());
            $hasHit = $dir->hasModelMetadata('m-text');
            $hasMiss = $dir->hasModelMetadata('nope');
            $gotOk = $dir->getModelMetadata('m-img')->getName();
            $gotErr = null;
            try {
                $dir->getModelMetadata('missing');
            } catch (\Throwable $e) {
                $gotErr = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
            $listCallsCached = $dir->listCalls;

            /** @var WprsAiTextModel $model */
            $model = WprsAiApiProviderTest::model('m-text', ModelConfig::fromArray([ModelConfig::KEY_MAX_TOKENS => 42]));
            $cfgMaxTokens = $model->getConfig()->getMaxTokens();
            $reqOptsBefore = wprs_ai_opts_out($model->getRequestOptions());
            $model->setRequestOptions(wprs_ai_make_opts(['timeout' => 12.5, 'connect_timeout' => 3.0, 'max_redirects' => 2]));
            $reqOptsAfter = wprs_ai_opts_out($model->getRequestOptions());

            $availGenTrue = (new GenerateTextApiBasedProviderAvailability(clone $model))->isConfigured();
            $failModel = clone $model;
            $failModel->failOnGenerate = true;
            $availGenFalse = (new GenerateTextApiBasedProviderAvailability($failModel))->isConfigured();
            $imgModel = WprsAiApiProviderTest::model('m-img');
            $availGenBad = null;
            try {
                new GenerateTextApiBasedProviderAvailability($imgModel);
            } catch (\Throwable $e) {
                $availGenBad = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }

            $dirOk = new WprsAiTestModelMetadataDirectory([]);
            $availListTrue = (new ListModelsApiBasedProviderAvailability($dirOk))->isConfigured();
            $dirFail = new WprsAiTestModelMetadataDirectory([]);
            $dirFail->failOnList = true;
            $availListFalse = (new ListModelsApiBasedProviderAvailability($dirFail))->isConfigured();

            $results[] = [
                'url_empty' => $urlEmpty,
                'url_slash' => $urlSlash,
                'url_plain' => $urlPlain,
                'provider_id' => $m1->getId(),
                'meta_creates' => WprsAiApiProviderTest::$metaCreates,
                'avail_creates' => [$a1, $a2],
                'base_cache_key' => $baseCacheKey,
                'cached_keys' => $cachedKeys,
                'listed1' => $listed1,
                'has_hit' => $hasHit,
                'has_miss' => $hasMiss,
                'got_ok' => $gotOk,
                'got_err' => $gotErr,
                'list_calls_cached' => $listCallsCached,
                'model_id' => $model->metadata()->getId(),
                'model_prov_id' => $model->providerMetadata()->getId(),
                'cfg_max_tokens' => $cfgMaxTokens,
                'req_opts_before' => $reqOptsBefore,
                'req_opts_after' => $reqOptsAfter,
                'avail_gen_true' => $availGenTrue,
                'avail_gen_false' => $availGenFalse,
                'avail_gen_bad_iface' => $availGenBad,
                'avail_list_true' => $availListTrue,
                'avail_list_false' => $availListFalse,
            ];
        }
    } finally {
        AiClient::setCache($savedCache);
    }
    return $results;
}

function wprs_ai_run_transporter(array $in): array {
    $results = [];
    $psr17 = new Psr17Factory();
    foreach ($in['steps'] as $step) {
        $op = $step['op'];
        if ($op === 'send') {
            $state = (object) [
                'dispatch' => '',
                'req' => null,
                'merged' => null,
                'guzzle_opts' => null,
            ];
            $respStatus = (int) ($step['resp_status'] ?? 200);
            $respBody = (string) ($step['resp_body'] ?? '');
            $kind = $step['client_kind'] ?? 'standard';
            if ($kind === 'with_options') {
                $client = new class($state, $respStatus, $respBody) implements ClientInterface, ClientWithOptionsInterface {
                    public function __construct(private object $s, private int $st, private string $b) {}
                    public function sendRequest(RequestInterface $request): ResponseInterface {
                        $this->s->dispatch = 'sendRequest';
                        $this->s->req = $request;
                        return new Psr7Response($this->st, ['X-Test' => ['ok']], $this->b);
                    }
                    public function sendRequestWithOptions(RequestInterface $request, RequestOptions $options): ResponseInterface {
                        $this->s->dispatch = 'sendRequestWithOptions';
                        $this->s->req = $request;
                        $this->s->merged = $options;
                        return new Psr7Response($this->st, ['X-Test' => ['ok']], $this->b);
                    }
                };
            } elseif ($kind === 'guzzle') {
                $client = new class($state, $respStatus, $respBody) implements ClientInterface {
                    public function __construct(private object $s, private int $st, private string $b) {}
                    public function sendRequest(RequestInterface $request): ResponseInterface {
                        $this->s->dispatch = 'sendRequest';
                        $this->s->req = $request;
                        return new Psr7Response($this->st, ['X-Test' => ['ok']], $this->b);
                    }
                    public function send(RequestInterface $request, array $options = []): ResponseInterface {
                        $this->s->dispatch = 'sendWithGuzzle';
                        $this->s->req = $request;
                        $this->s->guzzle_opts = $options;
                        return new Psr7Response($this->st, ['X-Test' => ['ok']], $this->b);
                    }
                };
            } elseif ($kind === 'network_err') {
                $client = new class implements ClientInterface {
                    public function sendRequest(RequestInterface $request): ResponseInterface {
                        throw new WprsAiMockNetworkException('DNS failed', $request);
                    }
                };
            } elseif ($kind === 'client_err') {
                $client = new class implements ClientInterface {
                    public function sendRequest(RequestInterface $request): ResponseInterface {
                        throw new WprsAiMockClientException('bad stream');
                    }
                };
            } else {
                $client = new class($state, $respStatus, $respBody) implements ClientInterface {
                    public function __construct(private object $s, private int $st, private string $b) {}
                    public function sendRequest(RequestInterface $request): ResponseInterface {
                        $this->s->dispatch = 'sendRequest';
                        $this->s->req = $request;
                        return new Psr7Response($this->st, ['X-Test' => ['ok']], $this->b);
                    }
                };
            }

            $transporter = new HttpTransporter($client, $psr17, $psr17);
            $rmIsGuzzle = new ReflectionMethod($transporter, 'isGuzzleClient');
            $rmIsGuzzle->setAccessible(true);
            $rmMerge = new ReflectionMethod($transporter, 'mergeOptions');
            $rmMerge->setAccessible(true);

            $reqOpts = wprs_ai_make_opts($step['req_options'] ?? null);
            $paramOpts = wprs_ai_make_opts($step['param_options'] ?? null);
            $req = new Request(
                HttpMethodEnum::from($step['method']),
                $step['uri'],
                ['Content-Type' => ['application/json']],
                $step['body'] ?? null,
                $reqOpts
            );
            try {
                $res = $transporter->send($req, $paramOpts);
                $merged = $rmMerge->invoke($transporter, $reqOpts, $paramOpts);
                $results[] = [
                    'dispatch' => $state->dispatch,
                    'is_guzzle' => $rmIsGuzzle->invoke($transporter, $client),
                    'psr7_method' => $state->req->getMethod(),
                    'psr7_uri' => (string) $state->req->getUri(),
                    'psr7_body' => (string) $state->req->getBody(),
                    'merged_options' => wprs_ai_opts_out($merged),
                    'guzzle_options' => $state->guzzle_opts,
                    'status' => $res->getStatusCode(),
                    'headers' => (object) $res->getHeaders(),
                    'body' => $res->getBody(),
                ];
            } catch (\Throwable $e) {
                $results[] = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
        } elseif ($op === 'traits_and_discovery') {
            $htHolder = new class {
                use WithHttpTransporterTrait;
            };
            $htUnset = null;
            try { $htHolder->getHttpTransporter(); } catch (\Throwable $e) {
                $htUnset = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
            $dummyT = new class implements HttpTransporterInterface {
                public function send(Request $request, ?RequestOptions $options = null): Response {
                    return new Response(200, [], '');
                }
            };
            $htHolder->setHttpTransporter($dummyT);
            $htSet = ($htHolder->getHttpTransporter() === $dummyT) ? 'transporter-1' : 'mismatch';

            // Also exercise ProviderRegistry's WithHttpTransporterTrait methods
            $reg = new ProviderRegistry();
            $reg->setHttpTransporter($dummyT);
            $regOk = ($reg->getHttpTransporter() === $dummyT);

            $authHolder = new class {
                use WithRequestAuthenticationTrait;
            };
            $authUnset = null;
            try { $authHolder->getRequestAuthentication(); } catch (\Throwable $e) {
                $authUnset = ['error_class' => get_class($e), 'error_message' => $e->getMessage()];
            }
            $apiKey = new ApiKeyRequestAuthentication('secret');
            $authHolder->setRequestAuthentication($apiKey);
            $authSet = ($authHolder->getRequestAuthentication() === $apiKey) ? 'api-key-1' : 'mismatch';

            $savedStrategies = Psr18ClientDiscovery::getStrategies();
            try {
                WprsAiTestDiscoveryStrategy::init();
                $curStrategies = Psr18ClientDiscovery::getStrategies();
                $prepended = ($curStrategies[0] === WprsAiTestDiscoveryStrategy::class) ? 'CustomStrategy' : 'other';
                $candClientRaw = WprsAiTestDiscoveryStrategy::getCandidates(ClientInterface::class);
                $candClient = array_map(fn($c) => is_callable($c['class']) ? 'callable' : (string) $c['class'], $candClientRaw);
                $candReqRaw = WprsAiTestDiscoveryStrategy::getCandidates('WordPress\AiClientDependencies\Psr\Http\Message\RequestFactoryInterface');
                $candReq = array_map(fn($c) => (string) $c['class'], $candReqRaw);
                $candUnk = WprsAiTestDiscoveryStrategy::getCandidates('Unknown\\Interface');
                $factoryT = HttpTransporterFactory::createTransporter();
            } finally {
                Psr18ClientDiscovery::setStrategies($savedStrategies);
            }

            $results[] = [
                'ht_unset' => $htUnset,
                'ht_set' => $regOk ? $htSet : 'reg-fail',
                'auth_unset' => $authUnset,
                'auth_set' => $authSet,
                'prepended_first' => $prepended,
                'cand_client' => $candClient,
                'cand_req_factory' => $candReq,
                'cand_unknown' => $candUnk,
                'factory_created' => $factoryT instanceof HttpTransporterInterface,
            ];
        }
    }
    return $results;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$runners = [
    'WordPress\\AiClient\\Builders\\PromptBuilder::generateResult' => [
        'wp-includes/php-ai-client/src/Builders/PromptBuilder.php',
        'wprs_ai_run_prompt_builder',
    ],
    'WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached' => [
        'wp-includes/php-ai-client/src/Common/Traits/WithDataCachingTrait.php',
        'wprs_ai_run_caching',
    ],
    'WordPress\\AiClient\\Providers\\AbstractProvider::model' => [
        'wp-includes/php-ai-client/src/Providers/AbstractProvider.php',
        'wprs_ai_run_provider',
    ],
    'WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send' => [
        'wp-includes/php-ai-client/src/Providers/Http/HttpTransporter.php',
        'wprs_ai_run_transporter',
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
