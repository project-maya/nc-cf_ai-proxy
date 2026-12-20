use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use futures_util::StreamExt;
use js_sys::{futures::JsFuture, Function, Promise, Reflect};
use serde::Serialize;
use serde_json::{json, Value};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::ReadableStream;
use worker::*;

const DEFAULT_IMAGE_MODEL: &str = "dall-e-3";

#[derive(Clone, Copy, PartialEq)]
enum ModelKind {
    Chat,
    Tts,
    Image,
    Embedding,
    Transcription,
}

#[derive(Clone, Copy)]
struct Model {
    id: &'static str,
    worker_id: &'static str,
    kind: ModelKind,
}

const MODELS: &[Model] = &[
    Model {
        id: "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
        worker_id: "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
        kind: ModelKind::Chat,
    },
    Model {
        id: "@cf/openai/gpt-oss-20b",
        worker_id: "@cf/openai/gpt-oss-20b",
        kind: ModelKind::Chat,
    },
    Model {
        id: "@cf/openai/gpt-oss-120b",
        worker_id: "@cf/openai/gpt-oss-120b",
        kind: ModelKind::Chat,
    },
    Model {
        id: "@cf/baai/bge-base-en-v1.5",
        worker_id: "@cf/baai/bge-base-en-v1.5",
        kind: ModelKind::Embedding,
    },
    Model {
        id: "@cf/baai/bge-large-en-v1.5",
        worker_id: "@cf/baai/bge-large-en-v1.5",
        kind: ModelKind::Embedding,
    },
    Model {
        id: "tts-1",
        worker_id: "@cf/deepgram/aura-2-en",
        kind: ModelKind::Tts,
    },
    Model {
        id: "tts-1-hd",
        worker_id: "@cf/deepgram/aura-2-en",
        kind: ModelKind::Tts,
    },
    Model {
        id: "whisper-1",
        worker_id: "@cf/openai/whisper-large-v3-turbo",
        kind: ModelKind::Transcription,
    },
    Model {
        id: "dall-e-3",
        worker_id: "@cf/black-forest-labs/flux-2-klein-9b",
        kind: ModelKind::Image,
    },
    Model {
        id: "@cf/black-forest-labs/flux-2-klein-9b",
        worker_id: "@cf/black-forest-labs/flux-2-klein-9b",
        kind: ModelKind::Image,
    },
    Model {
        id: "@cf/deepgram/aura-2-en",
        worker_id: "@cf/deepgram/aura-2-en",
        kind: ModelKind::Tts,
    },
    Model {
        id: "@cf/openai/whisper-large-v3-turbo",
        worker_id: "@cf/openai/whisper-large-v3-turbo",
        kind: ModelKind::Transcription,
    },
];

#[event(fetch)]
pub async fn fetch(mut request: Request, env: Env, _ctx: Context) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight_response();
    }

    let authorization = request.headers().get("Authorization")?;
    let Some(provided_token) = authorization
        .as_deref()
        .and_then(|value| value.strip_prefix("Bearer "))
    else {
        return api_error("Missing API token", "authentication_error", 401);
    };

    let expected_token = match env.secret("PROXY_API_TOKEN") {
        Ok(token) => token.to_string(),
        Err(_) => return api_error("PROXY_API_TOKEN is not configured", "server_error", 500),
    };

    if provided_token != expected_token {
        return api_error("Invalid API token", "authentication_error", 401);
    }

    let path = request.path();
    let method = request.method();
    match (method, path.as_str()) {
        (Method::Get, "/v1/models") => models_response(),
        (Method::Post, "/v1/chat/completions") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            chat_completion(body, &env).await
        }
        (Method::Post, "/v1/completions") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            text_completion(body, &env).await
        }
        (Method::Post, "/v1/embeddings") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            embeddings(body, &env).await
        }
        (Method::Post, "/v1/images/generations") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            image_generation(body, &env).await
        }
        (Method::Post, "/v1/audio/speech") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            audio_speech(body, &env).await
        }
        (Method::Post, "/v1/audio/transcriptions") => {
            audio_transcription(request, &env, false).await
        }
        (Method::Post, "/v1/audio/translations") => audio_transcription(request, &env, true).await,
        (Method::Post, "/v1/responses") => {
            let body = match parse_json(&mut request).await {
                Ok(body) => body,
                Err(_) => {
                    return api_error(
                        "Request body must be valid JSON",
                        "invalid_request_error",
                        400,
                    )
                }
            };
            responses_api(body, &env).await
        }
        (
            _,
            "/v1/models"
            | "/v1/chat/completions"
            | "/v1/completions"
            | "/v1/embeddings"
            | "/v1/images/generations"
            | "/v1/audio/speech"
            | "/v1/audio/transcriptions"
            | "/v1/audio/translations"
            | "/v1/responses",
        ) => api_error("Method not allowed", "invalid_request_error", 405),
        _ => with_cors(Response::error("Not found", 404)?),
    }
}

