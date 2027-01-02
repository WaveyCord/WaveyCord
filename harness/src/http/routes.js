export function createRouter({ world, remoteAuth, dispatch }) {
  const routes = [
    {
      method: 'POST',
      pattern: /^\/users\/@me\/remote-auth\/login$/,
      handle: (_match, body) => {
        const result = remoteAuth.exchangeTicket(body?.ticket, world.token);
        return result
          ? { status: 200, body: result }
          : { status: 400, body: { message: 'Invalid remote-auth ticket', code: 0 } };
      },
    },
    {
      method: 'GET',
      pattern: /^\/users\/@me$/,
      handle: () => ({ status: 200, body: world.me }),
    },
    {
      method: 'GET',
      pattern: /^\/channels\/(\d+)\/messages$/,
      handle: match => {
        const channelId = match[1];
        const history = world.messages.get(channelId) ?? [];
        return { status: 200, body: [...history].reverse() };
      },
    },
    {
      method: 'POST',
      pattern: /^\/channels\/(\d+)\/messages\/\d+\/ack$/,
      handle: () => ({ status: 200, body: { token: null } }),
    },
    {
      method: 'POST',
      pattern: /^\/channels\/(\d+)\/messages$/,
      handle: (match, body) => {
        const channelId = match[1];
        const created = {
          ...world.addMessage(channelId, world.me, body?.content ?? ''),
          nonce: body?.nonce,
        };
        dispatch('MESSAGE_CREATE', created);
        return { status: 200, body: created };
      },
    },
    {
      method: 'GET',
      pattern: /^\/users\/@me\/affinities\/|^\/users\/@me\/billing|^\/users\/@me\/entitlements/,
      handle: () => ({ status: 200, body: [] }),
    },
  ];

  function resolve(method, rawUrl, rawBody) {
    const path = rawUrl.split('?')[0].replace(/^\/api\/v\d+/, '');
    let parsedBody = null;

    if (rawBody) {
      try {
        parsedBody = JSON.parse(rawBody);
      } catch {
        return { status: 400, body: { message: 'Invalid JSON body', code: 0 } };
      }
    }

    if (path === '/harness' && method === 'POST') {
      if (!Array.isArray(parsedBody) || parsedBody.length < 2) {
        return { status: 400, body: { message: 'Expected [eventType, payload]', code: 0 } };
      }
      const [eventType, payload] = parsedBody;
      dispatch(eventType, payload);
      return { status: 200, body: {} };
    }

    if (path === '/harness/world' && method === 'GET') {
      return { status: 200, body: world.toSnapshot() };
    }

    for (const route of routes) {
      if (route.method !== method) {
        continue;
      }
      const match = route.pattern.exec(path);
      if (match) {
        return route.handle(match, parsedBody);
      }
    }

    return { status: 404, body: { message: '404: Not Found', code: 0 } };
  }

  return { resolve };
}
