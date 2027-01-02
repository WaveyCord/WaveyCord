import zlib from 'node:zlib';
import { config } from '../config.js';
import { acceptWebSocket } from './websocket.js';

const GATEWAY_OP = Object.freeze({
  DISPATCH: 0,
  HEARTBEAT: 1,
  IDENTIFY: 2,
  RESUME: 6,
  HELLO: 10,
  HEARTBEAT_ACK: 11,
  CLIENT_PING: 40,
});

export function createGateway(world, log) {
  const clients = new Set();

  function dispatch(eventType, payload) {
    for (const client of clients) {
      client.sendEvent(eventType, payload);
    }
  }

  function connect(request, socket) {
    const useZstd = /compress=zstd-stream/.test(request.url ?? '');
    const compressor = useZstd ? zlib.createZstdCompress() : null;
    let sequence = 0;

    const sendPayload = value => {
      const encoded = JSON.stringify(value);
      if (!compressor) {
        ws.text(encoded);
        return;
      }
      compressor.write(encoded);
      compressor.flush();
    };

    const client = {
      sendEvent(eventType, payload) {
        sendPayload({
          op: GATEWAY_OP.DISPATCH,
          t: eventType,
          s: ++sequence,
          d: payload,
        });
      },
    };

    const ws = acceptWebSocket(request, socket, {
      onText(raw) {
        let frame;
        try {
          frame = JSON.parse(raw.toString('utf8'));
        } catch {
          return;
        }

        const { op, d } = frame;
        log('GATEWAY <', op, JSON.stringify(d).slice(0, config.maxLoggedGatewayChars));

        if (op === GATEWAY_OP.HEARTBEAT || op === GATEWAY_OP.CLIENT_PING) {
          sendPayload({ op: GATEWAY_OP.HEARTBEAT_ACK, d: null, s: null, t: null });
          return;
        }

        if (op === GATEWAY_OP.IDENTIFY) {
          clients.add(client);
          client.sendEvent('READY', world.buildReady());
          client.sendEvent('READY_SUPPLEMENTAL', world.buildReadySupplemental());
          return;
        }

        if (op === GATEWAY_OP.RESUME) {
          clients.add(client);
          client.sendEvent('RESUMED', {});
        }
      },
      onClose(...details) {
        clients.delete(client);
        log('GATEWAY closed', ...details);
      },
    });

    if (compressor) {
      compressor.on('data', chunk => ws.binary(chunk));
    }

    sendPayload({
      op: GATEWAY_OP.HELLO,
      d: {
        heartbeat_interval: config.heartbeatIntervalMs,
        _trace: ['harness'],
      },
      s: null,
      t: null,
    });
  }

  return {
    connect,
    dispatch,
    clients,
  };
}
