# Cloudflare Workers AI OpenAI API Proxy

A Rust Cloudflare Worker that exposes an OpenAI-style API and forwards supported requests to [Cloudflare Workers AI](https://developers.cloudflare.com/workers-ai/). Requests are routed through [Cloudflare AI Gateway](https://developers.cloudflare.com/ai-gateway/), so usage can be monitored in the Cloudflare dashboard.

## Supported endpoints

| Endpoint | Notes |
|---|---|
| `GET /v1/models` | Lists the model IDs supported by this Worker. |
| `POST /v1/chat/completions` | Chat completions; streaming responses are formatted as SSE after the upstream response has been buffered. |
| `POST /v1/completions` | Legacy text completions with string or string-array prompts (up to 8). |
| `POST /v1/embeddings` | String or string-array inputs; `float` and `base64` output formats. Optional `dimensions` truncates the model vector. |
| `POST /v1/images/generations` | Image generation with supported sizes `1024x1024`, `1024x1792`, and `1792x1024`. |
| `POST /v1/audio/speech` | MP3 output only; supported voices are `alloy`, `echo`, `fable`, `onyx`, `nova`, and `shimmer`. |
| `POST /v1/audio/transcriptions` | Multipart audio upload using `whisper-1`; supports `json`, `text`, and `verbose_json` responses. |
| `POST /v1/audio/translations` | Same audio adapter, with translation enabled. |
| `POST /v1/responses` | Non-streaming text input/output for GPT-OSS 20B and 120B. This is a limited adapter, not full Responses API parity. |

This is an OpenAI-style compatibility layer, not a complete implementation of every OpenAI endpoint or parameter. Unsupported options may be rejected or not apply. In particular:

- Streaming chat and completion responses are buffered before their SSE events are returned; they are not token-by-token.
- Image `response_format: "url"` returns a `data:image/png;base64,...` URI, not a hosted URL.
- Speech supports MP3 only. Transcription formats `srt` and `vtt` are not supported.
- The Responses adapter does not support streaming, tools, multimodal inputs, or previous-response state.
- Model availability and behavior depend on Cloudflare Workers AI and the configured account.

## Models

`GET /v1/models` lists these public model IDs:

| Model ID | Task | Workers AI model |
|---|---|---|
| `@cf/meta/llama-3.1-8b-instruct` | Chat and completions | `@cf/meta/llama-3.1-8b-instruct` |
| `@cf/meta/llama-3.3-70b-instruct-fp8-fast` | Chat and completions | `@cf/meta/llama-3.3-70b-instruct-fp8-fast` |
| `@cf/openai/gpt-oss-20b` | Chat, completions, Responses | `@cf/openai/gpt-oss-20b` |
| `@cf/openai/gpt-oss-120b` | Chat, completions, Responses | `@cf/openai/gpt-oss-120b` |
| `@cf/baai/bge-base-en-v1.5` | Embeddings | `@cf/baai/bge-base-en-v1.5` |
| `@cf/baai/bge-large-en-v1.5` | Embeddings | `@cf/baai/bge-large-en-v1.5` |
| `tts-1`, `tts-1-hd` | Speech | `@cf/deepgram/aura-2-en` |
| `@cf/deepgram/aura-2-en` | Speech | `@cf/deepgram/aura-2-en` |
| `whisper-1` | Transcription and translation | `@cf/openai/whisper-large-v3-turbo` |
| `@cf/openai/whisper-large-v3-turbo` | Transcription and translation | `@cf/openai/whisper-large-v3-turbo` |
| `dall-e-3` | Image generation | `@cf/black-forest-labs/flux-2-klein-9b` |
| `@cf/black-forest-labs/flux-2-klein-9b` | Image generation | `@cf/black-forest-labs/flux-2-klein-9b` |

The `tts-1`, `tts-1-hd`, `whisper-1`, and `dall-e-3` IDs are compatibility aliases. They do not invoke OpenAI models; they map to the Workers AI models shown above. Use a model ID listed by this Worker and supported by the endpoint.

## Requirements

- Cloudflare account with Workers and Workers AI enabled
- Cloudflare API token scoped to the account, with **Workers Scripts: Edit** for deployment
- Rust toolchain with the `wasm32-unknown-unknown` target
- `worker-build` 0.9+
- Node.js 20+ (for Wrangler)

## Deploy

Install the Rust Worker build tool:

```bash
cargo install worker-build --locked --version '^0.9'
```

Set up Wrangler authentication, then deploy:

```bash
npx wrangler login
npx wrangler deploy
```

For CI deployment, configure `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` as repository secrets. The workflow builds pull requests and deploys pushes to `main`.

For Cloudflare Workers Builds, the Wrangler custom build command bootstraps Rust and `worker-build` when they are not already installed. Set the Cloudflare deploy command to `npx wrangler versions upload`; no separate build command is required.

Create a custom `CLOUDFLARE_API_TOKEN` with only:

- **Account / Workers Scripts: Edit**
- Account resource: the account where this Worker is deployed

Set `CLOUDFLARE_ACCOUNT_ID` to that account. Account ID is not an API-token permission.

This is a deployment token used by Wrangler. It does not authenticate requests to the deployed proxy. The Worker `AI` binding is authenticated by Cloudflare internally and does not require an additional Workers AI or AI Gateway permission in `CLOUDFLARE_API_TOKEN`.

`Workers Routes: Edit` is needed only if Wrangler or the Cloudflare dashboard is also configuring a custom route. It is not required to deploy this Worker to its `*.workers.dev` subdomain. AI Gateway configuration is also created separately in the Cloudflare account; the `AI_GATEWAY_ID` value identifies that gateway to the Worker binding.

## Configuration and authentication

The Worker is implemented in [`src/lib.rs`](src/lib.rs). Wrangler configures the `AI` binding and `AI_GATEWAY_ID` in [`wrangler.toml`](wrangler.toml). The configured Gateway ID must exist in the Cloudflare account; set it to the desired AI Gateway ID before deployment. View request analytics in the Cloudflare dashboard.

Set the proxy's bearer token as a Worker secret:

```bash
npx wrangler secret put PROXY_API_TOKEN
```

Send that same value in the `Authorization` header:

```http
Authorization: Bearer <your-proxy-token>
```

`PROXY_API_TOKEN` is the bearer secret checked by the Worker. It is separate from `CLOUDFLARE_API_TOKEN`, the Cloudflare API token Wrangler uses to deploy the Worker. Do not send `CLOUDFLARE_API_TOKEN` to `/v1/chat/completions` or any other proxy endpoint.

For local development, run `npx wrangler dev`. The AI binding is remote, so inference requests run on Cloudflare and may incur charges.

## Examples

Set the deployed Worker URL and proxy token:

```bash
export OPENAI_BASE_URL="https://your-worker.workers.dev/v1"
export OPENAI_API_KEY="your-proxy-token"
```

Chat completion:

```bash
curl "$OPENAI_BASE_URL/chat/completions" \
  -H "Authorization: Bearer $OPENAI_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "@cf/meta/llama-3.1-8b-instruct",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

List available models:

```bash
curl "$OPENAI_BASE_URL/models" \
  -H "Authorization: Bearer $OPENAI_API_KEY"
```
