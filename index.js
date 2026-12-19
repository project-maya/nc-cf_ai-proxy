const JSON_HEADERS = {
  'Content-Type': 'application/json',
  'Access-Control-Allow-Origin': '*'
};

function jsonResponse(body, status = 200, headers = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { ...JSON_HEADERS, ...headers }
  });
}

function errorResponse(message, type, status, code) {
  return jsonResponse({
    error: {
      message,
      type,
      ...(code ? { code } : {})
    }
  }, status);
}

function modelIdentifier(model) {
  for (const value of [model?.name, model?.model_id, model?.id]) {
    if (typeof value === 'string' && value.startsWith('@cf/')) {
      return value;
    }
  }
  return null;
}

async function getWorkersAIModels(env) {
  if (!env.CLOUDFLARE_ACCOUNT_ID || !env.CLOUDFLARE_AI_CATALOG_TOKEN) {
    throw new Error('Model catalog is not configured. Set CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_AI_CATALOG_TOKEN.');
  }

  const models = new Map();
  const perPage = 100;

  for (let page = 1; ; page += 1) {
    const url = new URL(
      `https://api.cloudflare.com/client/v4/accounts/${encodeURIComponent(env.CLOUDFLARE_ACCOUNT_ID)}/ai/models/search`
    );
    url.searchParams.set('task', 'Text Generation');
    url.searchParams.set('hide_experimental', 'true');
    url.searchParams.set('per_page', String(perPage));
    url.searchParams.set('page', String(page));

    const response = await fetch(url, {
      headers: { Authorization: `Bearer ${env.CLOUDFLARE_AI_CATALOG_TOKEN}` }
    });

    let payload;
    try {
      payload = await response.json();
    } catch {
      throw new Error(`Cloudflare model catalog returned invalid JSON (HTTP ${response.status}).`);
    }

    if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {
      throw new Error('Cloudflare model catalog returned an unexpected response.');
    }

    if (!response.ok || payload.success === false) {
      const message = Array.isArray(payload.errors)
        ? payload.errors.map((error) => error?.message).filter(Boolean).join('; ')
        : '';
      throw new Error(message || `Cloudflare model catalog request failed (HTTP ${response.status}).`);
    }

    const results = Array.isArray(payload.result)
      ? payload.result
      : Array.isArray(payload.data)
        ? payload.data
        : null;

    if (!results) {
      throw new Error('Cloudflare model catalog returned an unexpected response.');
    }

    for (const model of results) {
      const id = modelIdentifier(model);
      if (id) {
        models.set(id, {
          id,
          object: 'model',
          created: 0,
          owned_by: 'cloudflare'
        });
      }
    }

    if (results.length < perPage) {
      break;
    }
  }

  return [...models.values()].sort((left, right) => left.id.localeCompare(right.id));
}

function getGatewayOptions(env) {
  if (!env.AI_GATEWAY_ID) {
    return undefined;
  }

  const gateway = { id: env.AI_GATEWAY_ID };
  if (env.AI_GATEWAY_SKIP_CACHE === 'true') {
    gateway.skipCache = true;
  }

  return { gateway };
}

function openAICompletion(aiResponse, model) {
  const choice = aiResponse?.choices?.[0];
  const message = choice?.message ?? (
    typeof aiResponse?.response === 'string'
      ? { role: 'assistant', content: aiResponse.response }
      : null
  );

  if (!message) {
    throw new Error('Workers AI returned an unsupported chat completion response.');
  }

  return {
    id: aiResponse.id || `chatcmpl-${Date.now()}-${Math.random().toString(36).slice(2)}`,
    object: 'chat.completion',
    created: aiResponse.created || Math.floor(Date.now() / 1000),
    model,
    choices: [{
      index: choice?.index ?? 0,
      message,
      finish_reason: choice?.finish_reason ?? 'stop'
    }],
    usage: aiResponse.usage ?? {
      prompt_tokens: 0,
      completion_tokens: 0,
      total_tokens: 0
    }
  };
}

