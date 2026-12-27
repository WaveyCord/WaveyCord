// Stands in for Discord's servers. Only reachable from inside the box.
const https = require('https'), fs = require('fs'), zlib = require('zlib')
const login = require('./login'), world = require('./world'), { accept } = require('./socket')
const log = (...a) => fs.appendFileSync(process.env.OUT + '/requests.log', a.join(' ') + '\n')
const clients = new Set()
const dispatch = (t, d) => clients.forEach(c => c.event(t, d))

const routes = [
  ['POST', /^\/users\/@me\/remote-auth\/login$/, (_, sent) => login.token(sent.ticket, world.token)],
  ['GET', /^\/users\/@me$/, () => world.me],
  ['GET', /^\/channels\/(\d+)\/messages$/, ([, id]) => [...(world.messages.get(id) ?? [])].reverse()],
  ['POST', /^\/channels\/(\d+)\/messages\/\d+\/ack$/, () => ({ token: null })],
  ['POST', /^\/channels\/(\d+)\/messages$/, ([, id], sent) => { const made = { ...world.message(id, world.me, sent.content), nonce: sent.nonce }; dispatch('MESSAGE_CREATE', made); return made }],
  ['GET', /^\/users\/@me\/affinities\/|^\/users\/@me\/billing|^\/users\/@me\/entitlements/, () => []],
]
const s = https.createServer({ key: fs.readFileSync('/tls/srv.key'), cert: fs.readFileSync('/tls/srv.pem'), ALPNProtocols: ['http/1.1'] }, (q, r) => {
  const body = []; q.on('data', d => body.push(d)); q.on('end', () => {
    const sent = Buffer.concat(body).toString(), path = q.url.split('?')[0].replace('/api/v9', '')
    const answer = (status, value) => { log(q.method, q.headers.host + q.url, status, sent.slice(0, 9000)); r.writeHead(status, { 'content-type': 'application/json' }); r.end(JSON.stringify(value)) }
    // Tests say what happens next: `curl -d '["MESSAGE_DELETE",{…}]' https://discord.com/harness`.
    if (path === '/harness') { const [t, d] = JSON.parse(sent); dispatch(t, d); return answer(200, {}) }
    if (path === '/harness/world') return answer(200, { ...world, messages: Object.fromEntries(world.messages) })
    for (const [method, pattern, make] of routes) { const found = method === q.method && pattern.exec(path); if (found) return answer(200, make(found, sent && JSON.parse(sent))) }
    answer(404, { message: '404: Not Found', code: 0 })
  })
})
s.on('tlsClientError', e => log('TLS', e.message))
s.on('upgrade', (q, k) => {
  log('WS', q.headers.host + q.url)
  if (q.headers.host.startsWith('remote-auth')) return login.connect(q, k, world.me, log)
  if (!q.headers.host.startsWith('gateway')) return k.destroy()
  const zstd = /compress=zstd-stream/.test(q.url) && zlib.createZstdCompress()
  let order = 0
  const say = value => { const text = JSON.stringify(value); if (!zstd) return ws.text(text); zstd.write(text); zstd.flush() }
  const client = { event: (t, d) => say({ op: 0, t, s: ++order, d }) }
  const ws = accept(q, k, { text: raw => {
    const { op, d } = JSON.parse(raw); log('GATEWAY <', op, JSON.stringify(d).slice(0, 400))
    if (op === 1 || op === 40) return say({ op: 11, d: null, s: null, t: null })
    if (op === 2) { clients.add(client); client.event('READY', world.ready()); client.event('READY_SUPPLEMENTAL', world.supplement()) }
    if (op === 6) { clients.add(client); client.event('RESUMED', {}) }
  }, close: (...w) => { clients.delete(client); log('GATEWAY closed', ...w) } })
  if (zstd) { let parts = []; zstd.on('data', d => ws.binary(d)) }
  say({ op: 10, d: { heartbeat_interval: 41250, _trace: ['harness'] }, s: null, t: null })
})
s.listen(443, '127.0.0.1')
