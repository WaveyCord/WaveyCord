import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import test from 'node:test';
import { createRouter } from '../src/http/routes.js';
import { createWorld } from '../src/mock/world.js';
import { createRemoteAuth } from '../src/ws/remote-auth.js';

test('router serves Discord API endpoints and dispatches MESSAGE_CREATE', () => {
  const world = createWorld(1_700_000_000_000);
  const remoteAuth = createRemoteAuth();
  const dispatched = [];
  const router = createRouter({
    world,
    remoteAuth,
    dispatch: (type, payload) => dispatched.push({ type, payload }),
  });

  const meRes = router.resolve('GET', '/api/v9/users/@me', '');
  assert.equal(meRes.status, 200);
  assert.equal(meRes.body.id, world.me.id);

  const postRes = router.resolve(
    'POST',
    `/api/v9/channels/${world.general.id}/messages`,
    JSON.stringify({ content: 'hello world', nonce: 'n1' })
  );
  assert.equal(postRes.status, 200);
  assert.equal(postRes.body.content, 'hello world');
  assert.equal(postRes.body.nonce, 'n1');
  assert.equal(dispatched.length, 1);
  assert.equal(dispatched[0].type, 'MESSAGE_CREATE');

  const listRes = router.resolve('GET', `/api/v9/channels/${world.general.id}/messages?limit=50`, '');
  assert.equal(listRes.status, 200);
  assert.equal(listRes.body[0].content, 'hello world');

  const eventRes = router.resolve(
    'POST',
    '/api/v9/harness',
    JSON.stringify(['MESSAGE_DELETE', { id: '1', channel_id: world.general.id }])
  );
  assert.equal(eventRes.status, 200);
  assert.equal(dispatched[1].type, 'MESSAGE_DELETE');

  const worldRes = router.resolve('GET', '/api/v9/harness/world', '');
  assert.equal(worldRes.status, 200);
  assert.equal(worldRes.body.guild, world.guild);

  const badJson = router.resolve('POST', '/api/v9/harness', '{not-json');
  assert.equal(badJson.status, 400);

  const missing = router.resolve('GET', '/api/v9/unknown', '');
  assert.equal(missing.status, 404);
});

test('remote-auth ticket exchange encrypts token for the registered public key', () => {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('rsa', { modulusLength: 2048 });
  const world = createWorld();
  const remoteAuth = createRemoteAuth();
  remoteAuth.registerTicketForTest('t1', publicKey);

  const router = createRouter({ world, remoteAuth, dispatch: () => {} });
  const res = router.resolve(
    'POST',
    '/api/v9/users/@me/remote-auth/login',
    JSON.stringify({ ticket: 't1' })
  );
  assert.equal(res.status, 200);

  const decrypted = crypto
    .privateDecrypt(
      {
        key: privateKey,
        oaepHash: 'sha256',
        padding: crypto.constants.RSA_PKCS1_OAEP_PADDING,
      },
      Buffer.from(res.body.encrypted_token, 'base64')
    )
    .toString('utf8');
  assert.equal(decrypted, world.token);
});