function openAIStream(stream, model) {
  const reader = stream.getReader();
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const id = `chatcmpl-${Date.now()}-${Math.random().toString(36).slice(2)}`;
  const created = Math.floor(Date.now() / 1000);
  let buffer = '';
  let finished = false;
  let started = false;
  let finishReason = 'stop';

  function formatChunk(delta, finishReason = null) {
    return `data: ${JSON.stringify({
      id,
      object: 'chat.completion.chunk',
      created,
      model,
      choices: [{ index: 0, delta, finish_reason: finishReason }]
    })}\n\n`;
  }

  return new ReadableStream({
    async pull(controller) {
      try {
        while (!finished) {
          const { value, done } = await reader.read();
          if (done) {
            buffer += decoder.decode();
            if (buffer.trim()) {
              await processEvents(buffer, controller);
              buffer = '';
            }
            if (!started) {
              controller.enqueue(encoder.encode(formatChunk({ role: 'assistant' })));
              started = true;
            }
            controller.enqueue(encoder.encode(formatChunk({}, finishReason)));
            controller.enqueue(encoder.encode('data: [DONE]\n\n'));
            finished = true;
            controller.close();
            return;
          }

          buffer += decoder.decode(value, { stream: true });
          let boundary;
          while ((boundary = buffer.search(/\r?\n\r?\n/)) !== -1) {
            const event = buffer.slice(0, boundary);
            const delimiter = buffer.slice(boundary).match(/^\r?\n\r?\n/)[0];
            buffer = buffer.slice(boundary + delimiter.length);
            await processEvents(event, controller);
          }
        }
      } catch (error) {
        finished = true;
        controller.error(error);
        await reader.cancel(error);
      }
    },
    async cancel(reason) {
      finished = true;
      await reader.cancel(reason);
    }
  });

  async function processEvents(events, controller) {
    const data = events
      .split(/\r?\n/)
      .filter((line) => line.startsWith('data:'))
      .map((line) => line.slice(5).trimStart())
      .join('\n');

    if (!data || data === '[DONE]') {
      return;
    }

    const payload = JSON.parse(data);
    if (payload.error) {
      throw new Error(payload.error.message || 'Workers AI returned a streaming error.');
    }

    if (!started) {
      controller.enqueue(encoder.encode(formatChunk({ role: 'assistant' })));
      started = true;
    }

    const upstreamChoice = payload.choices?.[0];
    if (upstreamChoice?.finish_reason) {
      finishReason = upstreamChoice.finish_reason;
    }

    const upstreamDelta = upstreamChoice?.delta;
    if (upstreamDelta && typeof upstreamDelta === 'object') {
      if (!started && upstreamDelta.role !== 'assistant') {
        controller.enqueue(encoder.encode(formatChunk({ role: 'assistant' })));
      }
      started = true;
      if (Object.keys(upstreamDelta).length > 0) {
        controller.enqueue(encoder.encode(formatChunk(upstreamDelta)));
      }
      return;
    }

    const content = typeof payload.response === 'string'
      ? payload.response
      : typeof upstreamChoice?.message?.content === 'string'
        ? upstreamChoice.message.content
        : null;
    if (content !== null) {
      controller.enqueue(encoder.encode(formatChunk({ content })));
    }
  }
}

export default {
  async fetch(request, env) {
    if (request.method === 'OPTIONS') {
      return new Response(null, {
        headers: {
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
          'Access-Control-Allow-Headers': 'Content-Type, Authorization'
        }
      });
    }

    const url = new URL(request.url);
    const isModelsRoute = url.pathname === '/v1/models' && request.method === 'GET';
    const isChatRoute = url.pathname === '/v1/chat/completions' && request.method === 'POST';

    if (!isModelsRoute && !isChatRoute) {
      return errorResponse('Not found', 'invalid_request_error', 404, 'not_found');
    }

    const expectedToken = env.PROXY_API_KEY;
    if (!expectedToken) {
      return errorResponse('The proxy API key is not configured.', 'server_error', 500);
    }

    const authHeader = request.headers.get('Authorization') || '';
    const providedToken = authHeader.startsWith('Bearer ')
      ? authHeader.slice('Bearer '.length).trim()
      : '';
    if (!providedToken || providedToken !== expectedToken) {
      return errorResponse('Invalid or missing API key.', 'authentication_error', 401, 'invalid_api_key');
    }

    if (isModelsRoute) {
      try {
        return jsonResponse({
          object: 'list',
          data: await getWorkersAIModels(env)
        });
      } catch (error) {
        console.error('Error loading Workers AI model catalog:', error);
        return errorResponse(error.message, 'server_error', 502);
      }
    }

    let body;
    try {
      body = await request.json();
    } catch {
      return errorResponse('Request body must be valid JSON.', 'invalid_request_error', 400);
    }

    if (!body || typeof body !== 'object' || Array.isArray(body)) {
      return errorResponse('Request body must be a JSON object.', 'invalid_request_error', 400);
    }
    if (typeof body.model !== 'string' || !body.model.startsWith('@cf/')) {
      return errorResponse('The model must be a Workers AI model ID beginning with @cf/.', 'invalid_request_error', 400, 'invalid_model');
    }
    if (!Array.isArray(body.messages) || body.messages.length === 0) {
      return errorResponse('messages must be a non-empty array.', 'invalid_request_error', 400);
    }

    const input = {
      messages: body.messages,
      stream: body.stream === true
    };
    for (const key of ['max_tokens', 'temperature', 'top_p', 'stop', 'tools', 'tool_choice']) {
      if (body[key] !== undefined) {
        input[key] = body[key];
      }
    }
    if (body.max_completion_tokens !== undefined && input.max_tokens === undefined) {
      input.max_tokens = body.max_completion_tokens;
    }

    try {
      const gatewayOptions = getGatewayOptions(env);
      const aiResponse = gatewayOptions
        ? await env.AI.run(body.model, input, gatewayOptions)
        : await env.AI.run(body.model, input);

      if (body.stream === true) {
        if (!aiResponse || typeof aiResponse.getReader !== 'function') {
          throw new Error('Workers AI did not return a stream for a streaming request.');
        }
        return new Response(openAIStream(aiResponse, body.model), {
          headers: {
            'Content-Type': 'text/event-stream; charset=utf-8',
            'Cache-Control': 'no-cache',
            'Access-Control-Allow-Origin': '*'
          }
        });
      }

      return jsonResponse(openAICompletion(aiResponse, body.model));
    } catch (error) {
      console.error('Error processing chat completion:', error);
      return errorResponse(error.message, 'server_error', 502);
    }
  }
};
