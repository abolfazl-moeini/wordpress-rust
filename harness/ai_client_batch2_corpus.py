"""Differential vectors for wp-includes/php-ai-client/ batch 2 (18 files, 89 concrete symbols)."""

TEXT_SRC = 'wp-includes/php-ai-client/src/Providers/OpenAiCompatibleImplementation/AbstractOpenAiCompatibleTextGenerationModel.php'
IMAGE_SRC = 'wp-includes/php-ai-client/src/Providers/OpenAiCompatibleImplementation/AbstractOpenAiCompatibleImageGenerationModel.php'
DISCOVERY_SRC = 'wp-includes/php-ai-client/third-party/Http/Discovery/ClassDiscovery.php'
HTTPLUG_SRC = 'wp-includes/php-ai-client/third-party/Nyholm/Psr7/Factory/HttplugFactory.php'

PROGRAMS = {
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult': [
        {
            'steps': [
                # Full rich request + rich response (thought, content, tool_call, usage, additional)
                {
                    'op': 'generate',
                    'model_id': 'gpt-demo',
                    'provider_name': 'DemoOpenAI',
                    'config': {
                        'systemInstruction': 'Be concise.',
                        'outputModalities': ['text', 'audio'],
                        'candidateCount': 2,
                        'maxTokens': 100,
                        'temperature': 0.5,
                        'topP': 0.9,
                        'stopSequences': ['END'],
                        'presencePenalty': 0.1,
                        'frequencyPenalty': 0.2,
                        'logprobs': True,
                        'topLogprobs': 3,
                        'functionDeclarations': [
                            {'name': 'lookup', 'description': 'Look up', 'parameters': {'type': 'object'}},
                        ],
                        'outputMimeType': 'application/json',
                        'outputSchema': {'type': 'object', 'properties': {'ok': {'type': 'boolean'}}},
                        'customOptions': {'seed': 7},
                    },
                    'prompt': [
                        {
                            'role': 'user',
                            'parts': [
                                {'type': 'text', 'text': 'hello'},
                                {'type': 'text', 'channel': 'thought', 'text': 'hidden thought'},
                                {'type': 'file', 'is_remote': True, 'mime': 'image/png', 'url': 'https://example.test/a.png'},
                                {'type': 'file', 'is_remote': False, 'mime': 'image/jpeg', 'b64': 'aGVsbG8='},
                                {'type': 'file', 'is_remote': False, 'mime': 'audio/mpeg', 'b64': 'bXAz'},
                            ],
                        },
                        {
                            'role': 'model',
                            'parts': [
                                {'type': 'text', 'text': 'calling tool'},
                                {'type': 'function_call', 'id': 'call_1', 'name': 'lookup', 'args': {'q': 'rust'}},
                                {'type': 'function_call', 'id': 'call_2', 'name': 'ping', 'args': None},
                            ],
                        },
                        {
                            'role': 'user',
                            'parts': [
                                {'type': 'function_response', 'id': 'call_1', 'name': 'lookup', 'response': {'hits': 3}},
                            ],
                        },
                    ],
                    'resp_status': 200,
                    'resp_data': {
                        'id': 'chatcmpl-1',
                        'object': 'chat.completion',
                        'choices': [
                            {
                                'message': {
                                    'role': 'assistant',
                                    'reasoning_content': 'thinking...',
                                    'content': 'Done!',
                                    'tool_calls': [
                                        {
                                            'type': 'function',
                                            'id': 'tc_1',
                                            'function': {'name': 'lookup', 'arguments': '{"q":"wp"}'},
                                        },
                                    ],
                                },
                                'finish_reason': 'tool_calls',
                            },
                            {
                                'message': {'role': 'assistant', 'content': 'Alt'},
                                'finish_reason': 'length',
                            },
                        ],
                        'usage': {'prompt_tokens': 10, 'completion_tokens': 20, 'total_tokens': 30},
                    },
                },
                # json_object response format + stop & content_filter finish reasons
                {
                    'op': 'generate',
                    'model_id': 'gpt-demo',
                    'provider_name': 'DemoOpenAI',
                    'config': {'outputMimeType': 'application/json'},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'hi'}]}],
                    'resp_status': 200,
                    'resp_data': {
                        'choices': [
                            {'message': {'role': 'assistant', 'content': '{}'}, 'finish_reason': 'stop'},
                            {'message': {'role': 'assistant', 'content': ''}, 'finish_reason': 'content_filter'},
                        ],
                    },
                },
                # Error cases: custom option conflict, missing text modality, unsupported remote/inline mime, multi-part fn response
                {
                    'op': 'generate',
                    'config': {'customOptions': {'model': 'conflict'}},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                },
                {
                    'op': 'generate',
                    'config': {'outputModalities': ['image']},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'file', 'is_remote': True, 'mime': 'application/pdf', 'url': 'https://example.test/a.pdf'}]}],
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'file', 'is_remote': False, 'mime': 'application/pdf', 'b64': 'cGRm'}]}],
                },
                {
                    'op': 'generate',
                    'prompt': [
                        {
                            'role': 'user',
                            'parts': [
                                {'type': 'text', 'text': 'hi'},
                                {'type': 'function_response', 'id': 'c1', 'name': 'f', 'response': {}},
                            ],
                        },
                    ],
                },
                # HTTP errors: 401 ClientException, 503 ServerException, 302 RedirectException
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 401,
                    'resp_data': {'error': {'message': 'Invalid API key'}},
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 503,
                    'resp_data': {'error': 'Service down'},
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 302,
                    'resp_headers': {'Location': ['https://example.test/new']},
                    'resp_data': {},
                },
                # Malformed responses: missing choices, invalid finish_reason, invalid tool call
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 200,
                    'resp_data': {'id': 'no-choices'},
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 200,
                    'resp_data': {'choices': [{'message': {'role': 'assistant', 'content': 'a'}, 'finish_reason': 'bogus'}]},
                },
                {
                    'op': 'generate',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 200,
                    'resp_data': {
                        'choices': [{
                            'message': {'role': 'assistant', 'tool_calls': [{'type': 'code_interpreter'}]},
                            'finish_reason': 'stop',
                        }],
                    },
                },
                {'op': 'modalities_err', 'modalities': ['text', 'video']},
            ],
        },
    ],
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult': [
        {
            'steps': [
                # Remote URL image + aspect ratio + usage + additional data
                {
                    'op': 'generate_image',
                    'config': {
                        'candidateCount': 2,
                        'outputFileType': 'remote',
                        'outputMimeType': 'image/jpeg',
                        'outputMediaAspectRatio': '3:2',
                        'customOptions': {'quality': 'hd'},
                    },
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'a cat'}]}],
                    'resp_status': 200,
                    'resp_data': {
                        'id': 'img-1',
                        'created': 12345,
                        'data': [
                            {'url': 'https://example.test/cat1.jpg'},
                            {'b64_json': 'aW1nMg=='},
                        ],
                        'usage': {'input_tokens': 5, 'output_tokens': 10, 'total_tokens': 15},
                    },
                },
                # Default b64_json + landscape/portrait/square orientation
                {
                    'op': 'generate_image',
                    'config': {'outputMediaOrientation': 'landscape'},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'mountain'}]}],
                    'resp_status': 200,
                    'resp_data': {'data': [{'b64_json': 'aW1nMQ=='}]},
                },
                {
                    'op': 'generate_image',
                    'config': {'outputMediaOrientation': 'portrait'},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'tower'}]}],
                    'resp_status': 200,
                    'resp_data': {'data': [{'b64_json': 'aW1nMQ=='}]},
                },
                # Error cases: unsupported aspect ratio, multi-message prompt, missing data, invalid choice
                {
                    'op': 'generate_image',
                    'config': {'outputMediaAspectRatio': '16:9'},
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                },
                {
                    'op': 'generate_image',
                    'prompt': [
                        {'role': 'user', 'parts': [{'type': 'text', 'text': 'a'}]},
                        {'role': 'user', 'parts': [{'type': 'text', 'text': 'b'}]},
                    ],
                },
                {
                    'op': 'generate_image',
                    'prompt': [{'role': 'model', 'parts': [{'type': 'text', 'text': 'a'}]}],
                },
                {
                    'op': 'generate_image',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 200,
                    'resp_data': {'id': 'empty'},
                },
                {
                    'op': 'generate_image',
                    'prompt': [{'role': 'user', 'parts': [{'type': 'text', 'text': 'x'}]}],
                    'resp_status': 200,
                    'resp_data': {'data': [{'other': 'nope'}]},
                },
                # AbstractOpenAiCompatibleModelMetadataDirectory
                {
                    'op': 'list_models',
                    'resp_status': 200,
                    'resp_data': {'data': [{'id': 'gpt-4o'}, {'id': 'dall-e-3'}]},
                },
                {
                    'op': 'list_models',
                    'resp_status': 500,
                    'resp_data': {'message': 'Backend exploded'},
                },
            ],
        },
    ],
    'WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies': [
        {
            'steps': [
                {'op': 'strategies_and_conditions'},
                {'op': 'psr17_and_psr18_not_found'},
                {'op': 'common_strategies'},
            ],
        },
    ],
    'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest': [
        {
            'steps': [
                {
                    'method': 'POST',
                    'uri': 'https://example.test/api',
                    'body': '{"x":1}',
                    'version': '1.1',
                    'status': 201,
                    'reason': 'Custom Created',
                    'resp_body': '{"ok":true}',
                    'stream_body': 'hello stream',
                },
                {
                    'method': 'GET',
                    'uri': 'https://example.test/empty',
                    'body': None,
                    'version': '1.0',
                    'status': 204,
                    'reason': None,
                    'resp_body': None,
                    'stream_body': None,
                },
            ],
        },
    ],
}

GOLDEN_SCRIPT = 'harness/php/ai-client-batch2-golden.php'

GOLDENS = {
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult': (
        TEXT_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleTextGenerationModel::generateTextResult']),
    ),
    'WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult': (
        IMAGE_SRC,
        len(PROGRAMS['WordPress\\AiClient\\Providers\\OpenAiCompatibleImplementation\\AbstractOpenAiCompatibleImageGenerationModel::generateImageResult']),
    ),
    'WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies': (
        DISCOVERY_SRC,
        len(PROGRAMS['WordPress\\AiClientDependencies\\Http\\Discovery\\ClassDiscovery::setStrategies']),
    ),
    'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest': (
        HTTPLUG_SRC,
        len(PROGRAMS['WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\HttplugFactory::createRequest']),
    ),
}


def programs_for(function):
    return PROGRAMS[function]
