import crypto from 'node:crypto';
import { config } from '../config.js';
import { acceptWebSocket } from './websocket.js';

const DEFAULT_TICKET = 'ticket';

export function encryptWithPublicKey(publicKey, plaintext) {
  return crypto
    .publicEncrypt(
      {
        key: publicKey,
        oaepHash: 'sha256',
        padding: crypto.constants.RSA_PKCS1_OAEP_PADDING,
      },
      Buffer.from(plaintext)
    )
    .toString('base64');
}

export function createRemoteAuth() {
  const ticketKeys = new Map();

  function connect(request, socket, user, log) {
    let clientKey = null;
    const nonce = crypto.randomBytes(32);

    const ws = acceptWebSocket(request, socket, {
      onText(raw) {
        let message;
        try {
          message = JSON.parse(raw.toString('utf8'));
        } catch {
          return;
        }

        log('login <', message.op);

        if (message.op === 'heartbeat') {
          say({ op: 'heartbeat_ack' });
          return;
        }

        if (message.op === 'init') {
          clientKey = crypto.createPublicKey({
            key: Buffer.from(message.encoded_public_key, 'base64'),
            format: 'der',
            type: 'spki',
          });
          ticketKeys.set(DEFAULT_TICKET, clientKey);
          say({
            op: 'nonce_proof',
            encrypted_nonce: encryptWithPublicKey(clientKey, nonce),
          });
          return;
        }

        if (message.op !== 'nonce_proof' || !clientKey) {
          return;
        }

        const fingerprint = crypto
          .createHash('sha256')
          .update(clientKey.export({ format: 'der', type: 'spki' }))
          .digest('base64url');

        say({ op: 'pending_remote_init', fingerprint });

        const userPayload = `${user.id}:0:0:${user.username}`;
        setTimeout(() => {
          say({
            op: 'pending_ticket',
            encrypted_user_payload: encryptWithPublicKey(clientKey, userPayload),
          });
        }, 300);

        setTimeout(() => {
          say({ op: 'pending_login', ticket: DEFAULT_TICKET });
        }, 600);
      },
      onClose(...why) {
        log('login closed', ...why);
      },
    });

    const say = payload => ws.text(JSON.stringify(payload));

    say({
      op: 'hello',
      timeout_ms: config.remoteAuthTimeoutMs,
      heartbeat_interval: config.heartbeatIntervalMs,
    });
  }

  function exchangeTicket(ticket, token) {
    const publicKey = ticketKeys.get(ticket);
    if (!publicKey) {
      return null;
    }
    return {
      encrypted_token: encryptWithPublicKey(publicKey, token),
    };
  }

  function registerTicketForTest(ticket, publicKey) {
    ticketKeys.set(ticket, publicKey);
  }

  return {
    connect,
    exchangeTicket,
    registerTicketForTest,
  };
}