async fn parse_json(request: &mut Request) -> Result<Value> {
    request.json().await
}

fn models_response() -> Result<Response> {
    let models = MODELS
        .iter()
        .map(|model| {
            json!({
                "id": model.id,
                "object": "model",
                "created": 0,
                "owned_by": "cloudflare"
            })
        })
        .collect::<Vec<_>>();

    json_response(&json!({ "object": "list", "data": models }), 200)
}

async fn chat_completion(body: Value, env: &Env) -> Result<Response> {
    let (public_model, model) = match request_model(&body, None, ModelKind::Chat) {
        Ok(model) => model,
        Err((message, status)) => return api_error(message, "invalid_request_error", status),
    };
    let streaming = body.get("stream").and_then(Value::as_bool) == Some(true);

    let messages = match body.get("messages").and_then(Value::as_array) {
        Some(messages) if !messages.is_empty() => Value::Array(messages.clone()),
        _ => {
            return api_error(
                "messages must be a non-empty array",
                "invalid_request_error",
                400,
            )
        }
    };
    let input = json!({
        "messages": messages,
        "max_tokens": body.get("max_tokens").cloned().unwrap_or_else(|| json!(4096)),
        "temperature": body.get("temperature").cloned().unwrap_or_else(|| json!(0.7)),
        "top_p": body.get("top_p").cloned(),
        "tools": body.get("tools").cloned(),
        "tool_choice": body.get("tool_choice").cloned(),
        "stream": streaming
    });
    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    if streaming {
        let content = match run_stream_with_gateway(&ai, model.worker_id, &input, &gateway_id).await
        {
            Ok(content) => content,
            Err(error) => return api_error(error.to_string(), "server_error", 500),
        };
        return chat_stream_response(public_model, &content);
    }
    let response = match run_with_gateway(&ai, model.worker_id, &input, &gateway_id).await {
        Ok(response) => response,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };

    let content = completion_content(&response);
    let mut message = json!({ "role": "assistant", "content": content });
    if let Some(tool_calls) = response.pointer("/choices/0/message/tool_calls") {
        message["tool_calls"] = tool_calls.clone();
    }
    let finish_reason = response
        .pointer("/choices/0/finish_reason")
        .cloned()
        .unwrap_or_else(|| json!("stop"));
    let now = now_seconds();

    json_response(
        &json!({
            "id": format!("chatcmpl-{now}"),
            "object": "chat.completion",
            "created": now,
            "model": public_model,
            "choices": [{
                "index": 0,
                "message": message,
                "finish_reason": finish_reason
            }],
            "usage": completion_usage(&response)
        }),
        200,
    )
}

