import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import test from 'node:test';
import { acceptWebSocket, computeAcceptKey, encodeFrame } from '../src/ws/websocket.js';

function maskClientFrame(opcode, payload, fin = true) {
  const data = Buffer.from(payload);
  const mask = Buffer.from([0x12, 0x34, 0x56, 0x78]);
  const masked = Buffer.allocUnsafe(data.length);
  for (let i = 0; i < data.length; i += 1) {
    masked[i] = data[i] ^ mask[i % 4];
  }

  const first = (fin ? 0x80 : 0x00) | opcode;
  let header;
  if (data.length < 126) {
    header = Buffer.from([first, 0x80 | data.length]);
  } else {
    header = Buffer.from([first, 0x80 | 126, data.length >> 8, data.length & 0xff]);
  }
  return Buffer.concat([header, mask, masked]);
}

test('computeAcceptKey matches RFC 6455 test vector', () => {
  assert.equal(
    computeAcceptKey('dGhlIHNhbXBsZSBub25jZQ=='),
    's3pPLMBiTxaQ9kYGzzhZRbK+xOo='
  );
});

test('encodeFrame handles short and extended payloads', () => {
  const shortFrame = encodeFrame(0x1, 'hi');
  assert.deepEqual([...shortFrame], [0x81, 2, 0x68, 0x69]);

  const mediumPayload = Buffer.alloc(300, 0x41);
  const mediumFrame = encodeFrame(0x2, mediumPayload);
  assert.equal(mediumFrame[0], 0x82);
  assert.equal(mediumFrame[1], 126);
  assert.equal(mediumFrame.readUInt16BE(2), 300);
  assert.equal(mediumFrame.length, 4 + 300);
});

test('acceptWebSocket decodes masked frames, fragments, pings, and close', () => {
  const writes = [];
  let ended = false;
  const socket = Object.assign(new EventEmitter(), {
    writable: true,
    write: chunk => writes.push(Buffer.from(chunk)),
    end: () => {
      ended = true;
    },
  });

  const received = [];
  let closed = null;

  acceptWebSocket(
    { headers: { 'sec-websocket-key': 'dGhlIHNhbXBsZSBub25jZQ==' } },
    socket,
    {
      onText: msg => received.push(msg.toString('utf8')),
      onClose: (code, reason) => {
        closed = { code, reason };
      },
    }
  );

  assert.match(writes[0].toString('utf8'), /101 Switching Protocols/);

  // Fragmented text message across two chunks.
  socket.emit('data', maskClientFrame(0x1, 'hel', false));
  socket.emit('data', maskClientFrame(0x0, 'lo', true));
  assert.deepEqual(received, ['hello']);

  // Ping receives pong with identical payload.
  const beforePing = writes.length;
  socket.emit('data', maskClientFrame(0x9, 'ping!'));
  assert.equal(writes.length, beforePing + 1);
  assert.equal(writes.at(-1)[0], 0x8a);
  assert.equal(writes.at(-1).subarray(2).toString('utf8'), 'ping!');

  // Close frame invokes onClose and ends socket.
  const closeBody = Buffer.concat([Buffer.from([0x03, 0xe8]), Buffer.from('bye')]);
  socket.emit('data', maskClientFrame(0x8, closeBody));
  assert.deepEqual(closed, { code: 1000, reason: 'bye' });
  assert.equal(ended, true);
});
