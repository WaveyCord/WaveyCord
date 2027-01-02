import assert from 'node:assert/strict';
import test from 'node:test';
import { createWorld } from '../src/mock/world.js';

test('createWorld seeds expected channels, messages, and READY payload', () => {
  const world = createWorld(1_700_000_000_000);

  assert.equal(world.me.username, 'tester');
  assert.equal(world.messages.get(world.general.id).length, 4);
  assert.equal(world.messages.get(world.links.id).length, 1);
  assert.equal(world.messages.get(world.dm.id).length, 1);

  const ready = world.buildReady();
  assert.equal(ready.v, 9);
  assert.equal(ready.user.id, world.me.id);
  assert.equal(ready.guilds.length, 1);
  assert.equal(ready.guilds[0].properties.owner_id, world.ada.id);

  const assignments = ready.apex_experiments.assignments[1][world.me.id].assignments;
  assert.equal(assignments.length, 2);
});

test('addMessage appends message with unique snowflake IDs', () => {
  const world = createWorld(1_700_000_000_000);
  const first = world.addMessage(world.general.id, world.me, 'first', { time: 1_700_000_001_000 });
  const second = world.addMessage(world.general.id, world.me, 'second', {
    time: 1_700_000_001_000,
  });

  assert.notEqual(first.id, second.id);
  assert.equal(world.messages.get(world.general.id).at(-1).content, 'second');
});