async fn text_completion(body: Value, env: &Env) -> Result<Response> {
    let (public_model, model) = match request_model(&body, None, ModelKind::Chat) {
        Ok(model) => model,
        Err((message, status)) => return api_error(message, "invalid_request_error", status),
    };
    let streaming = body.get("stream").and_then(Value::as_bool) == Some(true);

    let prompts = match prompts(body.get("prompt")) {
        Some(prompts) if !prompts.is_empty() => prompts,
        _ => {
            return api_error(
                "prompt must be a string or a non-empty array of strings",
                "invalid_request_error",
                400,
            )
        }
    };
    if prompts.len() > 8 {
        return api_error(
            "At most 8 prompts are allowed",
            "invalid_request_error",
            400,
        );
    }

    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let mut choices = Vec::with_capacity(prompts.len());
    let mut streamed_text = Vec::with_capacity(prompts.len());
    let mut usage = json!({ "prompt_tokens": 0, "completion_tokens": 0, "total_tokens": 0 });
    for (index, prompt) in prompts.iter().enumerate() {
        let input = json!({
            "messages": [{ "role": "user", "content": prompt }],
            "max_tokens": body.get("max_tokens").cloned().unwrap_or_else(|| json!(16)),
            "temperature": body.get("temperature").cloned().unwrap_or_else(|| json!(1.0)),
            "stream": streaming
        });
        if streaming {
            let text =
                match run_stream_with_gateway(&ai, model.worker_id, &input, &gateway_id).await {
                    Ok(text) => text,
                    Err(error) => return api_error(error.to_string(), "server_error", 500),
                };
            streamed_text.push(text);
            continue;
        }
        let result = match run_with_gateway(&ai, model.worker_id, &input, &gateway_id).await {
            Ok(result) => result,
            Err(error) => return api_error(error.to_string(), "server_error", 500),
        };
        let result_usage = completion_usage(&result);
        for field in ["prompt_tokens", "completion_tokens", "total_tokens"] {
            let total = usage[field]
                .as_u64()
                .unwrap_or(0)
                .saturating_add(result_usage[field].as_u64().unwrap_or(0));
            usage[field] = json!(total);
        }
        choices.push(json!({
            "text": completion_content(&result).as_str().unwrap_or(""),
            "index": index,
            "logprobs": null,
            "finish_reason": "stop"
        }));
    }

    if streaming {
        return text_completion_stream_response(public_model, &streamed_text);
    }

    json_response(
        &json!({
            "id": format!("cmpl-{}", now_seconds()),
            "object": "text_completion",
            "created": now_seconds(),
            "model": public_model,
            "choices": choices,
            "usage": usage
        }),
        200,
    )
}

