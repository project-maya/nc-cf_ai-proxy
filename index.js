export default {
  async fetch(request, env) {
    // 1. Extract and Verify API Token
    const authHeader = request.headers.get('Authorization');
    
    if (!authHeader || !authHeader.startsWith('Bearer ')) {
      return new Response(JSON.stringify({
        error: { message: 'Missing API token', type: 'authentication_error' }
      }), { 
        status: 401,
        headers: { 'Content-Type': 'application/json' }
      });
    }
    
    const providedToken = authHeader.replace('Bearer ', '');
    const expectedToken = env.CLOUDFLARE_API_TOKEN; // Set in Worker settings
    
    if (providedToken !== expectedToken) {
      return new Response(JSON.stringify({
        error: { message: 'Invalid API token', type: 'authentication_error' }
      }), { 
        status: 401,
        headers: { 'Content-Type': 'application/json' }
      });
    }

    // 2. Handle CORS Preflight
    if (request.method === 'OPTIONS') {
      return new Response(null, {
        headers: {
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Allow-Methods': 'POST, OPTIONS',
          'Access-Control-Allow-Headers': 'Content-Type, Authorization',
        }
      });
    }

    const url = new URL(request.url);
    
    // 3. Handle Models List Endpoint
    if (url.pathname === '/v1/models') {
      return new Response(JSON.stringify({
        object: 'list',
        data: [
          // Core LLMs
          { id: 'gpt-6-luna', object: 'model', owned_by: 'cloudflare', description: 'Fast, efficient model for general chat' },
          { id: 'claude-sonnet-5.5', object: 'model', owned_by: 'cloudflare', description: 'Best value for advanced reasoning and coding' },
          { id: 'gpt-6.1-terra', object: 'model', owned_by: 'cloudflare', description: 'Fast advanced model for visual reasoning' },
          { id: 'gemini-4-hydrogen', object: 'model', owned_by: 'cloudflare', description: 'High-speed reasoning with agent quality' },
          { id: 'claude-haiku-5.5', object: 'model', owned_by: 'cloudflare', description: 'Fast summarization and extraction' },
          
          // Open Source / Local-style
          { id: 'llama-3.3-70b', object: 'model', owned_by: 'cloudflare', description: 'High-performance Llama 3 instruct' },
          { id: 'mistral-small-3.1-24b', object: 'model', owned_by: 'cloudflare', description: 'Modern Mistral with vision' },
          { id: 'gemma-4-26b', object: 'model', owned_by: 'cloudflare', description: 'Efficient Google Gemma model' },
          
          // TTS (Text-to-Speech)
          { id: 'gemini-3.8-flash-tts', object: 'model', owned_by: 'cloudflare', description: 'Flagship expressive text-to-speech' },
          { id: 'gemini-3.8-flash-lite-tts', object: 'model', owned_by: 'cloudflare', description: 'Fast, cost-efficient text-to-speech' },
          { id: 'eleven-v3', object: 'model', owned_by: 'cloudflare', description: 'Highly expressive natural speech' },
          
          // Image Generation
          { id: 'flux-3.1-image', object: 'model', owned_by: 'cloudflare', description: 'Professional text-to-image generation' },
          { id: 'gpt-image-2.6-sunburst', object: 'model', owned_by: 'cloudflare', description: 'OpenAI most capable image generation' },
          { id: 'recraftv4-pro', object: 'model', owned_by: 'cloudflare', description: 'High-res art-directed images' },
          { id: 'seedream-5.5', object: 'model', owned_by: 'cloudflare', description: 'Image gen with transparent backgrounds' }
        ]
      }), {
        headers: { 
          'Content-Type': 'application/json',
          'Access-Control-Allow-Origin': '*'
        }
      });
    }
    
    // 4. Handle Chat Completions
    if (url.pathname === '/v1/chat/completions') {
      try {
        const body = await request.json();
        const userModel = body.model || 'claude-sonnet-5.5';
        
        // Map client-facing model names to Workers AI internal model IDs
        const modelMap = {
          // Core LLMs
          'gpt-6-luna': '@cf/openai/gpt-6-luna',
          'claude-sonnet-5.5': '@anthropic/claude-sonnet-5.5',
          'gpt-6.1-terra': '@cf/openai/gpt-6.1-terra',
          'gemini-4-hydrogen': '@cf/google/gemini-4-hydrogen',
          'claude-haiku-5.5': '@anthropic/claude-haiku-5.5',
          'claude-opus-5.5': '@anthropic/claude-opus-5.5',
          'gpt-6.3-astra': '@cf/openai/gpt-6.3-astra',
          
          // Open Source
          'llama-3.3-70b': '@cf/meta/llama-3.3-70b-instruct',
          'mistral-small-3.1-24b': '@cf/mistral/mistral-small-3.1-24b-instruct',
          'gemma-4-26b': '@cf/google/gemma-4-26b-it',
          'qwen3.8-max': '@cf/qwen/qwen3.8-max',
          
          // TTS Models (Special Handling)
          'gemini-3.8-flash-tts': '@cf/google/gemini-3.8-flash-tts',
          'gemini-3.8-flash-lite-tts': '@cf/google/gemini-3.8-flash-lite-tts',
          'eleven-v3': '@cf/elevenlabs/eleven-v3',
          
          // Image Models (Special Handling)
          'flux-3.1-image': '@cf/black-forest-labs/flux-3.1-image',
          'gpt-image-2.6-sunburst': '@cf/openai/gpt-image-2.6-sunburst',
          'recraftv4-pro': '@cf/recraft/recraftv4-pro',
          'seedream-5.5': '@cf/bytedance/seedream-5.5'
        };
        
        const workerModel = modelMap[userModel] || '@cf/openai/gpt-6-luna';
        
        // Check if it's a TTS request
        if (workerModel.includes('tts') || workerModel.includes('eleven')) {
          return await handleTTS(body, env, workerModel);
        }
        
        // Check if it's an Image request
        if (workerModel.includes('image') || workerModel.includes('flux') || workerModel.includes('recraft') || workerModel.includes('seedream')) {
          return await handleImageGeneration(body, env, workerModel);
        }

        // Standard Chat/LLM Request
        const aiResponse = await env.AI.run(workerModel, {
          messages: body.messages,
          stream: body.stream || false,
          max_tokens: body.max_tokens || 4096,
          temperature: body.temperature || 0.7,
          // Pass through tool definitions if present for function calling
          tools: body.tools || null
        });
        
        // Transform to OpenAI format
        // Note: Workers AI LLM responses vary slightly by provider. 
        // We normalize them to standard OpenAI chat completion format.
        
        let content = '';
        if (aiResponse) {
          // Try common response structures
          content = aiResponse.choices?.[0]?.message?.content || 
                    aiResponse.response || 
                    aiResponse.result?.response || 
                    '';
        }

        return new Response(JSON.stringify({
          id: `chatcmpl-${Date.now()}`,
          object: 'chat.completion',
          created: Math.floor(Date.now() / 1000),
          model: userModel,
          choices: [{
            index: 0,
            message: {
              role: 'assistant',
              content: content
            },
            finish_reason: 'stop'
          }],
          usage: {
            prompt_tokens: 0, // AI doesn't always return token counts in this wrapper
            completion_tokens: 0,
            total_tokens: 0
          }
        }), {
          headers: {
            'Content-Type': 'application/json',
            'Access-Control-Allow-Origin': '*'
          }
        });
        
      } catch (error) {
        console.error('Error processing chat:', error);
        return new Response(JSON.stringify({
          error: {
            message: error.message,
            type: 'server_error'
          }
        }), {
          status: 500,
          headers: { 'Content-Type': 'application/json' }
        });
      }
    }
    
    return new Response('Not found', { status: 404 });
  }
};

