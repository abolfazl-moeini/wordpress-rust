//! Differential dispatch for the php-ai-client DTO classes beyond `Providers\Http`
//! (called from `requests_vectors::ai_http_program`).
use wprs_http_client::ai_client::files::File;
use wprs_http_client::ai_client::messages::{Candidate, Message, MessagePart};
use wprs_http_client::ai_client::model_config::ModelConfig;
use wprs_http_client::ai_client::prompt_builder::{
    DISPATCHER_CLASS, PromptBuilder, REGISTRY_CLASS,
};
use wprs_http_client::ai_client::provider_registry::{
    AiClient, ProviderRegistry, new_capable_model, new_dummy_availability, new_dummy_cache,
    new_dummy_transporter, reset_ai_client,
};
use wprs_http_client::ai_client::providers::{
    ModelMetadata, ProviderMetadata, ProviderModelsMetadata, RequiredOption, SupportedOption,
    TokenUsage,
};
use wprs_http_client::ai_client::requirements::{
    AfterGenerateResultEvent, BeforeGenerateResultEvent, MessageBuilder, ModelRequirements,
    new_dummy_model,
};
use wprs_http_client::ai_client::results::{GenerativeAiOperation, GenerativeAiResult};
use wprs_http_client::ai_client::tools::{
    FunctionCall, FunctionDeclaration, FunctionResponse, WebSearch,
};
use wprs_http_client::requests::Thrown;
use wprs_http_client::simplepie::cache::{
    BASE_DATA_CACHE_CLASS, BaseDataCache, CACHE_CLASS, CACHE_FILE_CLASS,
    CALLABLE_NAME_FILTER_CLASS, CacheFile, CallableNameFilter, DummyPsr16, PSR16_CLASS, Psr16Cache,
    cache_get_handler, cache_parse_url, cache_register, make_cache_instance, prep_dir,
    reset_cache_handlers, set_file_mtime,
};
use wprs_http_client::simplepie::date::{
    CLASS as SP_DATE_CLASS, ParseDate, reset_singleton as reset_date_singleton,
};
use wprs_http_client::simplepie::decode_entities::{
    CLASS as SP_DECODE_ENTITIES_CLASS, DecodeHtmlEntities,
};
use wprs_http_client::simplepie::file::{CLASS as SP_FILE_CLASS, File as SpFile};
use wprs_http_client::simplepie::http_client::{
    DummyHttpClient, FILE_CLIENT_CLASS, FileClient, PSR18_CLIENT_CLASS, Psr18Client,
    make_dummy_req_factory, make_dummy_uri_factory,
};
use wprs_http_client::simplepie::http_response::{
    PSR7_CLASS, Psr7Response, RAW_CLASS, RawTextResponse,
};
use wprs_http_client::simplepie::item::{ITEM_CLASS, Item as SpItem, new_dummy_feed};
use wprs_http_client::simplepie::misc as sp_misc;
use wprs_http_client::simplepie::parser::{PARSER_CLASS, Parser as SpParser};
use wprs_http_client::simplepie::registry::{CLASS as SP_REGISTRY_CLASS, Registry as SpRegistry};
use wprs_http_client::simplepie::sanitize::{CLASS as SP_SANITIZE_CLASS, Sanitize as SpSanitize};
use wprs_http_client::simplepie::source::{SOURCE_CLASS, Source as SpSource, new_dummy_item};
use wprs_php::{PhpArray, Value};

fn undefined(class: &str, method: &str) -> Thrown {
    Thrown {
        class: "Error",
        message: format!("Call to undefined method {class}::{method}()"),
    }
}

fn plain_object(class: &str) -> Value {
    Value::Object {
        class: class.to_owned(),
        properties: PhpArray::new(),
    }
}

fn arr(a: PhpArray) -> Value {
    Value::Array(a)
}

/// `clone $obj` for a class this module owns; `None` when it is not one.
pub fn clone_object(obj: &Value) -> Option<Result<Value, Thrown>> {
    let Value::Object { class, .. } = obj else {
        return None;
    };
    Some(match class.as_str() {
        ModelMetadata::CLASS => match ModelMetadata::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        ProviderModelsMetadata::CLASS => match ProviderModelsMetadata::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        Message::CLASS | Message::MODEL_CLASS | Message::USER_CLASS => {
            match Message::from_value(obj) {
                Some(o) => o.clone_php().map(|c| c.to_value()),
                None => Ok(obj.clone()),
            }
        }
        Candidate::CLASS => match Candidate::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        GenerativeAiResult::CLASS => match GenerativeAiResult::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        GenerativeAiOperation::CLASS => match GenerativeAiOperation::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        MessageBuilder::CLASS => match MessageBuilder::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        PromptBuilder::CLASS => match PromptBuilder::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        BeforeGenerateResultEvent::CLASS => match BeforeGenerateResultEvent::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        AfterGenerateResultEvent::CLASS => match AfterGenerateResultEvent::from_value(obj) {
            Some(o) => o.clone_php().map(|c| c.to_value()),
            None => Ok(obj.clone()),
        },
        _ => return None,
    })
}

