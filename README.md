# NC-CF AI Proxy

A Cloudflare Workers proxy that translates OpenAI API calls to Cloudflare Workers AI, enabling Nextcloud Assistant to use Cloudflare's AI models.

## Features

- **OpenAI API Compatible** - Drop-in replacement for OpenAI API endpoints
- **Cloudflare Workers AI** - Leverage serverless GPU-powered AI models
- **Nextcloud Assistant Integration** - Direct integration with Nextcloud Assistant
- **Secure Authentication** - API token-based authentication
- **Multiple AI Models** - Support for various text generation and processing tasks

## Architecture

```mermaid
flowchart TB
    NC["Nextcloud Assistant"]
    GH["GitHub Actions"]
    CF["Cloudflare Workers"]
    AUTH["Bearer token verification"]
    ROUTER["Path and method router"]
    MODELS["GET /v1/models"]
    CHAT["POST /v1/chat/completions"]
    MAP["Client model to Workers AI model mapping"]
    LLM["Standard LLM handler"]
    TTS["TTS handler"]
    IMAGE["Image generation handler"]
    AI["Cloudflare Workers AI binding"]
    LOGS["Cloudflare observability logs"]

    GH -->|"Deploy main branch"| CF
    NC -->|"OpenAI-compatible HTTP request"| CF
    CF --> AUTH
    AUTH -->|"Valid bearer token"| ROUTER
    ROUTER -->|"GET /v1/models"| MODELS
    ROUTER -->|"POST /v1/chat/completions"| CHAT
    ROUTER -->|"OPTIONS preflight"| CORS["CORS preflight response"]
    CORS --> NC
    CHAT --> MAP
    MAP -->|"LLM model"| LLM
    MAP -->|"TTS model"| TTS
    MAP -->|"Image model"| IMAGE
    LLM -->|"env.AI.run()"| AI
    TTS -->|"env.AI.run()"| AI
    IMAGE -->|"env.AI.run()"| AI
    AI -->|"AI provider result"| LLM
    AI -->|"Audio result"| TTS
    AI -->|"Image result"| IMAGE
    LLM -->|"OpenAI chat.completion JSON"| NC
    TTS -->|"Audio JSON response"| NC
    IMAGE -->|"Image JSON response"| NC
    MODELS -->|"OpenAI model list JSON"| NC
    CF --> LOGS
```

## Request Flow

```mermaid
flowchart TD
    START(["Incoming HTTP request"]) --> AUTH_HEADER{"Bearer Authorization header present?"}
    AUTH_HEADER -->|"No"| UNAUTH["401 Missing API token"]
    UNAUTH --> END_ERROR(["Return authentication error JSON"])

    AUTH_HEADER -->|"Yes"| TOKEN{"Token matches CLOUDFLARE_API_TOKEN?"}
    TOKEN -->|"No"| INVALID["401 Invalid API token"]
    INVALID --> END_ERROR

    TOKEN -->|"Yes"| OPTIONS_CHECK{"OPTIONS preflight?"}
    OPTIONS_CHECK -->|"Yes"| CORS["Return CORS headers"]
    CORS --> END_OPTIONS(["Return empty CORS response"])
    OPTIONS_CHECK -->|"No"| ROUTE{"Request path"}
    ROUTE -->|"GET /v1/models"| MODELS["Build OpenAI-compatible model list"]
    MODELS --> MODELS_RESPONSE(["Return 200 model list JSON"])

    ROUTE -->|"POST /v1/chat/completions"| PARSE["Parse JSON request body"]
    PARSE --> MODEL["Select requested model or default"]
    MODEL --> MAP["Map public model name to Workers AI model ID"]
    MAP --> KIND{"Model type"}

    KIND -->|"TTS"| TTS_TEXT["Extract text from the last message or text field"]
    TTS_TEXT --> TTS_CHECK{"Text provided?"}
    TTS_CHECK -->|"No"| BAD_TEXT["400 No text provided"]
    BAD_TEXT --> END_ERROR
    TTS_CHECK -->|"Yes"| TTS_RUN["Call env.AI.run() with text"]
    TTS_RUN --> TTS_RESPONSE(["Return 200 audio JSON"])

    KIND -->|"Image"| IMAGE_PROMPT["Extract prompt from the last message or prompt field"]
    IMAGE_PROMPT --> IMAGE_CHECK{"Prompt provided?"}
    IMAGE_CHECK -->|"No"| BAD_IMAGE["400 No prompt provided"]
    BAD_IMAGE --> END_ERROR
    IMAGE_CHECK -->|"Yes"| IMAGE_RUN["Call env.AI.run() with prompt and dimensions"]
    IMAGE_RUN --> IMAGE_RESPONSE(["Return 200 image JSON"])

    KIND -->|"LLM"| LLM_PARAMS["Extract messages, stream, tokens, temperature, and tools"]
    LLM_PARAMS --> LLM_RUN["Call env.AI.run()"]
    LLM_RUN --> NORMALIZE["Normalize provider output to OpenAI chat completion format"]
    NORMALIZE --> CHAT_RESPONSE(["Return 200 chat completion JSON"])

    ROUTE -->|"Other path"| NOT_FOUND["404 Not found"]
    NOT_FOUND --> END_ERROR

    TTS_RUN -->|"Provider error"| SERVER_ERROR["500 server error JSON"]
    IMAGE_RUN -->|"Provider error"| SERVER_ERROR
    LLM_RUN -->|"Provider or parsing error"| SERVER_ERROR
    SERVER_ERROR --> END_ERROR
```