async fn embeddings(body: Value, env: &Env) -> Result<Response> {
    let (public_model, model) = match request_model(&body, None, ModelKind::Embedding) {
        Ok(model) => model,
        Err((message, status)) => return api_error(message, "invalid_request_error", status),
    };
    let inputs = match embedding_inputs(body.get("input")) {
        Some(inputs) if !inputs.is_empty() => inputs,
        _ => {
            return api_error(
                "input must be a string or a non-empty array of strings",
                "invalid_request_error",
                400,
            )
        }
    };
    if inputs.len() > 100 {
        return api_error(
            "At most 100 inputs are allowed",
            "invalid_request_error",
            400,
        );
    }
    let encoding = match body.get("encoding_format") {
        None => "float",
        Some(Value::String(encoding)) => encoding.as_str(),
        Some(_) => {
            return api_error(
                "encoding_format must be a string",
                "invalid_request_error",
                400,
            )
        }
    };
    if !matches!(encoding, "float" | "base64") {
        return api_error(
            "encoding_format must be 'float' or 'base64'",
            "invalid_request_error",
            400,
        );
    }
    let dimensions = match body.get("dimensions") {
        None => None,
        Some(value) => match value.as_u64().and_then(|value| usize::try_from(value).ok()) {
            Some(dimensions) if dimensions > 0 => Some(dimensions),
            _ => {
                return api_error(
                    "dimensions must be a positive integer",
                    "invalid_request_error",
                    400,
                )
            }
        },
    };

    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let input = json!({ "text": inputs });
    let result = match run_with_gateway(&ai, model.worker_id, &input, &gateway_id).await {
        Ok(result) => result,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let Some(mut vectors) = embedding_vectors(&result) else {
        return api_error(
            "Workers AI returned an invalid embedding response",
            "server_error",
            500,
        );
    };
    if vectors.len() != inputs.len() {
        return api_error(
            "Workers AI returned a different number of embeddings than inputs",
            "server_error",
            500,
        );
    }
    if let Some(dimensions) = dimensions {
        for vector in &mut vectors {
            if dimensions > vector.len() {
                return api_error(
                    "dimensions cannot exceed the model's embedding size",
                    "invalid_request_error",
                    400,
                );
            }
            vector.truncate(dimensions);
        }
    }
    let data = vectors
        .into_iter()
        .enumerate()
        .map(|(index, vector)| {
            let embedding = if encoding == "base64" {
                let bytes = vector
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect::<Vec<_>>();
                Value::String(BASE64.encode(bytes))
            } else {
                json!(vector)
            };
            json!({ "object": "embedding", "index": index, "embedding": embedding })
        })
        .collect::<Vec<_>>();

    json_response(
        &json!({
            "object": "list",
            "data": data,
            "model": public_model,
            "usage": {
                "prompt_tokens": result.pointer("/usage/prompt_tokens").cloned().unwrap_or_else(|| json!(0)),
                "total_tokens": result.pointer("/usage/total_tokens").cloned().unwrap_or_else(|| json!(0))
            }
        }),
        200,
    )
}

async fn image_generation(body: Value, env: &Env) -> Result<Response> {
    let (_public_model, model) =
        match request_model(&body, Some(DEFAULT_IMAGE_MODEL), ModelKind::Image) {
            Ok(model) => model,
            Err((message, status)) => return api_error(message, "invalid_request_error", status),
        };
    let Some(prompt) = body
        .get("prompt")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    else {
        return api_error("prompt is required", "invalid_request_error", 400);
    };
    let count = match body.get("n") {
        None => 1,
        Some(value) => match value.as_u64() {
            Some(count) => count,
            None => return api_error("n must be a positive integer", "invalid_request_error", 400),
        },
    };
    if !(1..=4).contains(&count) {
        return api_error("n must be between 1 and 4", "invalid_request_error", 400);
    }
    let size = match body.get("size") {
        None => None,
        Some(Value::String(size)) => Some(size.as_str()),
        Some(_) => return api_error("size must be a string", "invalid_request_error", 400),
    };
    let (width, height) = match image_dimensions(size) {
        Some(dimensions) => dimensions,
        None => {
            return api_error(
                "size must be 1024x1024, 1024x1792, or 1792x1024",
                "invalid_request_error",
                400,
            )
        }
    };
    let response_format = match body.get("response_format") {
        None => "url",
        Some(Value::String(format)) => format.as_str(),
        Some(_) => {
            return api_error(
                "response_format must be a string",
                "invalid_request_error",
                400,
            )
        }
    };
    if !matches!(response_format, "url" | "b64_json") {
        return api_error(
            "response_format must be 'url' or 'b64_json'",
            "invalid_request_error",
            400,
        );
    }

    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let input = json!({ "prompt": prompt, "width": width, "height": height });
    let mut data = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let image = match run_binary(&ai, model.worker_id, &input, &gateway_id).await {
            Ok(image) => image,
            Err(error) => return api_error(error.to_string(), "server_error", 500),
        };
        let base64 = BASE64.encode(image);
        if response_format == "url" {
            data.push(json!({ "url": format!("data:image/png;base64,{base64}") }));
        } else {
            data.push(json!({ "b64_json": base64 }));
        }
    }

    json_response(
        &json!({
            "created": now_seconds(),
            "data": data
        }),
        200,
    )
}

async fn audio_speech(body: Value, env: &Env) -> Result<Response> {
    let (_, model) = match request_model(&body, None, ModelKind::Tts) {
        Ok(model) => model,
        Err((message, status)) => return api_error(message, "invalid_request_error", status),
    };
    let Some(input) = body
        .get("input")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    else {
        return api_error("input is required", "invalid_request_error", 400);
    };
    let response_format = match body.get("response_format") {
        None => "mp3",
        Some(Value::String(format)) => format.as_str(),
        Some(_) => {
            return api_error(
                "response_format must be a string",
                "invalid_request_error",
                400,
            )
        }
    };
    if response_format != "mp3" {
        return api_error(
            "Only mp3 speech output is supported by this model",
            "invalid_request_error",
            400,
        );
    }
    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let speaker = match body.get("voice") {
        Some(Value::String(voice)) => match deepgram_speaker(voice) {
            Some(speaker) => speaker,
            None => {
                return api_error(
                    "voice must be one of alloy, echo, fable, onyx, nova, or shimmer",
                    "invalid_request_error",
                    400,
                )
            }
        },
        None => "aura-2-asteria-en",
        Some(_) => {
            return api_error("voice must be a string", "invalid_request_error", 400);
        }
    };
    let audio = match run_binary(
        &ai,
        model.worker_id,
        &json!({ "text": input, "speaker": speaker }),
        &gateway_id,
    )
    .await
    {
        Ok(audio) => audio,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    binary_response(audio, "audio/mpeg")
}

fn deepgram_speaker(voice: &str) -> Option<&'static str> {
    match voice {
        "alloy" => Some("aura-2-asteria-en"),
        "echo" => Some("aura-2-orion-en"),
        "fable" => Some("aura-2-perseus-en"),
        "onyx" => Some("aura-2-zeus-en"),
        "nova" => Some("aura-2-luna-en"),
        "shimmer" => Some("aura-2-stella-en"),
        _ => None,
    }
}