/// `new Class( ...$args )` for a class this module owns; `None` when it is not one.
pub fn new_object(class: &str, args: &[Value]) -> Option<Result<Value, Thrown>> {
    Some(match class {
        "RequiredOption" => RequiredOption::new(args).map(|o| o.to_value()),
        "SupportedOption" => SupportedOption::new(args).map(|o| o.to_value()),
        "ModelMetadata" => ModelMetadata::new(args, false).map(|o| o.to_value()),
        "ProviderMetadata" => ProviderMetadata::new(args, false).map(|o| o.to_value()),
        "ProviderModelsMetadata" => ProviderModelsMetadata::new(args).map(|o| o.to_value()),
        "TokenUsage" => TokenUsage::new(args, false).map(|o| o.to_value()),
        "File" => File::new(args, false).map(|o| o.to_value()),
        "FunctionCall" => FunctionCall::new(args, false).map(|o| o.to_value()),
        "FunctionResponse" => FunctionResponse::new(args, false).map(|o| o.to_value()),
        "MessagePart" => MessagePart::new(args, false).map(|o| o.to_value()),
        "Message" => Message::new(args).map(|o| o.to_value()),
        "ModelMessage" => Message::new_model(args).map(|o| o.to_value()),
        "UserMessage" => Message::new_user(args).map(|o| o.to_value()),
        "Candidate" => Candidate::new(args).map(|o| o.to_value()),
        "GenerativeAiResult" => GenerativeAiResult::new(args, false).map(|o| o.to_value()),
        "GenerativeAiOperation" => GenerativeAiOperation::new(args, false).map(|o| o.to_value()),
        "ModelConfig" => Ok(ModelConfig::default().to_value()),
        "ModelRequirements" => ModelRequirements::new(args).map(|o| o.to_value()),
        "MessageBuilder" => MessageBuilder::new(args).map(|o| o.to_value()),
        "BeforeGenerateResultEvent" => BeforeGenerateResultEvent::new(args).map(|o| o.to_value()),
        "AfterGenerateResultEvent" => AfterGenerateResultEvent::new(args).map(|o| o.to_value()),
        "DummyModel" => new_dummy_model(args),
        "FunctionDeclaration" => FunctionDeclaration::new(args, false).map(|o| o.to_value()),
        "WebSearch" => WebSearch::new(args).map(|o| o.to_value()),
        "SpRegistry" => Ok(SpRegistry::default().to_value()),
        "SpSanitize" => Ok(SpSanitize::new().to_value()),
        "SpCache" => Err(Thrown {
            class: "Error",
            message: format!("Call to private {CACHE_CLASS}::__construct() from global scope"),
        }),
        "SpCacheFile" => CacheFile::new(args, false).map(|o| o.to_value()),
        "SpCallableNameFilter" => CallableNameFilter::new(args).map(|o| o.to_value()),
        "SpBaseDataCache" => BaseDataCache::new(args).map(|o| o.to_value()),
        "SpPsr16" => Psr16Cache::new(args).map(|o| o.to_value()),
        "DummyPsr16" => DummyPsr16::new(args).map(|o| o.to_value()),
        "SpDate" => Ok(ParseDate::new().to_value()),
        "SpDecodeEntities" => DecodeHtmlEntities::new(args).map(|o| o.to_value()),
        "SpFileClient" => FileClient::new(args).map(|o| o.to_value()),
        "SpPsr18Client" => Psr18Client::new(args).map(|o| o.to_value()),
        "DummyHttpClient" => DummyHttpClient::new(args).map(|o| o.to_value()),
        "DummyReqFactory" => Ok(make_dummy_req_factory()),
        "DummyUriFactory" => Ok(make_dummy_uri_factory()),
        "SpFile" => SpFile::new(args).map(|o| o.to_value()),
        "SpSource" => SpSource::new(args).map(|o| o.to_value()),
        "SpItem" => SpItem::new(args).map(|o| o.to_value()),
        "DummySpFeed" => Ok(new_dummy_feed(args)),
        "SpParser" => Ok(SpParser::new().to_value()),
        "DummySpItem" => Ok(new_dummy_item(args)),
        "RawTextResponse" => RawTextResponse::new(args).map(|o| o.to_value()),
        "Psr7Response" => Psr7Response::new(args).map(|o| o.to_value()),
        "ProviderRegistry" => Ok(ProviderRegistry::new().to_value()),
        "DummyDispatcher" => Ok(plain_object(DISPATCHER_CLASS)),
        "DummyTransporter" => Ok(new_dummy_transporter()),
        "DummyAvailability" => Ok(new_dummy_availability(args)),
        "DummyAiCache" => Ok(new_dummy_cache()),
        "CapableModel" => Ok(new_capable_model(args)),
        "PromptBuilder" => PromptBuilder::new(args).map(|o| o.to_value()),
        _ => return None,
    })
}