## Supported Tasks

- Free text prompt
- Extract topics
- Generate headlines
- Summarize text
- Chat conversations
- Translate text
- Reformulate text
- Context writing
- Emoji generation
- Change tone
- Proofreading
- Context chat
- Context chat search

## Prerequisites

- Cloudflare account with Workers enabled
- Cloudflare API token with Worker permissions
- Cloudflare Account ID
- Node.js 18+
- GitHub account (for deployment)

## Setup Instructions

### 1. Clone the Repository

```bash
git clone https://github.com/project-maya/nc-cf_ai-proxy.git
cd nc-cf_ai-proxy
```

### 2. Install Dependencies

```bash
npm install
```

### 3. Get Your Cloudflare Credentials

1. Log in to [Cloudflare Dashboard](https://dash.cloudflare.com)
2. Navigate to Workers section
3. Copy your **Account ID** (32-character hexadecimal string)
4. Create an API token with Worker permissions

### 4. Configure GitHub Secrets

In your GitHub repository settings, add these secrets:

- `CLOUDFLARE_ACCOUNT_ID` - Your Cloudflare Account ID
- `CLOUDFLARE_API_TOKEN` - Your Cloudflare API token

### 5. Deploy

Push to the `main` branch to trigger automatic deployment via GitHub Actions:

```bash
git add .
git commit -m "Initial commit"
git push origin main
```

The GitHub Actions workflow will automatically deploy your Worker to Cloudflare.

## Configuration

### wrangler.toml

```toml
name = "ncproxy"
main = "index.js"
compatibility_date = "2024-01-01"

[ai]
binding = "AI"

[observability.logs]
enabled = true
invocation_logs = true
persist = true
```

### Environment Variables

Set the runtime bearer token on the deployed Worker:

- `CLOUDFLARE_API_TOKEN` - The API key Nextcloud sends in the `Authorization` header

```bash
npx wrangler secret put CLOUDFLARE_API_TOKEN
```

## Nextcloud Assistant Setup

1. In Nextcloud Assistant settings, add a new AI provider
2. Configure with these settings:
   - **API URL:** `https://your-worker.workers.dev/v1/chat/completions`
   - **API Key:** The value assigned to `CLOUDFLARE_API_TOKEN`
   - **Model:** `claude-sonnet-5.5` or another model listed by `/v1/models`

## API Endpoints

### Chat Completions

```bash
curl -X POST https://your-worker.workers.dev/v1/chat/completions \
  -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "claude-sonnet-5.5",
    "messages": [
      {"role": "user", "content": "Hello!"}
    ]
  }'
```

### List Models

```bash
curl https://your-worker.workers.dev/v1/models \
  -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN"
```

## Available Models

The following model IDs are returned by `GET /v1/models`:

| Model | Description | Recommended Use Case |
|-------|-------------|----------------------|
| `gpt-6-luna` | Fast, efficient model for general chat and high-volume text tasks | General chat, simple queries, low-latency tasks |
| `claude-sonnet-5.5` | Best value for advanced chat, reasoning, and coding | Advanced reasoning, coding, complex document analysis |
| `gpt-6.1-terra` | Fast advanced model for visual reasoning and precise tasks | Visual reasoning, precise instructions, computer use |
| `gemini-4-hydrogen` | High-speed reasoning with agent and coding quality | Agentic workflows, fast coding, real-time tasks |
| `claude-haiku-5.5` | Fast, cost-efficient model for summarization and extraction | Summarization, classification, data extraction, routing |
| `llama-3.3-70b` | High-performance Llama 3 instruct model (quantized for speed) | Open-source alternative, local-style inference, privacy-focused tasks |
| `mistral-small-3.1-24b` | Modern Mistral instruct model with enhanced vision | Vision-enabled tasks, general assistance, code review |
| `gemma-4-26b` | Google Gemma model for efficient, open-weight inference | Efficient inference, specialized lightweight tasks |
| `gemini-3.8-flash-tts` | Google's flagship text-to-speech model for expressive, natural speech | High-quality, expressive audio generation |
| `gemini-3.8-flash-lite-tts` | Fast, cost-efficient text-to-speech for multilingual support | Audio generation, voiceovers, TTS for apps |
| `eleven-v3` | ElevenLabs' latest text-to-speech model for highly expressive, natural speech | Premium voice generation, audiobooks, creative projects |
| `flux-3.1-image` | Professional text-to-image and editing model with layout control | Image generation, design, marketing assets |
| `gpt-image-2.6-sunburst` | OpenAI's most capable image generation and editing model | High-quality image creation and complex edits |
| `recraftv4-pro` | High-resolution, art-directed image model for print and production work | High-quality design, print-ready assets, branding |
| `seedream-5.5` | ByteDance's image generation model with native transparent backgrounds | PNG generation, logo creation, background removal |

The chat-completion handler also maps these additional IDs:

| Model | Internal model |
|-------|----------------|
| `claude-opus-5.5` | `@anthropic/claude-opus-5.5` |
| `gpt-6.3-astra` | `@cf/openai/gpt-6.3-astra` |
| `qwen3.8-max` | `@cf/qwen/qwen3.8-max` |

An unknown model ID falls back to `gpt-6-luna`.

## GitHub Actions Workflow

The repository includes an automated deployment workflow (`.github/workflows/deploy.yml`) that:

1. Runs for pushes to `main` and pull requests targeting `main`
2. Installs dependencies
3. Deploys the Worker to Cloudflare using `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN`