async fn audio_transcription(mut request: Request, env: &Env, translate: bool) -> Result<Response> {
    let form = match request.form_data().await {
        Ok(form) => form,
        Err(_) => {
            return api_error(
                "Expected multipart/form-data with a file",
                "invalid_request_error",
                400,
            )
        }
    };
    let Some(FormEntry::File(file)) = form.get("file") else {
        return api_error("file is required", "invalid_request_error", 400);
    };
    let public_model = match form.get("model") {
        Some(FormEntry::Field(model)) => model,
        _ => return api_error("model is required", "invalid_request_error", 400),
    };
    let Some(model) = MODELS.iter().find(|model| model.id == public_model) else {
        return api_error(
            "The requested model does not exist",
            "invalid_request_error",
            404,
        );
    };
    if model.kind != ModelKind::Transcription {
        return api_error(
            "The selected model does not support audio transcription",
            "invalid_request_error",
            400,
        );
    }

    let audio = match file.bytes().await {
        Ok(audio) => audio,
        Err(error) => return api_error(error.to_string(), "invalid_request_error", 400),
    };
    let task = if translate { "translate" } else { "transcribe" };
    let mut input = json!({
        "audio": BASE64.encode(audio),
        "task": task
    });
    if let Some(FormEntry::Field(language)) = form.get("language") {
        input["language"] = json!(language);
    }

    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let result = match run_with_gateway(&ai, model.worker_id, &input, &gateway_id).await {
        Ok(result) => result,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let text = result.get("text").and_then(Value::as_str).unwrap_or("");
    match form.get("response_format") {
        Some(FormEntry::Field(format)) if format == "text" => text_response(text, "text/plain"),
        Some(FormEntry::Field(format)) if format == "verbose_json" => {
            let mut response = json!({
                "task": task,
                "language": result.get("language").cloned().unwrap_or(Value::Null),
                "duration": result.get("duration").cloned().unwrap_or(Value::Null),
                "text": text,
                "segments": result.get("segments").cloned().unwrap_or_else(|| json!([]))
            });
            if translate {
                response["task"] = json!("translate");
            }
            json_response(&response, 200)
        }
        Some(FormEntry::Field(format))
            if format == "json" || format == "srt" || format == "vtt" =>
        {
            if format == "json" {
                json_response(&json!({ "text": text }), 200)
            } else {
                api_error(
                    "srt and vtt formats are not supported by this model adapter",
                    "invalid_request_error",
                    400,
                )
            }
        }
        Some(FormEntry::Field(_)) | None => json_response(&json!({ "text": text }), 200),
        Some(FormEntry::File(_)) => api_error(
            "response_format must be a text field",
            "invalid_request_error",
            400,
        ),
    }
}

async fn responses_api(body: Value, env: &Env) -> Result<Response> {
    let (public_model, model) = match request_model(&body, None, ModelKind::Chat) {
        Ok(model) => model,
        Err((message, status)) => return api_error(message, "invalid_request_error", status),
    };
    if !matches!(
        model.worker_id,
        "@cf/openai/gpt-oss-20b" | "@cf/openai/gpt-oss-120b"
    ) {
        return api_error(
            "The Responses API is currently supported only by GPT-OSS 20B and 120B",
            "invalid_request_error",
            400,
        );
    }
    if body.get("stream").and_then(Value::as_bool) == Some(true) {
        return api_error(
            "Streaming is not supported by the Responses API adapter",
            "invalid_request_error",
            400,
        );
    }
    let mut messages = match body.get("input") {
        Some(Value::String(input)) => json!([{ "role": "user", "content": input }]),
        Some(Value::Array(items)) => {
            let messages = items
                .iter()
                .filter_map(|item| {
                    Some(json!({
                        "role": item.get("role")?.as_str()?,
                        "content": item.get("content")?.as_str()?
                    }))
                })
                .collect::<Vec<_>>();
            if messages.len() != items.len() {
                return api_error(
                    "input items must contain string role and content fields",
                    "invalid_request_error",
                    400,
                );
            }
            json!(messages)
        }
        _ => return api_error("input is required", "invalid_request_error", 400),
    };
    if let Some(instructions) = body.get("instructions") {
        let Some(instructions) = instructions.as_str() else {
            return api_error(
                "instructions must be a string",
                "invalid_request_error",
                400,
            );
        };
        if let Some(messages) = messages.as_array_mut() {
            messages.insert(0, json!({ "role": "system", "content": instructions }));
        }
    }
    let (ai, gateway_id) = match ai_and_gateway(env) {
        Ok(binding) => binding,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let result = match run_with_gateway(
        &ai,
        model.worker_id,
        &json!({
            "messages": messages,
            "max_tokens": body.get("max_output_tokens").cloned().unwrap_or_else(|| json!(4096)),
            "temperature": body.get("temperature").cloned().unwrap_or_else(|| json!(0.7)),
            "stream": false
        }),
        &gateway_id,
    )
    .await
    {
        Ok(result) => result,
        Err(error) => return api_error(error.to_string(), "server_error", 500),
    };
    let text = completion_content(&result);
    let now = now_seconds();
    let response_id = format!("resp_{now}");
    let usage = completion_usage(&result);
    json_response(
        &json!({
            "id": response_id,
            "object": "response",
            "created_at": now,
            "status": "completed",
            "error": null,
            "incomplete_details": null,
            "model": public_model,
            "output": [{
                "id": format!("msg_{now}"),
                "type": "message",
                "status": "completed",
                "role": "assistant",
                "content": [{
                    "type": "output_text",
                    "text": text,
                    "annotations": []
                }]
            }],
            "output_text": text,
            "usage": {
                "input_tokens": usage.get("prompt_tokens").cloned().unwrap_or_else(|| json!(0)),
                "output_tokens": usage.get("completion_tokens").cloned().unwrap_or_else(|| json!(0)),
                "total_tokens": usage.get("total_tokens").cloned().unwrap_or_else(|| json!(0))
            }
        }),
        200,
    )
}

fn request_model<'a>(
    body: &'a Value,
    default: Option<&'a str>,
    expected: ModelKind,
) -> std::result::Result<(&'a str, Model), (&'static str, u16)> {
    let public_model = body
        .get("model")
        .and_then(Value::as_str)
        .or(default)
        .ok_or(("model is required", 400))?;
    let model = MODELS
        .iter()
        .find(|model| model.id == public_model)
        .copied()
        .ok_or(("The requested model does not exist", 404))?;
    if model.kind != expected {
        return Err(("The selected model does not support this endpoint", 400));
    }
    Ok((public_model, model))
}

fn ai_and_gateway(env: &Env) -> Result<(Ai, String)> {
    let ai = env.ai("AI")?;
    let gateway_id = env.var("AI_GATEWAY_ID")?.to_string();
    Ok((ai, gateway_id))
}

fn completion_content(response: &Value) -> Value {
    response
        .pointer("/choices/0/message/content")
        .filter(|value| !value.is_null() && value.as_str() != Some(""))
        .or_else(|| {
            response
                .get("response")
                .filter(|value| !value.is_null() && value.as_str() != Some(""))
        })
        .or_else(|| {
            response
                .pointer("/result/response")
                .filter(|value| !value.is_null() && value.as_str() != Some(""))
        })
        .cloned()
        .unwrap_or_else(|| json!(""))
}

fn completion_usage(response: &Value) -> Value {
    response.get("usage").cloned().unwrap_or_else(|| {
        json!({
            "prompt_tokens": 0,
            "completion_tokens": 0,
            "total_tokens": 0
        })
    })
}

fn prompts(value: Option<&Value>) -> Option<Vec<String>> {
    match value? {
        Value::String(prompt) => Some(vec![prompt.clone()]),
        Value::Array(prompts) => prompts
            .iter()
            .map(|prompt| prompt.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    }
}

fn embedding_inputs(value: Option<&Value>) -> Option<Vec<String>> {
    prompts(value)
}

fn embedding_vectors(response: &Value) -> Option<Vec<Vec<f32>>> {
    let data = response.get("data")?.as_array()?;
    let rows = if data.first()?.is_number() {
        let batch_size = response
            .pointer("/shape/0")
            .and_then(Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(1);
        if batch_size == 0 || data.len() % batch_size != 0 {
            return None;
        }
        data.chunks(data.len() / batch_size)
            .map(|row| {
                row.iter()
                    .map(|value| value.as_f64().map(|value| value as f32))
                    .collect::<Option<Vec<_>>>()
            })
            .collect::<Option<Vec<_>>>()?
    } else {
        data.iter()
            .map(|row| {
                row.as_array()?
                    .iter()
                    .map(|value| value.as_f64().map(|value| value as f32))
                    .collect::<Option<Vec<_>>>()
            })
            .collect::<Option<Vec<_>>>()?
    };
    Some(rows)
}

fn image_dimensions(size: Option<&str>) -> Option<(u32, u32)> {
    match size.unwrap_or("1024x1024") {
        "1024x1024" => Some((1024, 1024)),
        "1024x1792" => Some((1024, 1792)),
        "1792x1024" => Some((1792, 1024)),
        _ => None,
    }
}

fn now_seconds() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

async fn run_stream_with_gateway(
    ai: &Ai,
    model: &str,
    input: &Value,
    gateway_id: &str,
) -> Result<String> {
    let output = JsFuture::from(ai_run_with_gateway(ai, model, input, gateway_id)?)
        .await
        .map_err(Error::from)?;
    if !output.is_instance_of::<ReadableStream>() {
        return Err(Error::RustError(
            "Workers AI did not return a stream".to_owned(),
        ));
    }

    let mut stream = ByteStream::from(ReadableStream::unchecked_from_js(output));
    let mut raw = Vec::new();
    while let Some(chunk) = stream.next().await {
        raw.extend_from_slice(&chunk?);
    }
    Ok(parse_workers_stream(&String::from_utf8_lossy(&raw)))
}

fn parse_workers_stream(raw: &str) -> String {
    let mut content = String::new();
    for line in raw.lines() {
        let data = line.strip_prefix("data:").unwrap_or(line).trim();
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(data) {
            if let Some(text) = value
                .get("response")
                .and_then(Value::as_str)
                .or_else(|| {
                    value
                        .pointer("/choices/0/delta/content")
                        .and_then(Value::as_str)
                })
                .or_else(|| {
                    value
                        .pointer("/choices/0/message/content")
                        .and_then(Value::as_str)
                })
            {
                content.push_str(text);
            }
        }
    }
    content
}

fn chat_stream_response(model: &str, content: &str) -> Result<Response> {
    let id = format!("chatcmpl-{}", now_seconds());
    let created = now_seconds();
    let chunks = [
        json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{ "index": 0, "delta": { "role": "assistant" }, "finish_reason": null }]
        }),
        json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{ "index": 0, "delta": { "content": content }, "finish_reason": null }]
        }),
        json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }]
        }),
    ];
    let mut body = chunks
        .iter()
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect::<String>();
    body.push_str("data: [DONE]\n\n");
    sse_response(&body)
}

