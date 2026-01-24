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

| Model | Description |
|-------|-------------|
| `gpt-3.5-turbo` | General chat and text tasks |
| `gpt-4` | Advanced chat and reasoning |
| `gpt-4-turbo` | Fast advanced model |
| `gpt-4o` | Latest model with enhanced capabilities |
| `llama-2-7b` | Llama 2 chat model |
| `llama-3-8b` | Llama 3 instruct model |
| `mistral-7b` | Mistral instruct model |
| `gemma-7b` | Google Gemma model |
| `translation` | Specialized translation model |
| `summarize` | Specialized summarization model |

## Limitations

- **No Audio/Speech Generation** - Workers AI doesn't support text-to-speech
- **No Image/Sticker Generation** - Limited image generation capabilities
- **Limited Tool Calling** - Basic support only, not full OpenAI function calling

## GitHub Actions Workflow

The repository includes an automated deployment workflow (`.github/workflows/deploy.yml`) that:

1. Triggers on push to `main` branch
2. Installs dependencies
3. Deploys to Clou
