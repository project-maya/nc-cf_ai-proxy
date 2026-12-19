import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';

const source = await readFile(new URL('../index.js', import.meta.url), 'utf8');
const { default: worker } = await import(
  `data:text/javascript;base64,${Buffer.from(source).toString('base64')}`
);

function request(path, { method = 'GET', body, token = 'proxy-secret' } = {}) {
  return new Request(`https://proxy.example${path}`, {
    method,
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...(body === undefined ? {} : { 'Content-Type': 'application/json' })
    },
    ...(body === undefined ? {} : { body: typeof body === 'string' ? body : JSON.stringify(body) })
  });
}

const baseEnv = {
  PROXY_API_KEY: 'proxy-secret',
  CLOUDFLARE_ACCOUNT_ID: 'account-id',
  CLOUDFLARE_AI_CATALOG_TOKEN: 'catalog-secret',
  AI_GATEWAY_ID: 'gateway-name'
};

test('model list fetches and paginates Workers AI text models', async () => {
  const originalFetch = globalThis.fetch;
  const calls = [];
  globalThis.fetch = async (input, init) => {
    const url = new URL(input);
    calls.push({ url, init });
    const page = Number(url.searchParams.get('page'));
    const models = page === 1
      ? Array.from({ length: 100 }, (_, index) => ({ name: `@cf/test/model-${index}` }))
      : [{ name: '@cf/meta/llama-3.1-8b-instruct' }, { name: 'not-a-workers-ai-model' }];
    return Response.json({ success: true, result: models });
  };

  try {
    const response = await worker.fetch(request('/v1/models'), baseEnv);
    const body = await response.json();

    assert.equal(response.status, 200);
    assert.equal(body.object, 'list');
    assert.equal(body.data.length, 101);
    assert.ok(body.data.every((model) => model.object === 'model'));
    assert.equal(body.data.at(-1).id, '@cf/test/model-99');
    assert.equal(calls.length, 2);
    assert.equal(calls[0].url.searchParams.get('task'), 'Text Generation');
    assert.equal(calls[0].url.searchParams.get('hide_experimental'), 'true');
    assert.equal(calls[0].init.headers.Authorization, 'Bearer catalog-secret');
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test('chat completion runs the selected Workers AI model through the configured Gateway', async () => {
  let invocation;
  const env = {
    ...baseEnv,
    AI: {
      async run(...args) {
        invocation = args;
        return { response: 'Hello there' };
      }
    }
  };

  const response = await worker.fetch(request('/v1/chat/completions', {
    method: 'POST',
    body: {
      model: '@cf/meta/llama-3.1-8b-instruct',
      messages: [{ role: 'user', content: 'Hi' }],
      temperature: 0.2
    }
  }), env);
  const body = await response.json();

  assert.equal(response.status, 200);
  assert.equal(invocation[0], '@cf/meta/llama-3.1-8b-instruct');
  assert.deepEqual(invocation[1], {
    messages: [{ role: 'user', content: 'Hi' }],
    stream: false,
    temperature: 0.2
  });
  assert.deepEqual(invocation[2], { gateway: { id: 'gateway-name' } });
  assert.equal(body.object, 'chat.completion');
  assert.equal(body.choices[0].message.content, 'Hello there');
});

test('streaming chat responses are translated to OpenAI server-sent events', async () => {
  let invocation;
  const stream = new ReadableStream({
    start(controller) {
      controller.enqueue(new TextEncoder().encode('data: {"response":"Hel'));
      controller.enqueue(new TextEncoder().encode('lo"}\n\n'));
      controller.enqueue(new TextEncoder().encode('data: {"choices":[{"delta":{"tool_calls":[{"index":0}]}}]}\n\n'));
      controller.close();
    }
  });
  const env = {
    ...baseEnv,
    AI: {
      async run(...args) {
        invocation = args;
        return stream;
      }
    }
  };

  const response = await worker.fetch(request('/v1/chat/completions', {
    method: 'POST',
    body: {
      model: '@cf/meta/llama-3.1-8b-instruct',
      messages: [{ role: 'user', content: 'Hi' }],
      stream: true
    }
  }), env);

  assert.equal(response.status, 200);
  assert.match(response.headers.get('Content-Type'), /^text\/event-stream/);
  const chunks = (await response.text()).split('\n\n').filter(Boolean);
  assert.equal(JSON.parse(chunks[0].slice(6)).choices[0].delta.role, 'assistant');
  assert.equal(JSON.parse(chunks[1].slice(6)).choices[0].delta.content, 'Hello');
  assert.deepEqual(JSON.parse(chunks[2].slice(6)).choices[0].delta.tool_calls, [{ index: 0 }]);
  assert.equal(JSON.parse(chunks[3].slice(6)).choices[0].finish_reason, 'stop');
  assert.equal(chunks[4], 'data: [DONE]');
  assert.equal(invocation[1].stream, true);
});

test('rejects invalid keys and non-Workers-AI model IDs', async () => {
  const unauthorized = await worker.fetch(request('/v1/models', { token: 'wrong' }), baseEnv);
  assert.equal(unauthorized.status, 401);

  const invalidModel = await worker.fetch(request('/v1/chat/completions', {
    method: 'POST',
    body: {
      model: 'gpt-6-luna',
      messages: [{ role: 'user', content: 'Hi' }]
    }
  }), { ...baseEnv, AI: { run() { throw new Error('must not run'); } } });

  assert.equal(invalidModel.status, 400);
  assert.equal((await invalidModel.json()).error.code, 'invalid_model');
});

test('returns a clear upstream error instead of an empty model list', async () => {
  const originalFetch = globalThis.fetch;
  const originalConsoleError = console.error;
  globalThis.fetch = async () => Response.json({
    success: false,
    errors: [{ message: 'Workers AI Metadata Read permission required' }]
  }, { status: 403 });
  console.error = () => {};

  try {
    const response = await worker.fetch(request('/v1/models'), baseEnv);
    assert.equal(response.status, 502);
    assert.match((await response.json()).error.message, /Metadata Read/);
  } finally {
    globalThis.fetch = originalFetch;
    console.error = originalConsoleError;
  }
});
