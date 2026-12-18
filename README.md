# NC-CF AI Proxy

A Cloudflare Workers proxy that translates OpenAI API calls to Cloudflare Workers AI, enabling Nextcloud Assistant to use Cloudflare's AI models.

## Features

- **OpenAI API Compatible** - Drop-in replacement for OpenAI API endpoints
- **Cloudflare Workers AI** - Leverage serverless GPU-powered AI models
- **Nextcloud Assistant Integration** - Direct integration with Nextcloud Assistant
- **Secure Authentication** - API token-based authentication
- **Multiple AI Models** - Support for various text generation and processing tasks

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
git clone https://github.com/yourusername/nc-cf_ai-proxy.git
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
- `API_KEY` - Your authentication API key (can be the same as API token)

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
name = "openai-proxy"
main = "src/index.js"
compatibility_date = "2024-01-01"

[ai]
binding = "AI"
```

### Environment Variables

Set these in your Cloudflare Worker settings:

- `CLOUDFLARE_API_TOKEN` - Your Cloudflare API token
- `API_KEY` - Authentication key for Nextcloud

## Nextcloud Assistant Setup

1. In Nextcloud Assistant settings, add a new AI provider
2. Configure with these settings:
   - **API URL:** `https://your-worker.workers.dev/v1/chat/completions`
   - **API Key:** Your Cloudflare API token
   - **Model:** `gpt-3.5-turbo`, `gpt-4`, `gpt-4-turbo`, or `gpt-4o`

## API Endpoints

### Chat Completions

```bash
curl -X POST https://your-worker.workers.dev/v1/chat/completions \
  -H "Authorization: Bearer YOUR_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt-4o",
    "messages": [
      {"role": "user", "content": "Hello!"}
    ]
  }'
```

### List Models

```bash
curl https://your-worker.workers.dev/v1/models \
  -H "Authorization: Bearer YOUR_API_KEY"
```

## Available Models

| Model | Description | Recommended Use Case |
|-------|-------------|----------------------|
| `gpt-6-luna` | Fast, efficient model for general chat and high-volume text tasks | General chat, simple queries, low-latency tasks |
| `claude-sonnet-5.5` | Best value for advanced chat, reasoning, and coding | Advanced reasoning, coding, complex document analysis |
| `gpt-6.1-terra` | Fast advanced model for visual reasoning and precise tasks | Visual reasoning, precise instructions, computer use |
| `gemini-4-hydrogen` | High-speed reasoning with agent and coding quality | Agentic workflows, fast coding, real-time tasks |
| `llama-3.3-70b` | High-performance Llama 3 instruct model (quantized for speed) | Open-source alternative, local-style inference, privacy-focused tasks |
| `mistral-small-3.1-24b` | Modern Mistral instruct model with enhanced vision | Vision-enabled tasks, general assistance, code review |
| `gemma-4-26b` | Google Gemma model for efficient, open-weight inference | Efficient inference, specialized lightweight tasks |
| `gemini-3.8-flash-lite-tts` | Fast, cost-efficient text-to-speech for multilingual support | Audio generation, voiceovers, TTS for apps |
| `claude-haiku-5.5` | Fast, cost-efficient model for summarization and extraction | Summarization, classification, data extraction, routing |
| `flux-3.1-image` | Professional text-to-image and editing model with layout control | Image generation, design, marketing assets |
| `gpt-image-2.6-sunburst` | OpenAI's most capable image generation and editing model | High-quality image creation and complex edits |
| `gemini-3.8-flash-tts` | Google's flagship text-to-speech model for expressive, natural speech | High-quality, expressive audio generation |
| `eleven-v3` | ElevenLabs' latest text-to-speech model for highly expressive, natural speech | Premium voice generation, audiobooks, creative projects |
| `tts-1-hd` | OpenAI's high-definition text-to-speech model producing higher quality audio | High-quality TTS for professional applications |
| `claude-fable-5.2` | Most capable model for demanding reasoning and long-horizon agentic work | Complex research, multi-step agent workflows, deep analysis |
| `gpt-6.3-astra` | OpenAI's most capable model for complex reasoning, coding, and document creation | Top-tier reasoning, long-context document generation |
| `qwen3.8-max` | 2.4T-parameter MoE flagship for professional-grade coding and autonomous work | Large-scale coding projects, autonomous agent tasks |
| `recraftv4-pro` | High-resolution, art-directed image model for print and production work | High-quality design, print-ready assets, branding |
| `seedream-5.5` | ByteDance's image generation model with native transparent backgrounds | PNG generation, logo creation, background removal |
| `grok-4.7` | Frontier reasoning model for coding, agentic tasks, and knowledge work | Advanced coding, knowledge work, tool integration |

## GitHub Actions Workflow

The repository includes an automated deployment workflow (`.github/workflows/deploy.yml`) that:

1. Triggers on push to `main` branch
2. Installs dependencies
3. Deploys to Clou
