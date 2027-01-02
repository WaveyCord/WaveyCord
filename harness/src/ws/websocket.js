import crypto from 'node:crypto';

const WS_GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';

const OPCODE = Object.freeze({
  TEXT: 0x1,
  BINARY: 0x2,
  CLOSE: 0x8,
  PING: 0x9,
  PONG: 0xa,
});

export function computeAcceptKey(clientKey) {
  return crypto
    .createHash('sha1')
    .update(clientKey + WS_GUID)
    .digest('base64');
}

export function encodeFrame(opcode, payload) {
  const data = Buffer.isBuffer(payload) ? payload : Buffer.from(payload);
  let header;

  if (data.length < 126) {
    header = Buffer.from([0x80 | opcode, data.length]);
  } else if (data.length < 65_536) {
    header = Buffer.from([0x80 | opcode, 126, data.length >> 8, data.length & 0xff]);
  } else {
    header = Buffer.alloc(10);
    header[0] = 0x80 | opcode;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(data.length), 2);
  }

  return Buffer.concat([header, data]);
}

export function acceptWebSocket(request, socket, { onText, onClose } = {}) {
  const acceptKey = computeAcceptKey(request.headers['sec-websocket-key'] ?? '');
  socket.write(
    [
      'HTTP/1.1 101 Switching Protocols',
      'Upgrade: websocket',
      'Connection: Upgrade',
      `Sec-WebSocket-Accept: ${acceptKey}`,
      '',
      '',
    ].join('\r\n')
  );

  const send = (opcode, data) => {
    if (socket.writable) {
      socket.write(encodeFrame(opcode, data));
    }
  };

  let buffer = Buffer.alloc(0);
  let fragments = [];

  socket.on('data', chunk => {
    buffer = Buffer.concat([buffer, chunk]);

    for (;;) {
      if (buffer.length < 2) {
        return;
      }

      const firstByte = buffer[0];
      const secondByte = buffer[1];
      const fin = (firstByte & 0x80) !== 0;
      const opcode = firstByte & 0x0f;
      const masked = (secondByte & 0x80) !== 0;

      let length = secondByte & 0x7f;
      let offset = 2;

      if (length === 126) {
        if (buffer.length < 4) {
          return;
        }
        length = buffer.readUInt16BE(2);
        offset = 4;
      } else if (length === 127) {
        if (buffer.length < 10) {
          return;
        }
        length = Number(buffer.readBigUInt64BE(2));
        offset = 10;
      }

      const maskLength = masked ? 4 : 0;
      if (buffer.length < offset + maskLength + length) {
        return;
      }

      let payload;
      if (masked) {
        const mask = buffer.subarray(offset, offset + 4);
        const raw = buffer.subarray(offset + 4, offset + 4 + length);
        payload = Buffer.allocUnsafe(length);
        for (let i = 0; i < length; i += 1) {
          payload[i] = raw[i] ^ mask[i % 4];
        }
      } else {
        payload = Buffer.from(buffer.subarray(offset, offset + length));
      }

      buffer = buffer.subarray(offset + maskLength + length);

      if (opcode === OPCODE.CLOSE) {
        const code = payload.length >= 2 ? payload.readUInt16BE(0) : 0;
        const reason = payload.length > 2 ? payload.subarray(2).toString('utf8') : '';
        onClose?.(code, reason);
        send(OPCODE.CLOSE, payload);
        socket.end();
        return;
      }

      if (opcode === OPCODE.PING) {
        send(OPCODE.PONG, payload);
        continue;
      }

      if (opcode === OPCODE.PONG) {
        continue;
      }

      fragments.push(payload);
      if (fin) {
        const message = Buffer.concat(fragments);
        fragments = [];
        onText?.(message);
      }
    }
  });

  socket.on('error', () => {});

  return {
    text(data) {
      send(OPCODE.TEXT, Buffer.from(data));
    },
    binary(data) {
      send(OPCODE.BINARY, data);
    },
    close(code = 1000) {
      const payload = Buffer.alloc(2);
      payload.writeUInt16BE(code);
      send(OPCODE.CLOSE, payload);
      socket.end();
    },
  };
}