fn text_completion_stream_response(model: &str, completions: &[String]) -> Result<Response> {
    let id = format!("cmpl-{}", now_seconds());
    let created = now_seconds();
    let mut body = String::new();
    for (index, text) in completions.iter().enumerate() {
        let chunk = json!({
            "id": id,
            "object": "text_completion",
            "created": created,
            "model": model,
            "choices": [{
                "text": text,
                "index": index,
                "logprobs": null,
                "finish_reason": "stop"
            }]
        });
        body.push_str(&format!("data: {chunk}\n\n"));
    }
    body.push_str("data: [DONE]\n\n");
    sse_response(&body)
}

fn sse_response(body: &str) -> Result<Response> {
    let mut response = Response::ok(body)?;
    response
        .headers_mut()
        .set("Content-Type", "text/event-stream")?;
    response.headers_mut().set("Cache-Control", "no-cache")?;
    with_cors(response)
}

fn text_response(body: &str, content_type: &str) -> Result<Response> {
    let mut response = Response::ok(body)?;
    response.headers_mut().set("Content-Type", content_type)?;
    with_cors(response)
}

fn binary_response(body: Vec<u8>, content_type: &str) -> Result<Response> {
    let mut response = Response::from_bytes(body)?;
    response.headers_mut().set("Content-Type", content_type)?;
    with_cors(response)
}

