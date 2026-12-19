# NC-CF AI Proxy

A Cloudflare Worker that provides an OpenAI-compatible API for Cloudflare Workers AI, so clients such as Nextcloud Assistant and LocalAI can discover models and send chat-completion requests. Inference can optionally pass through a Cloudflare AI Gateway.

## Supported endpoints

- `GET /v1/models` - Queries Cloudflare's Workers AI model search API and returns non-experimental text-generation models in OpenAI's model-list format.
- `POST /v1/chat/completions` - Runs the supplied `@cf/...` model ID through the Workers AI binding and returns an OpenAI-compatible chat completion. `stream: true` translates Workers AI stream events into OpenAI-compatible SSE chunks.
- `OPTIONS` - CORS preflight.

Model IDs are the actual Workers AI IDs returned by Cloudflare; the proxy does not invent aliases or silently fall back to another model. The `/v1/models` catalog is limited to text-generation models because this proxy's OpenAI-compatible inference endpoint is chat completions.

## Prerequisites

- Cloudflare account with Workers AI enabled
- Cloudflare account ID
- Cloudflare API token with **Workers AI Metadata Read** permission for the runtime model catalog
- Cloudflare API token with permission to deploy Workers for automated deployment
- Node.js 18+ for tests

## Configure the Worker

Create these Worker secrets:

```bash
npx wrangler secret put PROXY_API_KEY
npx wrangler secret put CLOUDFLARE_AI_CATALOG_TOKEN
npx wrangler secret put CLOUDFLARE_ACCOUNT_ID
```

`PROXY_API_KEY` is the bearer token configured in client applications. `CLOUDFLARE_AI_CATALOG_TOKEN` is a separate, read-only Cloudflare token used only to fetch the model list; do not share it with clients.

To route inference through AI Gateway, also configure:

```bash
npx wrangler secret put AI_GATEWAY_ID
```

Use the Gateway ID from the same Cloudflare account as the Worker. If it is omitted, requests run directly through the Workers AI binding. Set `AI_GATEWAY_SKIP_CACHE=true` as a Worker variable if requests should bypass Gateway caching.

`wrangler.toml` already declares the Workers AI binding:

```toml
[ai]
binding = "AI"
```

## Configure clients

Use your Worker URL as the OpenAI API base URL, ending in `/v1`. The API key is the value of `PROXY_API_KEY`. For clients that ask for a model, select one returned by `GET /v1/models` (for example, `@cf/meta/llama-3.1-8b-instruct`).

Example model discovery:

```bash
curl https://your-worker.workers.dev/v1/models \
  -H "Authorization: Bearer $PROXY_API_KEY"
```

Example chat completion:

```bash
curl https://your-worker.workers.dev/v1/chat/completions \
  -H "Authorization: Bearer $PROXY_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "@cf/meta/llama-3.1-8b-instruct",
    "messages": [
      {"role": "user", "content": "Hello!"}
    ]
  }'
```

For Nextcloud Assistant, configure the API URL as `https://your-worker.workers.dev/v1/chat/completions`, use `PROXY_API_KEY`, and choose a model listed by the Worker's `/v1/models` endpoint.

For OpenAPI-based clients such as openapi-tui, load [`openapi.json`](./openapi.json). Update its server variable (`worker`) to your deployed Worker subdomain, then provide `PROXY_API_KEY` as the bearer token.

## Deploy

The GitHub Actions workflow deploys on pushes and pull requests targeting `main`. Configure repository secrets `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` for Wrangler deployment. These are separate from the Worker runtime secrets described above.

Run the test suite locally with:

```bash
node --test
```

## Cloudflare API references

- [Workers AI model search API](https://developers.cloudflare.com/api/resources/ai/subresources/models/methods/search/)
- [Workers AI bindings](https://developers.cloudflare.com/workers-ai/configuration/bindings/)
- [AI Gateway Workers AI integration](https://developers.cloudflare.com/ai-gateway/usage/providers/workersai/)
