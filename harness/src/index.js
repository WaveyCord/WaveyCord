import fs from 'node:fs';
import https from 'node:https';
import { config } from './config.js';
import { createRouter } from './http/routes.js';
import { createLogger } from './logger.js';
import { createWorld } from './mock/world.js';
import { createGateway } from './ws/gateway.js';
import { createRemoteAuth } from './ws/remote-auth.js';

export function createMockServer({
  key = fs.readFileSync(config.tlsKeyPath),
  cert = fs.readFileSync(config.tlsCertPath),
  log = createLogger(),
  world = createWorld(),
} = {}) {
  const remoteAuth = createRemoteAuth();
  const gateway = createGateway(world, log);
  const router = createRouter({
    world,
    remoteAuth,
    dispatch: gateway.dispatch,
  });

  const server = https.createServer(
    {
      key,
      cert,
      ALPNProtocols: ['http/1.1'],
    },
    (request, response) => {
      const chunks = [];
      request.on('data', chunk => chunks.push(chunk));
      request.on('end', () => {
        const rawBody = Buffer.concat(chunks).toString('utf8');
        const host = request.headers.host ?? 'localhost';
        const { status, body } = router.resolve(request.method, request.url ?? '/', rawBody);

        log(
          request.method,
          `${host}${request.url}`,
          status,
          rawBody.slice(0, config.maxLoggedBodyChars)
        );

        response.writeHead(status, { 'content-type': 'application/json' });
        response.end(JSON.stringify(body));
      });
    }
  );

  server.on('tlsClientError', error => {
    log('TLS', error.message);
  });

  server.on('upgrade', (request, socket) => {
    const host = request.headers.host ?? '';
    log('WS', `${host}${request.url}`);

    if (host.startsWith('remote-auth')) {
      remoteAuth.connect(request, socket, world.me, log);
      return;
    }

    if (host.startsWith('gateway')) {
      gateway.connect(request, socket);
      return;
    }

    socket.destroy();
  });

  return { server, world, gateway, remoteAuth };
}

function main() {
  const { server } = createMockServer();

  const shutdown = () => {
    server.close(() => process.exit(0));
  };

  process.on('SIGTERM', shutdown);
  process.on('SIGINT', shutdown);

  server.listen(config.port, config.host);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main();
}