// Helper: Handle TTS Generation
async function handleTTS(body, env, workerModel) {
  // TTS models usually expect a "text" field, not "messages"
  // We extract text from the last user message or a specific 'text' field
  let textToSpeak = '';
  
  if (body.messages) {
    const lastMsg = body.messages[body.messages.length - 1];
    textToSpeak = lastMsg.content || '';
  } else if (body.text) {
    textToSpeak = body.text;
  }

  if (!textToSpeak) {
    return new Response(JSON.stringify({
      error: { message: 'No text provided for TTS', type: 'invalid_request_error' }
    }), { status: 400, headers: { 'Content-Type': 'application/json' } });
  }

  try {
    // Run the TTS model
    const audioResponse = await env.AI.run(workerModel, {
      text: textToSpeak
    });

    // AI TTS models usually return base64 audio or a URL
    // We return a blob or base64 string. For OpenAI compatibility, we might return a data URI or base64.
    // Here we return the raw result which might be base64 or a blob depending on the specific AI model
    
    return new Response(JSON.stringify({
      id: `tts-${Date.now()}`,
      object: 'audio',
      model: body.model,
      data: audioResponse // Depending on the model, this might be base64 string or blob
    }), {
      headers: {
        'Content-Type': 'application/json',
        'Access-Control-Allow-Origin': '*'
      }
    });
  } catch (error) {
    return new Response(JSON.stringify({
      error: { message: error.message, type: 'server_error' }
    }), { status: 500, headers: { 'Content-Type': 'application/json' } });
  }
}

// Helper: Handle Image Generation
async function handleImageGeneration(body, env, workerModel) {
  // Image models usually expect a "prompt"
  let prompt = '';
  
  if (body.messages) {
    const lastMsg = body.messages[body.messages.length - 1];
    prompt = lastMsg.content || '';
  } else if (body.prompt) {
    prompt = body.prompt;
  }

  if (!prompt) {
    return new Response(JSON.stringify({
      error: { message: 'No prompt provided for image generation', type: 'invalid_request_error' }
    }), { status: 400, headers: { 'Content-Type': 'application/json' } });
  }

  try {
    // Run the image model
    const imageResponse = await env.AI.run(workerModel, {
      prompt: prompt,
      width: body.width || 1024,
      height: body.height || 1024,
      // Pass additional params if needed
      ...body
    });

    // AI Image models usually return a URL or base64 image data
    // We return a structure compatible with image generation endpoints
    
    return new Response(JSON.stringify({
      created: Math.floor(Date.now() / 1000),
      data: [{
        url: imageResponse.url || imageResponse.image_url || '', // Adjust based on specific model output
        b64_json: imageResponse.b64_json || '' // Adjust based on specific model output
      }]
    }), {
      headers: {
        'Content-Type': 'application/json',
        'Access-Control-Allow-Origin': '*'
      }
    });
  } catch (error) {
    console.error('Error generating image:', error);
    return new Response(JSON.stringify({
      error: { message: error.message, type: 'server_error' }
    }), { status: 500, headers: { 'Content-Type': 'application/json' } });
  }
}
