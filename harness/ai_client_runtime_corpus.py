"""Differential vectors for wp-includes/php-ai-client/ batch 1 (13 files, 98 symbols)."""

PROMPT_SRC = 'wp-includes/php-ai-client/src/Builders/PromptBuilder.php'
CACHING_SRC = 'wp-includes/php-ai-client/src/Common/Traits/WithDataCachingTrait.php'
PROVIDER_SRC = 'wp-includes/php-ai-client/src/Providers/AbstractProvider.php'
TRANSPORTER_SRC = 'wp-includes/php-ai-client/src/Providers/Http/HttpTransporter.php'

PROGRAMS = {
    'WordPress\\AiClient\\Builders\\PromptBuilder::generateResult': [
        {
            'providers': [
                {
                    'id': 'prov-a',
                    'models': [
                        {
                            'id': 'text-1',
                            'capabilities': ['text_generation'],
                            'interfaces': ['TextGenerationModelInterface'],
                        },
                        {
                            'id': 'omni-1',
                            'capabilities': [
                                'text_generation',
                                'image_generation',
                                'text_to_speech_conversion',
                                'speech_generation',
                                'video_generation',
                            ],
                            'interfaces': [
                                'TextGenerationModelInterface',
                                'ImageGenerationModelInterface',
                                'TextToSpeechConversionModelInterface',
                                'SpeechGenerationModelInterface',
                                'VideoGenerationModelInterface',
                            ],
                        },
                    ],
                },
                {
                    'id': 'prov-b',
                    'models': [
                        {
                            'id': 'text-1',
                            'capabilities': ['text_generation'],
                            'interfaces': ['TextGenerationModelInterface'],
                        },
                        {
                            'id': 'text-2',
                            'capabilities': ['text_generation'],
                            'interfaces': ['TextGenerationModelInterface'],
                        },
                    ],
                },
            ],
            'steps': [
                {'op': 'support_matrix', 'prompt': 'hi'},
                {
                    'op': 'support_matrix',
                    'prompt': 'hi',
                    'explicit_model': {
                        'id': 'only-img',
                        'capabilities': ['image_generation'],
                        'interfaces': ['ImageGenerationModelInterface'],
                    },
                },
                {
                    'op': 'generate_text',
                    'prompt': 'hello world',
                    'prefs': [['prov-b', 'text-1']],
                    'request_options': {'timeout': 15.0, 'connect_timeout': 4.0, 'max_redirects': 3},
                },
                {'op': 'generate_texts', 'prompt': 'multi', 'count': 2, 'provider': 'prov-b', 'prefs': ['text-2']},
                {'op': 'generate_image', 'prompt': 'draw cat'},
                {'op': 'generate_images', 'prompt': 'draw dogs', 'count': 2},
                {'op': 'convert_tts', 'prompt': 'say hi'},
                {'op': 'convert_tts_many', 'prompt': 'say two', 'count': 2},
                {'op': 'generate_speech', 'prompt': 'speak'},
                {'op': 'generate_speeches', 'prompt': 'speeches', 'count': 2},
                {'op': 'generate_video', 'prompt': 'clip'},
                {'op': 'generate_videos', 'prompt': 'clips', 'count': 2},
                {
                    'op': 'generate_result_inferred',
                    'prompt': 'auto',
                    'explicit_model': {
                        'id': 'explicit-img',
                        'capabilities': ['image_generation'],
                        'interfaces': ['ImageGenerationModelInterface'],
                    },
                },
                {
                    'op': 'generate_result_cap',
                    'prompt': 'bad-iface',
                    'capability': 'text_generation',
                    'explicit_model': {
                        'id': 'no-text',
                        'capabilities': ['text_generation'],
                        'interfaces': ['ImageGenerationModelInterface'],
                    },
                },
                {'op': 'generate_result_cap', 'prompt': 'no-music', 'capability': 'music_generation'},
                {'op': 'generate_result_cap', 'prompt': 'no-music-prov', 'capability': 'music_generation', 'provider': 'prov-a'},
            ],
        },
    ],
    'WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached': [
        {
            'steps': [
                {'base_key': 'local_test', 'use_psr_cache': False},
                {'base_key': 'psr_test', 'use_psr_cache': True},
            ],
        },
    ],
    'WordPress\\AiClient\\Providers\\AbstractProvider::model': [
        {
            'steps': [
                {'dir_class': 'WprsAiTestModelMetadataDirectory'},
            ],
        },
    ],
    'WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send': [
        {
            'steps': [
                {
                    'op': 'send',
                    'client_kind': 'standard',
                    'method': 'POST',
                    'uri': 'https://api.example.test/v1/chat',
                    'body': '{"hi":1}',
                    'resp_status': 200,
                    'resp_body': '{"ok":true}',
                },
                {
                    'op': 'send',
                    'client_kind': 'standard',
                    'method': 'GET',
                    'uri': 'https://api.example.test/v1/empty',
                    'resp_status': 204,
                    'resp_body': '',
                },
                {
                    'op': 'send',
                    'client_kind': 'with_options',
                    'method': 'POST',
                    'uri': 'https://api.example.test/v1/opts',
                    'body': 'payload',
                    'req_options': {'timeout': 10.0, 'connect_timeout': 2.0, 'max_redirects': 1},
                    'param_options': {'timeout': 25.0, 'max_redirects': 5},
                    'resp_status': 200,
                    'resp_body': 'done',
                },
                {
                    'op': 'send',
                    'client_kind': 'guzzle',
                    'method': 'POST',
                    'uri': 'https://api.example.test/v1/guzzle',
                    'body': 'gz',
                    'req_options': {'timeout': 8.0, 'connect_timeout': 1.5, 'max_redirects': 0},
                    'resp_status': 201,
                    'resp_body': 'created',
                },
                {
                    'op': 'send',
                    'client_kind': 'guzzle',
                    'method': 'POST',
                    'uri': 'https://api.example.test/v1/guzzle2',
                    'param_options': {'timeout': 9.0, 'max_redirects': 4},
                    'resp_status': 200,
                    'resp_body': 'ok2',
                },
                {
                    'op': 'send',
                    'client_kind': 'network_err',
                    'method': 'GET',
                    'uri': 'https://api.example.test/v1/neterr',
                },
                {
                    'op': 'send',
                    'client_kind': 'client_err',
                    'method': 'GET',
                    'uri': 'https://api.example.test/v1/clierr',
                },
                {'op': 'traits_and_discovery'},
            ],
        },
    ],
}

GOLDEN_SCRIPT = 'harness/php/ai-client-runtime-golden.php'

GOLDENS = {
    'WordPress\\AiClient\\Builders\\PromptBuilder::generateResult': (
        PROMPT_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Builders\\PromptBuilder::generateResult']),
    ),
    'WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached': (
        CACHING_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Common\\Traits\\WithDataCachingTrait::cached']),
    ),
    'WordPress\\AiClient\\Providers\\AbstractProvider::model': (
        PROVIDER_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Providers\\AbstractProvider::model']),
    ),
    'WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send': (
        TRANSPORTER_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Providers\\Http\\HttpTransporter::send']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
