export default {
  async fetch(request, env) {
    // Extract the API token from the Authorization header
    const authHeader = request.headers.get('Authorization');
    
    // Verify the token against your Cloudflare API token
    const expectedToken = env.CLOUDFLARE_API_TOKEN; // Set in Worker settings
    
    if (!authHeader || !authHeader.startsWith('Bearer ')) {
      return new Response(JSON.stringify({
        error: { message: 'Missing API token', type: 'authentication_error' }
      }), { 
        status: 401,
        headers: { 'Content-Type': 'application/json' }
      });
    }
    
    const providedToken = authHeader.replace('Bearer ', '');
    
    if (providedToken !== expectedToken) {
      return new Response(JSON.stringify({
        error: { message: 'Invalid API token', type: 'authentication_error' }
      }), { 
        status: 401,
        headers: { 'Content-Type': 'application/json' }
      });
    }

    // Handle CORS preflight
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
    
    // Handle chat completions endpoint
    if (url.pathname === '/v1/chat/completions') {
      try {
        const body = await request.json();
        
        // Model mapping with task-specific models
        const modelMap = {
          'gpt-3.5-turbo': '@cf/meta/llama-3-8b-instruct',
          'gpt-4': '@cf/meta/llama-3-8b-instruct',
          'gpt-4-turbo': '@cf/qwen/qwen1.5-14b-chat-awq',
          'gpt-4o': '@cf/meta/llama-3.1-8b-instruct',
          
          // Translation models
          'translation': '@cf/meta/m2m100-1.2b',
          
          // Summarization
          'summarize': '@cf/facebook/bart-large-cnn',
          
          // Text generation variants
          'llama-2-7b': '@cf/meta/llama-2-7b-chat-int8',
          'llama-3-8b': '@cf/meta/llama-3-8b-instruct',
          'mistral-7b': '@cf/mistral/mistral-7b-instruct-v0.1',
          'gemma-7b': '@cf/google/gemma-7b-it',
        };
        
        const workerModel = modelMap[body.model] || '@cf/meta/llama-3-8b-instruct';
        
        // Call Workers AI
        const aiResponse = await env.AI.run(workerModel, {
          messages: body.messages,
          stream: false,
          max_tokens: body.max_tokens || 2048,
          temperature: body.temperature || 0.7
        });
        
        // Transform to OpenAI format
        return new Response(JSON.stringify({
          id: `chatcmpl-${Date.now()}`,
          object: 'chat.completion',
          created: Math.floor(Date.now() / 1000),
          model: body.model,
          choices: [{
            index: 0,
            message: {
              role: 'assistant',
              content: aiResponse.response || aiResponse.result?.response || ''
            },
            finish_reason: 'stop'
          }],
          usage: {
            prompt_tokens: 0,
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
        return new Response(JSON.stringify({
          error: {
            message: error.message,
            type: 'invalid_request_error'
          }
        }), {
          status: 500,
          headers: { 'Content-Type': 'application/json' }
        });
      }
    }
    
    // Handle models list endpoint
    if (url.pathname === '/v1/models') {
      return new Response(JSON.stringify({
        object: 'list',
        data: [
          { id: 'gpt-3.5-turbo', object: 'model', owned_by: 'cloudflare', description: 'General chat and text tasks' },
          { id: 'gpt-4', object: 'model', owned_by: 'cloudflare', description: 'Advanced chat and reasoning' },
          { id: 'gpt-4-turbo', object: 'model', owned_by: 'cloudflare', description: 'Fast advanced model' },
          { id: 'gpt-4o', object: 'model', owned_by: 'cloudflare', description: 'Latest model' },
          { id: 'translation', object: 'model', owned_by: 'cloudflare', description: 'Translation tasks' },
          { id: 'summarize', object: 'model', owned_by: 'cloudflare', description: 'Text summarization' },
          { id: 'llama-2-7b', object: 'model', owned_by: 'cloudflare', description: 'Llama 2 chat' },
          { id: 'llama-3-8b', object: 'model', owned_by: 'cloudflare', description: 'Llama 3 instruct' },
          { id: 'mistral-7b', object: 'model', owned_by: 'cloudflare', description: 'Mistral instruct' },
          { id: 'gemma-7b', object: 'model', owned_by: 'cloudflare', description: 'Google Gemma' }
        ]
      }), {
        headers: { 
          'Content-Type': 'application/json',
          'Access-Control-Allow-Origin': '*'
        }
      });
    }
    
    return new Response('Not found', { status: 404 });
  }
};