/// An instance call; `None` when the object's class is not one of ours.
pub fn call_object(
    obj: &mut Value,
    class: &str,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, Thrown>> {
    let bad = || undefined(class, method);
    Some(match class {
        RequiredOption::CLASS => {
            let o = RequiredOption::from_value(obj)?;
            match method {
                "getName" => Ok(o.get_name()),
                "getValue" => Ok(o.get_value()),
                "toArray" => Ok(arr(o.to_array())),
                _ => Err(bad()),
            }
        }
        SupportedOption::CLASS => {
            let o = SupportedOption::from_value(obj)?;
            match method {
                "getName" => Ok(o.get_name()),
                "isSupportedValue" => o.is_supported_value_method(args).map(Value::Bool),
                "getSupportedValues" => Ok(o.get_supported_values()),
                "toArray" => Ok(arr(o.to_array())),
                _ => Err(bad()),
            }
        }
        ModelMetadata::CLASS => {
            let o = ModelMetadata::from_value(obj)?;
            match method {
                "getId" => Ok(Value::String(o.get_id())),
                "getName" => Ok(Value::String(o.get_name())),
                "getSupportedCapabilities" => Ok(o.get_supported_capabilities()),
                "getSupportedOptions" => Ok(o.get_supported_options()),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        ProviderMetadata::CLASS => {
            let o = ProviderMetadata::from_value(obj)?;
            match method {
                "getId" => Ok(Value::String(o.get_id())),
                "getName" => Ok(Value::String(o.get_name())),
                "getDescription" => Ok(o.get_description()),
                "getType" => Ok(o.get_type()),
                "getCredentialsUrl" => Ok(o.get_credentials_url()),
                "getAuthenticationMethod" => Ok(o.get_authentication_method()),
                "getLogoPath" => Ok(o.get_logo_path()),
                "toArray" => Ok(arr(o.to_array())),
                _ => Err(bad()),
            }
        }
        ProviderModelsMetadata::CLASS => {
            let o = ProviderModelsMetadata::from_value(obj)?;
            match method {
                "getProvider" => Ok(o.get_provider()),
                "getModels" => Ok(o.get_models()),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        TokenUsage::CLASS => {
            let o = TokenUsage::from_value(obj)?;
            match method {
                "getPromptTokens" => Ok(Value::Int(o.get_prompt_tokens())),
                "getCompletionTokens" => Ok(Value::Int(o.get_completion_tokens())),
                "getTotalTokens" => Ok(Value::Int(o.get_total_tokens())),
                "getThoughtTokens" => Ok(o.get_thought_tokens()),
                "toArray" => Ok(arr(o.to_array())),
                _ => Err(bad()),
            }
        }
        MessagePart::CLASS => {
            let o = MessagePart::from_value(obj)?;
            match method {
                "getChannel" => Ok(o.get_channel()),
                "getType" => Ok(o.get_type()),
                "getThoughtSignature" => Ok(o.get_thought_signature()),
                "getText" => Ok(o.get_text()),
                "getFile" => Ok(o.get_file()),
                "getFunctionCall" => Ok(o.get_function_call()),
                "getFunctionResponse" => Ok(o.get_function_response()),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        Message::CLASS | Message::MODEL_CLASS | Message::USER_CLASS => {
            let o = Message::from_value(obj)?;
            match method {
                "getRole" => Ok(o.get_role()),
                "getParts" => Ok(o.get_parts()),
                "withPart" => o.with_part(args).map(|m| m.to_value()),
                "validateParts" => o.validate_parts().map(|()| Value::Null),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        Candidate::CLASS => {
            let o = Candidate::from_value(obj)?;
            match method {
                "getMessage" => Ok(o.get_message()),
                "getFinishReason" => Ok(o.get_finish_reason()),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        GenerativeAiResult::CLASS => {
            let o = GenerativeAiResult::from_value(obj)?;
            match method {
                "getId" => Ok(Value::String(o.get_id())),
                "getCandidates" => Ok(o.get_candidates()),
                "getTokenUsage" => Ok(o.get_token_usage()),
                "getProviderMetadata" => Ok(o.get_provider_metadata()),
                "getModelMetadata" => Ok(o.get_model_metadata()),
                "getAdditionalData" => Ok(o.get_additional_data()),
                "getCandidateCount" => Ok(Value::Int(o.get_candidate_count())),
                "hasMultipleCandidates" => Ok(Value::Bool(o.has_multiple_candidates())),
                "toText" => o.to_text().map(Value::String),
                "toFile" => o.to_file().map(|f| f.to_value()),
                "toImageFile" => o.to_image_file().map(|f| f.to_value()),
                "toAudioFile" => o.to_audio_file().map(|f| f.to_value()),
                "toVideoFile" => o.to_video_file().map(|f| f.to_value()),
                "toMessage" => o.to_message().map(|m| m.to_value()),
                "toTexts" => o.to_texts().map(arr),
                "toFiles" => o.to_files().map(arr),
                "toImageFiles" => o.to_image_files().map(arr),
                "toAudioFiles" => o.to_audio_files().map(arr),
                "toVideoFiles" => o.to_video_files().map(arr),
                "toMessages" => o.to_messages().map(arr),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        GenerativeAiOperation::CLASS => {
            let o = GenerativeAiOperation::from_value(obj)?;
            match method {
                "getId" => Ok(Value::String(o.get_id())),
                "getState" => Ok(o.get_state()),
                "getResult" => Ok(o.get_result()),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        ModelRequirements::CLASS => {
            let o = ModelRequirements::from_value(obj)?;
            match method {
                "getRequiredCapabilities" => Ok(o.get_required_capabilities()),
                "getRequiredOptions" => Ok(o.get_required_options()),
                "areMetBy" => o.are_met_by(args).map(Value::Bool),
                "toArray" => o.to_array().map(arr),
                _ => Err(bad()),
            }
        }
        MessageBuilder::CLASS => {
            let mut o = MessageBuilder::from_value(obj)?;
            let res = match method {
                "usingRole" => o.using_role(args).map(|()| o.to_value()),
                "usingUserRole" => {
                    o.using_user_role();
                    Ok(o.to_value())
                }
                "usingModelRole" => {
                    o.using_model_role();
                    Ok(o.to_value())
                }
                "withText" => o.with_text(args, false).map(|()| o.to_value()),
                "withFile" => o.with_file(args, false).map(|()| o.to_value()),
                "withFunctionCall" => o.with_function_call(args).map(|()| o.to_value()),
                "withFunctionResponse" => o.with_function_response(args).map(|()| o.to_value()),
                "withMessageParts" => o.with_message_parts(args).map(|()| o.to_value()),
                "get" => o.get().map(|m| m.to_value()),
                _ => Err(bad()),
            };
            if res.is_ok() {
                *obj = o.to_value();
            }
            res
        }
        SP_REGISTRY_CLASS => {
            let mut o = SpRegistry::from_value(obj)?;
            let res = match method {
                "register" => o.register(args).map(Value::Bool),
                "get_class" => o.get_class(args.first().unwrap_or(&Value::Null)),
                "create" => o.create(args),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        SP_SANITIZE_CLASS => {
            let mut o = SpSanitize::from_value(obj)?;
            let res = match method {
                "remove_div" => o.remove_div(args).map(|()| Value::Null),
                "set_image_handler" => o.set_image_handler(args).map(|()| Value::Null),
                "set_registry" => o.set_registry(args).map(|()| Value::Null),
                "pass_cache_data" => o.pass_cache_data(args).map(|()| Value::Null),
                "pass_file_data" => o.pass_file_data(args).map(|()| Value::Null),
                "strip_htmltags" => o.strip_htmltags(args).map(|()| Value::Null),
                "encode_instead_of_strip" => o.encode_instead_of_strip(args).map(|()| Value::Null),
                "rename_attributes" => o.rename_attributes(args).map(|()| Value::Null),
                "strip_attributes" => o.strip_attributes(args).map(|()| Value::Null),
                "add_attributes" => o.add_attributes(args).map(|()| Value::Null),
                "strip_comments" => o.strip_comments(args).map(|()| Value::Null),
                "set_output_encoding" => o.set_output_encoding(args).map(|()| Value::Null),
                "set_url_replacements" => o.set_url_replacements(args).map(|()| Value::Null),
                "set_https_domains" => o.set_https_domains(args).map(|()| Value::Null),
                "is_https_domain" => o.is_https_domain(args).map(Value::Bool),
                "https_url" => o.https_url(args).map(Value::String),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        SP_FILE_CLASS => {
            let mut o = SpFile::from_value(obj)?;
            let res = match method {
                "get_permanent_uri" => Ok(Value::String(o.get_permanent_uri())),
                "get_final_requested_uri" => Ok(Value::String(o.get_final_requested_uri())),
                "get_status_code" => Ok(Value::Int(o.get_status_code())),
                "get_headers" => o.get_headers(),
                "has_header" => o.has_header(args).map(Value::Bool),
                "get_header" => o.get_header(args),
                "with_header" => o.with_header(args).map(|n| n.to_value()),
                "get_header_line" => o.get_header_line(args).map(Value::String),
                "get_body_content" => Ok(Value::String(o.get_body_content())),
                "maybe_update_headers" => o.maybe_update_headers().map(|()| Value::Null),
                "set_headers" => o
                    .set_headers_method(args.first().unwrap_or(&Value::Null))
                    .map(|()| Value::Null),
                "flatten_headers" => {
                    SpFile::flatten_headers_method(args.first().unwrap_or(&Value::Null))
                        .map(Value::Array)
                }
                _ => Err(bad()),
            };
            // maybe_update_headers() and set_headers() change the object even when a later step throws.
            *obj = o.to_value();
            res
        }
        RAW_CLASS => {
            let o = RawTextResponse::from_value(obj)?;
            match method {
                "get_permanent_uri" => Ok(Value::String(o.get_permanent_uri())),
                "get_final_requested_uri" => Ok(Value::String(o.get_final_requested_uri())),
                "get_status_code" => Ok(Value::Int(o.get_status_code())),
                "get_headers" => Ok(o.get_headers()),
                "has_header" => o.has_header(args).map(Value::Bool),
                "get_header" => o.get_header(args),
                "with_header" => o.with_header(args).map(|n| n.to_value()),
                "get_header_line" => o.get_header_line(args).map(Value::String),
                "get_body_content" => Ok(Value::String(o.get_body_content())),
                _ => Err(bad()),
            }
        }
        CACHE_CLASS => match method {
            "create" => cache_get_handler(args, &format!("{CACHE_CLASS}::create")),
            _ => Err(bad()),
        },
        CACHE_FILE_CLASS => {
            let o = CacheFile::from_value(obj)?;
            match method {
                "save" => Ok(Value::Bool(o.save(args.first().unwrap_or(&Value::Null)))),
                "load" => Ok(o.load()),
                "mtime" => Ok(o.mtime()),
                "touch" => Ok(Value::Bool(o.touch())),
                "unlink" => Ok(Value::Bool(o.unlink())),
                _ => Err(bad()),
            }
        }
        CALLABLE_NAME_FILTER_CLASS => {
            let o = CallableNameFilter::from_value(obj)?;
            match method {
                "filter" => o.filter(args).map(Value::String),
                _ => Err(bad()),
            }
        }
        BASE_DATA_CACHE_CLASS => {
            let o = BaseDataCache::from_value(obj)?;
            match method {
                "get_data" => o.get_data(args),
                "set_data" => o.set_data(args).map(Value::Bool),
                "delete_data" => o.delete_data(args).map(Value::Bool),
                _ => Err(bad()),
            }
        }
        PSR16_CLASS => {
            let mut o = Psr16Cache::from_value(obj)?;
            let res = match method {
                "get_data" => o.get_data(args),
                "set_data" => o.set_data(args).map(Value::Bool),
                "delete_data" => o.delete_data(args).map(Value::Bool),
                _ => Err(bad()),
            };
            if res.is_ok() {
                *obj = o.to_value();
            }
            res
        }
        PSR7_CLASS => {
            let o = Psr7Response::from_value(obj)?;
            match method {
                "get_permanent_uri" => Ok(Value::String(o.get_permanent_uri())),
                "get_final_requested_uri" => Ok(Value::String(o.get_final_requested_uri())),
                "get_status_code" => Ok(Value::Int(o.get_status_code())),
                "get_headers" => Ok(o.get_headers()),
                "has_header" => o.has_header(args).map(Value::Bool),
                "get_header" => o.get_header(args),
                "with_header" => o.with_header(args).map(|n| n.to_value()),
                "get_header_line" => o.get_header_line(args).map(Value::String),
                "get_body_content" => Ok(Value::String(o.get_body_content())),
                _ => Err(bad()),
            }
        }
        PromptBuilder::CLASS => {
            let mut o = PromptBuilder::from_value(obj)?;
            let this = |o: &PromptBuilder| Ok(o.to_value());
            let res = match method {
                "withText" => o.with_text(args).and_then(|()| this(&o)),
                "withFile" => o.with_file(args).and_then(|()| this(&o)),
                "withFunctionResponse" => o.with_function_response(args).and_then(|()| this(&o)),
                "withMessageParts" => o.with_message_parts(args).and_then(|()| this(&o)),
                "withHistory" => o.with_history(args).and_then(|()| this(&o)),
                "usingModel" => o.using_model(args).and_then(|()| this(&o)),
                "usingModelPreference" => o.using_model_preference(args).and_then(|()| this(&o)),
                "usingModelConfig" => o.using_model_config(args).and_then(|()| this(&o)),
                "usingProvider" => o.using_provider(args).and_then(|()| this(&o)),
                "usingSystemInstruction" => {
                    o.using_system_instruction(args).and_then(|()| this(&o))
                }
                "usingMaxTokens" => o.using_max_tokens(args).and_then(|()| this(&o)),
                "usingTemperature" => o.using_temperature(args).and_then(|()| this(&o)),
                "usingTopP" => o.using_top_p(args).and_then(|()| this(&o)),
                "usingTopK" => o.using_top_k(args).and_then(|()| this(&o)),
                "usingStopSequences" => o.using_stop_sequences(args).and_then(|()| this(&o)),
                "usingCandidateCount" => o.using_candidate_count(args).and_then(|()| this(&o)),
                "usingFunctionDeclarations" => {
                    o.using_function_declarations(args).and_then(|()| this(&o))
                }
                "usingPresencePenalty" => o.using_presence_penalty(args).and_then(|()| this(&o)),
                "usingFrequencyPenalty" => o.using_frequency_penalty(args).and_then(|()| this(&o)),
                "usingWebSearch" => o.using_web_search(args).and_then(|()| this(&o)),
                "usingRequestOptions" => o.using_request_options(args).and_then(|()| this(&o)),
                "usingTopLogprobs" => o.using_top_logprobs(args).and_then(|()| this(&o)),
                "asOutputMimeType" => o.as_output_mime_type(args).and_then(|()| this(&o)),
                "asOutputSchema" => o.as_output_schema(args).and_then(|()| this(&o)),
                "asOutputModalities" => o.as_output_modalities(args).and_then(|()| this(&o)),
                "asOutputFileType" => o.as_output_file_type(args).and_then(|()| this(&o)),
                "asOutputMediaOrientation" => {
                    o.as_output_media_orientation(args).and_then(|()| this(&o))
                }
                "asOutputMediaAspectRatio" => {
                    o.as_output_media_aspect_ratio(args).and_then(|()| this(&o))
                }
                "asOutputSpeechVoice" => o.as_output_speech_voice(args).and_then(|()| this(&o)),
                "asJsonResponse" => o.as_json_response(args).and_then(|()| this(&o)),
                "appendPartToMessages" => o
                    .append_part_to_messages(args.first().unwrap_or(&Value::Null))
                    .map(|()| Value::Null),
                "inferCapabilityFromOutputModalities" => {
                    o.infer_capability_from_output_modalities()
                }
                "normalizePreferenceIdentifier" => {
                    PromptBuilder::normalize_method(args).map(Value::String)
                }
                "createProviderModelPreferenceKey" => {
                    PromptBuilder::create_provider_model_preference_key(args).map(Value::String)
                }
                "createModelPreferenceKey" => {
                    PromptBuilder::create_model_preference_key(args).map(Value::String)
                }
                "parseMessage" => PromptBuilder::parse_message_method(args).map(|m| m.to_value()),
                "validateMessages" => o.validate_messages().map(|()| Value::Null),
                "isMessagesList" => Ok(Value::Bool(PromptBuilder::is_messages_list(
                    args.first().unwrap_or(&Value::Null),
                ))),
                "includeOutputModalities" => {
                    o.include_output_modalities(args).map(|()| Value::Null)
                }
                _ => Err(bad()),
            };
            // PHP keeps assignments made before a throw.
            *obj = o.to_value();
            res
        }
        BeforeGenerateResultEvent::CLASS => {
            let o = BeforeGenerateResultEvent::from_value(obj)?;
            match method {
                "getMessages" => Ok(o.get_messages()),
                "getModel" => Ok(o.get_model()),
                "getCapability" => Ok(o.get_capability()),
                _ => Err(bad()),
            }
        }
        AfterGenerateResultEvent::CLASS => {
            let o = AfterGenerateResultEvent::from_value(obj)?;
            match method {
                "getMessages" => Ok(o.get_messages()),
                "getModel" => Ok(o.get_model()),
                "getCapability" => Ok(o.get_capability()),
                "getResult" => Ok(o.get_result()),
                _ => Err(bad()),
            }
        }
        SP_DATE_CLASS => {
            let mut o = ParseDate::from_value(obj)?;
            let res = match method {
                "parse" => o.parse(args),
                "add_callback" => o.add_callback(args).map(|()| Value::Null),
                "date_w3cdtf" => o.date_w3cdtf(args),
                "remove_rfc2822_comments" => o.remove_rfc2822_comments(args).map(Value::String),
                "date_rfc2822" => o.date_rfc2822(args),
                "date_rfc850" => o.date_rfc850(args),
                "date_asctime" => o.date_asctime(args),
                "date_strtotime" => o.date_strtotime(args),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        SP_DECODE_ENTITIES_CLASS => {
            let mut o = DecodeHtmlEntities::from_value(obj)?;
            let res = match method {
                "parse" => Ok(Value::String(o.parse())),
                "consume" => Ok(o.consume()),
                "consume_range" => o.consume_range(args),
                "unconsume" => {
                    o.unconsume();
                    Ok(Value::Null)
                }
                "entity" => {
                    o.entity();
                    Ok(Value::Null)
                }
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        FILE_CLIENT_CLASS => {
            let o = FileClient::from_value(obj)?;
            match method {
                "request" => o.request(args),
                _ => Err(bad()),
            }
        }
        PSR18_CLIENT_CLASS => {
            let mut o = Psr18Client::from_value(obj)?;
            let res = match method {
                "getHttpClient" => Ok(o.get_http_client()),
                "getRequestFactory" => Ok(o.get_request_factory()),
                "getUriFactory" => Ok(o.get_uri_factory()),
                "request" => o.request(args),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        REGISTRY_CLASS => {
            let mut o = ProviderRegistry::from_value(obj)?;
            let res = match method {
                "registerProvider" => o.register_provider(args).map(|()| Value::Null),
                "getRegisteredProviderIds" => Ok(arr(o.get_registered_provider_ids())),
                "hasProvider" => o.has_provider(args).map(Value::Bool),
                "getProviderClassName" => o.get_provider_class_name(args).map(Value::String),
                "getProviderId" => o.get_provider_id(args).map(Value::String),
                "isProviderConfigured" => o.is_provider_configured(args).map(Value::Bool),
                "findModelsMetadataForSupport" => o.find_models_metadata_for_support(args).map(arr),
                "findProviderModelsMetadataForSupport" => {
                    o.find_provider_models_metadata_for_support(args).map(arr)
                }
                "getProviderModel" => o.get_provider_model(args),
                "bindModelDependencies" => o.bind_model_dependencies(args).map(|()| Value::Null),
                "setHttpTransporter" => o.set_http_transporter(args).map(|()| Value::Null),
                "getHttpTransporter" => o.get_http_transporter(),
                "setProviderRequestAuthentication" => o
                    .set_provider_request_authentication(args)
                    .map(|()| Value::Null),
                "getProviderRequestAuthentication" => o.get_provider_request_authentication(args),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        SOURCE_CLASS => {
            let mut o = SpSource::from_value(obj)?;
            let res = match method {
                "set_registry" => o.set_registry(args).map(|()| Value::Null),
                "__toString" => Ok(Value::String(o.to_string_value())),
                "get_source_tags" => o.get_source_tags(args),
                "get_base" => o.get_base(args).map(Value::String),
                "sanitize" => o.sanitize(args).map(Value::String),
                "get_item" => Ok(o.get_item()),
                "get_title" => Ok(o.get_title()),
                "get_category" => o.get_category(args),
                "get_categories" => Ok(o.get_categories()),
                "get_author" => o.get_author(args),
                "get_authors" => Ok(o.get_authors()),
                "get_contributor" => o.get_contributor(args),
                "get_contributors" => Ok(o.get_contributors()),
                "get_link" => o.get_link(args),
                "get_permalink" => Ok(o.get_permalink()),
                "get_links" => o.get_links(args),
                "get_description" => Ok(o.get_description()),
                "get_copyright" => Ok(o.get_copyright()),
                "get_language" => Ok(o.get_language()),
                "get_latitude" => Ok(o.get_latitude()),
                "get_longitude" => Ok(o.get_longitude()),
                "get_image_url" => Ok(o.get_image_url()),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        ITEM_CLASS => {
            let mut o = SpItem::from_value(obj)?;
            let res = match method {
                "set_registry" => o.set_registry(args).map(|()| Value::Null),
                "__toString" => Ok(Value::String(o.to_string_value())),
                "get_item_tags" => o.get_item_tags(args),
                "get_base" => o.get_base(args).map(Value::String),
                "sanitize" => o.sanitize(args).map(Value::String),
                "get_feed" => Ok(o.get_feed()),
                "get_id" => o.get_id(args),
                "get_title" => Ok(o.get_title()),
                "get_description" => o.get_description(args),
                "get_content" => o.get_content(args),
                "get_thumbnail" => Ok(o.get_thumbnail()),
                "get_category" => o.get_category(args),
                "get_categories" => Ok(o.get_categories()),
                "get_author" => o.get_author(args),
                "get_authors" => Ok(o.get_authors()),
                "get_contributor" => o.get_contributor(args),
                "get_contributors" => Ok(o.get_contributors()),
                "get_copyright" => Ok(o.get_copyright()),
                "get_date" => o.get_date(args),
                "get_updated_date" => o.get_updated_date(args),
                "get_local_date" => o.get_local_date(args),
                "get_gmdate" => o.get_gmdate(args),
                "get_updated_gmdate" => o.get_updated_gmdate(args),
                "get_permalink" => Ok(o.get_permalink()),
                "get_link" => o.get_link(args),
                "get_links" => o.get_links(args),
                "get_enclosure" => o.get_enclosure(args),
                "get_enclosures" => Ok(o.get_enclosures()),
                "get_latitude" => Ok(o.get_latitude()),
                "get_longitude" => Ok(o.get_longitude()),
                "get_source" => Ok(o.get_source()),
                "set_sanitize" => o.set_sanitize(args).map(|()| Value::Null),
                "get_sanitize" => Ok(o.get_sanitize()),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        PARSER_CLASS => {
            let mut o = SpParser::from_value(obj)?;
            let res = match method {
                "set_registry" => o.set_registry(args).map(|()| Value::Null),
                "parse" => o.parse(args).map(Value::Bool),
                "get_error_code" => Ok(o.get_error_code()),
                "get_error_string" => Ok(o.get_error_string()),
                "get_current_line" => Ok(o.get_current_line()),
                "get_current_column" => Ok(o.get_current_column()),
                "get_current_byte" => Ok(o.get_current_byte()),
                "get_data" => Ok(arr(o.get_data())),
                "tag_open" => o.tag_open(args).map(|()| Value::Null),
                "cdata" => o.cdata(args).map(|()| Value::Null),
                "tag_close" => o.tag_close(args).map(|()| Value::Null),
                "split_ns" => o.split_ns(args).map(arr),
                _ => Err(bad()),
            };
            *obj = o.to_value();
            res
        }
        _ => return None,
    })
}

/// A static call; `None` when the class is not one of ours.
pub fn static_call(class: &str, method: &str, args: &[Value]) -> Option<Result<Value, Thrown>> {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let bad = || undefined(class, method);
    Some(match (class, method) {
        ("RequiredOption", "fromArray") => {
            RequiredOption::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("RequiredOption", "getJsonSchema") => Ok(arr(RequiredOption::get_json_schema())),
        ("RequiredOption", "isArrayShape") => {
            RequiredOption::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("SupportedOption", "fromArray") => {
            SupportedOption::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("SupportedOption", "getJsonSchema") => Ok(arr(SupportedOption::get_json_schema())),
        ("SupportedOption", "isArrayShape") => {
            SupportedOption::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("SupportedOption", "normalizeValue") => Ok(SupportedOption::normalize_value(&arg(0))),
        ("SupportedOption", "normalizeArrayForComparison") => {
            SupportedOption::normalize_array_method(&arg(0)).map(arr)
        }
        ("ModelMetadata", "fromArray") => {
            ModelMetadata::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("ModelMetadata", "getJsonSchema") => Ok(arr(ModelMetadata::get_json_schema())),
        ("ModelMetadata", "isArrayShape") => {
            ModelMetadata::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("ProviderMetadata", "fromArray") => {
            ProviderMetadata::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("ProviderMetadata", "getJsonSchema") => Ok(arr(ProviderMetadata::get_json_schema())),
        ("ProviderMetadata", "isArrayShape") => {
            ProviderMetadata::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("ProviderModelsMetadata", "fromArray") => {
            ProviderModelsMetadata::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("ProviderModelsMetadata", "getJsonSchema") => {
            Ok(arr(ProviderModelsMetadata::get_json_schema()))
        }
        ("ProviderModelsMetadata", "isArrayShape") => {
            ProviderModelsMetadata::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("SpFile", "fromResponse") => SpFile::from_response(&arg(0)).map(|o| o.to_value()),
        ("TokenUsage", "fromArray") => TokenUsage::from_array_value(&arg(0)).map(|o| o.to_value()),
        ("TokenUsage", "getJsonSchema") => Ok(arr(TokenUsage::get_json_schema())),
        ("TokenUsage", "isArrayShape") => TokenUsage::is_array_shape(&arg(0)).map(Value::Bool),
        ("MessagePart", "fromArray") => {
            MessagePart::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("MessagePart", "getJsonSchema") => Ok(arr(MessagePart::get_json_schema())),
        ("MessagePart", "isArrayShape") => MessagePart::is_array_shape(&arg(0)).map(Value::Bool),
        ("Message", "fromArray") => {
            Message::from_array_value(Message::CLASS, &arg(0)).map(|o| o.to_value())
        }
        ("ModelMessage", "fromArray") => {
            Message::from_array_value(Message::MODEL_CLASS, &arg(0)).map(|o| o.to_value())
        }
        ("UserMessage", "fromArray") => {
            Message::from_array_value(Message::USER_CLASS, &arg(0)).map(|o| o.to_value())
        }
        ("Message" | "ModelMessage" | "UserMessage", "getJsonSchema") => {
            Ok(arr(Message::get_json_schema()))
        }
        ("Message", "isArrayShape") => {
            Message::is_array_shape(Message::CLASS, &arg(0)).map(Value::Bool)
        }
        ("ModelMessage", "isArrayShape") => {
            Message::is_array_shape(Message::MODEL_CLASS, &arg(0)).map(Value::Bool)
        }
        ("UserMessage", "isArrayShape") => {
            Message::is_array_shape(Message::USER_CLASS, &arg(0)).map(Value::Bool)
        }
        ("Candidate", "fromArray") => Candidate::from_array_value(&arg(0)).map(|o| o.to_value()),
        ("Candidate", "getJsonSchema") => Ok(arr(Candidate::get_json_schema())),
        ("Candidate", "isArrayShape") => Candidate::is_array_shape(&arg(0)).map(Value::Bool),
        ("GenerativeAiResult", "fromArray") => {
            GenerativeAiResult::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("GenerativeAiResult", "getJsonSchema") => Ok(arr(GenerativeAiResult::get_json_schema())),
        ("GenerativeAiResult", "isArrayShape") => {
            GenerativeAiResult::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("GenerativeAiOperation", "fromArray") => {
            GenerativeAiOperation::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("GenerativeAiOperation", "getJsonSchema") => {
            Ok(arr(GenerativeAiOperation::get_json_schema()))
        }
        ("GenerativeAiOperation", "isArrayShape") => {
            GenerativeAiOperation::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("ModelConfig", "fromArray") => ModelConfig::from_array(&arg(0)).map(|o| o.to_value()),
        ("ModelRequirements", "fromArray") => {
            ModelRequirements::from_array_value(&arg(0)).map(|o| o.to_value())
        }
        ("ModelRequirements", "getJsonSchema") => Ok(arr(ModelRequirements::get_json_schema())),
        ("ModelRequirements", "isArrayShape") => {
            ModelRequirements::is_array_shape(&arg(0)).map(Value::Bool)
        }
        ("ModelRequirements", "fromPromptData") => {
            ModelRequirements::from_prompt_data(args).map(|o| o.to_value())
        }
        ("ModelRequirements", "toRequiredOptions") => {
            ModelRequirements::to_required_options_method(args).map(arr)
        }
        ("ModelRequirements", "includeInRequiredOptions") => {
            ModelRequirements::include_in_required_options_method(args).map(arr)
        }
        ("SpCache", "register") => cache_register(args).map(|()| Value::Null),
        ("SpCache", "get_handler") => {
            cache_get_handler(args, &format!("{CACHE_CLASS}::get_handler"))
        }
        ("SpCache", "parse_URL") => cache_parse_url(args).map(arr),
        ("DummyPsr16", "prepDir") => {
            let Value::String(p) = arg(0) else {
                return Some(Ok(Value::Bool(false)));
            };
            Ok(Value::Bool(prep_dir(&p)))
        }
        ("DummyPsr16", "setMtime") => {
            let Value::String(p) = arg(0) else {
                return Some(Ok(Value::Bool(false)));
            };
            let Value::Int(t) = arg(1) else {
                return Some(Ok(Value::Bool(false)));
            };
            Ok(Value::Bool(set_file_mtime(&p, t)))
        }
        ("DummyPsr16", "resetCacheHandlers") => Ok(Value::Bool(reset_cache_handlers())),
        ("DummyPsr16", "makeCache") => Ok(make_cache_instance()),
        ("SpDate", "get") => Ok(ParseDate::get_singleton().to_value()),
        ("DateCb", "reset") => Ok(Value::Bool(reset_date_singleton())),
        ("SpMisc", "parse_date") => sp_misc::parse_date(&arg(0)),
        ("SpMisc", "entities_decode") => sp_misc::entities_decode(&arg(0)).map(Value::String),
        ("SpMisc", "get_element") => sp_misc::get_element(&arg(0), &arg(1)).map(arr),
        ("SpMisc", "silence_errors") => sp_misc::silence_errors(&arg(0), &arg(1)).map(Value::Bool),
        ("AiClientReset", "reset") => Ok(Value::Bool(reset_ai_client())),
        ("AiClient", "defaultRegistry") => Ok(AiClient::default_registry().to_value()),
        ("AiClient", "setEventDispatcher") => {
            AiClient::set_event_dispatcher(args).map(|()| Value::Null)
        }
        ("AiClient", "getEventDispatcher") => Ok(AiClient::get_event_dispatcher()),
        ("AiClient", "setCache") => AiClient::set_cache(args).map(|()| Value::Null),
        ("AiClient", "getCache") => Ok(AiClient::get_cache()),
        ("AiClient", "isConfigured") => AiClient::is_configured(args).map(Value::Bool),
        ("AiClient", "prompt") => AiClient::prompt(args),
        ("AiClient", "message") => AiClient::message(args),
        ("AiClient", "generateResult") => AiClient::generate_for("generateResult", None, args),
        ("AiClient", "generateTextResult") => {
            AiClient::generate_for("generateTextResult", Some("text_generation"), args)
        }
        ("AiClient", "generateImageResult") => {
            AiClient::generate_for("generateImageResult", Some("image_generation"), args)
        }
        ("AiClient", "convertTextToSpeechResult") => AiClient::generate_for(
            "convertTextToSpeechResult",
            Some("text_to_speech_conversion"),
            args,
        ),
        ("AiClient", "generateSpeechResult") => {
            AiClient::generate_for("generateSpeechResult", Some("speech_generation"), args)
        }
        ("AiClient", "generateVideoResult") => {
            AiClient::generate_for("generateVideoResult", Some("video_generation"), args)
        }
        (
            "RequiredOption"
            | "SupportedOption"
            | "ModelMetadata"
            | "ProviderMetadata"
            | "ProviderModelsMetadata"
            | "TokenUsage"
            | "MessagePart"
            | "Message"
            | "ModelMessage"
            | "UserMessage"
            | "Candidate"
            | "GenerativeAiResult"
            | "GenerativeAiOperation"
            | "ModelConfig"
            | "ModelRequirements"
            | "MessageBuilder"
            | "BeforeGenerateResultEvent"
            | "AfterGenerateResultEvent"
            | "DummyModel"
            | "PromptBuilder"
            | "SpFile"
            | "SpCache"
            | "SpCacheFile"
            | "SpCallableNameFilter"
            | "SpBaseDataCache"
            | "SpPsr16"
            | "DummyPsr16",
            _,
        ) => Err(bad()),
        _ => return None,
    })
}
