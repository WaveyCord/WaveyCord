// Signs in whoever shows a QR code, without anybody scanning it.
const crypto = require('crypto')
const { accept } = require('./socket')
const keys = new Map()
const sealed = (key, data) => crypto.publicEncrypt({ key, oaepHash: 'sha256', padding: crypto.constants.RSA_PKCS1_OAEP_PADDING }, Buffer.from(data)).toString('base64')
exports.connect = (request, socket, user, log) => {
  let key
  const nonce = crypto.randomBytes(32)
  const ws = accept(request, socket, { text: raw => {
    const message = JSON.parse(raw); log('login <', message.op)
    if (message.op === 'heartbeat') return say({ op: 'heartbeat_ack' })
    if (message.op === 'init') { key = crypto.createPublicKey({ key: Buffer.from(message.encoded_public_key, 'base64'), format: 'der', type: 'spki' }); keys.set('ticket', key); return say({ op: 'nonce_proof', encrypted_nonce: sealed(key, nonce) }) }
    if (message.op !== 'nonce_proof') return
    say({ op: 'pending_remote_init', fingerprint: crypto.createHash('sha256').update(key.export({ format: 'der', type: 'spki' })).digest('base64url') })
    setTimeout(() => say({ op: 'pending_ticket', encrypted_user_payload: sealed(key, `${user.id}:0:0:${user.username}`) }), 300)
    setTimeout(() => say({ op: 'pending_login', ticket: 'ticket' }), 600)
  }, close: (...why) => log('login closed', ...why) })
  const say = message => ws.text(JSON.stringify(message))
  say({ op: 'hello', timeout_ms: 120000, heartbeat_interval: 41250 })
}
exports.token = (ticket, token) => ({ encrypted_token: sealed(keys.get(ticket), token) })
