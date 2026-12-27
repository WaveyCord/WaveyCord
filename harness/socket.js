// The server's half of a WebSocket: text and binary frames, pings and closing.
const crypto = require('crypto')
exports.accept = (request, socket, { text, close }) => {
  const key = crypto.createHash('sha1').update(request.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64')
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${key}\r\n\r\n`)
  const send = (opcode, data) => {
    const head = data.length < 126 ? Buffer.from([0x80 | opcode, data.length])
      : data.length < 65536 ? Buffer.from([0x80 | opcode, 126, data.length >> 8, data.length & 255])
      : Buffer.alloc(10)
    if (head.length === 10) { head[0] = 0x80 | opcode; head[1] = 127; head.writeBigUInt64BE(BigInt(data.length), 2) }
    if (socket.writable) socket.write(Buffer.concat([head, data]))
  }
  let rest = Buffer.alloc(0), parts = []
  socket.on('data', chunk => {
    rest = Buffer.concat([rest, chunk])
    for (;;) {
      if (rest.length < 2) return
      let length = rest[1] & 127, at = 2
      if (length === 126) { if (rest.length < 4) return; length = rest.readUInt16BE(2); at = 4 }
      else if (length === 127) { if (rest.length < 10) return; length = Number(rest.readBigUInt64BE(2)); at = 10 }
      if (rest.length < at + 4 + length) return
      const mask = rest.subarray(at, at + 4), data = Buffer.from(rest.subarray(at + 4, at + 4 + length)).map((byte, i) => byte ^ mask[i % 4])
      const opcode = rest[0] & 15, last = rest[0] & 128
      rest = rest.subarray(at + 4 + length)
      if (opcode === 8) { close?.(data.length > 1 ? data.readUInt16BE(0) : 0, data.subarray(2).toString()); send(8, data); return socket.end() }
      if (opcode === 9) { send(10, data); continue }
      if (opcode === 10) continue
      parts.push(data)
      if (last) { const whole = Buffer.concat(parts); parts = []; text(whole) }
    }
  })
  socket.on('error', () => {})
  return { text: data => send(1, Buffer.from(data)), binary: data => send(2, data), close: (code) => { const b = Buffer.alloc(2); b.writeUInt16BE(code); send(8, b); socket.end() } }
}