fn ai_run_with_gateway(ai: &Ai, model: &str, input: &Value, gateway_id: &str) -> Result<Promise> {
    let ai_value: &JsValue = ai.as_ref();
    let run = Reflect::get(ai_value, &JsValue::from_str("run"))?
        .dyn_into::<Function>()
        .map_err(Error::from)?;
    let input = to_js_value(input)?;
    let options = to_js_value(&json!({
        "gateway": { "id": gateway_id }
    }))?;
    let output = run
        .call3(ai_value, &JsValue::from_str(model), &input, &options)
        .map_err(Error::from)?;
    output.dyn_into::<Promise>().map_err(Error::from)
}

fn to_js_value<T: Serialize>(value: &T) -> Result<JsValue> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    Ok(value.serialize(&serializer)?)
}

async fn run_with_gateway(ai: &Ai, model: &str, input: &Value, gateway_id: &str) -> Result<Value> {
    let output = JsFuture::from(ai_run_with_gateway(ai, model, input, gateway_id)?)
        .await
        .map_err(Error::from)?;
    serde_wasm_bindgen::from_value(output).map_err(Error::from)
}

async fn run_binary(ai: &Ai, model: &str, input: &Value, gateway_id: &str) -> Result<Vec<u8>> {
    let output = JsFuture::from(ai_run_with_gateway(ai, model, input, gateway_id)?)
        .await
        .map_err(Error::from)?;
    if !output.is_instance_of::<ReadableStream>() {
        return Err(Error::RustError(
            "AI model did not return binary data".to_owned(),
        ));
    }

    let mut stream = ByteStream::from(ReadableStream::unchecked_from_js(output));
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk?);
    }
    Ok(bytes)
}

fn api_error(message: impl Into<String>, error_type: &str, status: u16) -> Result<Response> {
    json_response(
        &json!({
            "error": {
                "message": message.into(),
                "type": error_type
            }
        }),
        status,
    )
}

fn json_response(body: &Value, status: u16) -> Result<Response> {
    with_cors(Response::from_json(body)?.with_status(status))
}

fn with_cors(mut response: Response) -> Result<Response> {
    response
        .headers_mut()
        .set("Access-Control-Allow-Origin", "*")?;
    Ok(response)
}

fn preflight_response() -> Result<Response> {
    let mut response = Response::empty()?;
    let headers = response.headers_mut();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization",
    )?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::{embedding_vectors, image_dimensions};
    use serde_json::json;

    #[test]
    fn image_dimensions_accept_only_supported_sizes() {
        assert_eq!(image_dimensions(None), Some((1024, 1024)));
        assert_eq!(image_dimensions(Some("1792x1024")), Some((1792, 1024)));
        assert_eq!(image_dimensions(Some("512x512")), None);
    }

    #[test]
    fn embedding_vectors_normalize_single_and_batched_responses() {
        assert_eq!(
            embedding_vectors(&json!({ "data": [1.0, 2.0] })),
            Some(vec![vec![1.0, 2.0]])
        );
        assert_eq!(
            embedding_vectors(&json!({ "shape": [2, 2], "data": [1.0, 2.0, 3.0, 4.0] })),
            Some(vec![vec![1.0, 2.0], vec![3.0, 4.0]])
        );
        assert_eq!(
            embedding_vectors(&json!({ "data": [[1.0, 2.0], [3.0, 4.0]] })),
            Some(vec![vec![1.0, 2.0], vec![3.0, 4.0]])
        );
    }
}
