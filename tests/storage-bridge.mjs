// Exercise the WebAssembly/SDK boundary with a fake storage service.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';

const saved = {version: 1, area: 3, level: 5};
const writes = [];
const elements = Object.fromEntries(['online', 'online-status', 'online-play', 'online-leave', 'online-invite', 'offline-play', 'chat', 'chat-log', 'chat-form', 'chat-input'].map(id => [id, {hidden: false, disabled: false, textContent: '', value: '', dataset: {}, children: [], addEventListener() {}, appendChild(node) {this.children.push(node)}, replaceChildren() {this.children = []}}]));
const memory = new WebAssembly.Memory({initial: 1});
let plugin, callbacks, sent, message;
const context = {
  document: {getElementById: id => elements[id], createElement: () => ({textContent: ''})},
  miniquad_add_plugin: p => plugin = p,
  wasm_memory: memory, TextEncoder, TextDecoder, Uint8Array, URL,
  location: {href: 'http://localhost/'}, performance, setTimeout, clearTimeout,
  window: {addEventListener() {}}, navigator: {},
  init: async () => ({storage: {get: async () => saved, set: async (key, value) => writes.push([key, value])}}),
  createMultiplayerClient: (_game, cb) => { callbacks = cb; return {tickMs: 50, setState: state => { sent = state; }, emit: value => { message = value; return true; }}; },
  Smoother: class {push(id, point) { this[id] = point; } retain() {} get(id) { return this[id]; }},
};
vm.createContext(context);
const script = (await readFile('web/online.js', 'utf8')).replace(/^import .*;\n/gm, '');
vm.runInContext(script, context);
await new Promise(resolve => setTimeout(resolve, 0));
const imports = {env: {}};
plugin.register_plugin(imports);
assert.equal(imports.env.save_status(), 2);
callbacks.onReady('self', '1234567890abcdef');
imports.env.online_publish(5, 6, 1, 0, 1, 0, 1, 0);
assert.equal(sent.x, 5);
callbacks.onSnapshot({state: {players: [{playerId: 'self', connected: true}, {playerId: 'remote', connected: true}], game: {players: {self: {x: 5, y: 6}, remote: {x: 8, y: 9, dx: 1, dy: 0, walk: 1, moving: 1, swing: 0, area: 1, dead: 0}}}}});
elements['chat-input'].value = 'hello';
elements['chat-form'].onsubmit({preventDefault() {}});
assert.equal(message.text, 'hello');
callbacks.onMessage('remote', {text: '<hello>'});
assert.equal(elements['chat-log'].children[1].textContent, 'Игрок: <hello>');
assert.equal(imports.env.online_is_leader(), 1);
const world = new TextEncoder().encode(JSON.stringify({v: 1, area: 1, seed: 123, next: 2, mobs: []}));
new Uint8Array(memory.buffer, 1024, world.length).set(world);
imports.env.online_world_publish(1024, world.length);
assert.equal(sent.world.seed, 123);
imports.env.online_world_publish(0, 3601);
imports.env.online_publish(5, 6, 1, 0, 1, 0, 1, 0);
assert.equal(sent.world, undefined, 'oversized snapshots are not sent');
assert.match(elements['online-status'].textContent, /слишком велик/);
callbacks.onSnapshot({state: {players: [{playerId: 'remote', connected: true}, {playerId: 'self', connected: true}], game: {players: {remote: {world: {v: 1, area: 1, seed: 456, next: 1, mobs: []}}}}}});
assert.ok(imports.env.online_world_revision() > 0);
const worldLength = imports.env.online_world_length();
imports.env.online_world_read(2048, worldLength);
assert.equal(JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, 2048, worldLength))).seed, 456);
imports.env.online_world_ack(imports.env.online_world_revision(), 1);
assert.equal(elements.online.dataset.worldAccepted, '1');
assert.equal(imports.env.online_is_leader(), 0);
imports.env.online_publish(5, 6, 1, 0, 1, 0, 1, 0);
assert.equal(sent.world, undefined);
callbacks.onSnapshot({state: {players: [{playerId: 'self', connected: true}, {playerId: 'remote', connected: true}], game: {players: {remote: {x: 8, y: 9, dx: 1, dy: 0, walk: 1, moving: 1, swing: 0, area: 1, dead: 0}}}}});
assert.equal(imports.env.online_world_length(), 0, 'leader change clears the staged frame');
assert.equal(imports.env.online_count(), 1);
assert.equal(imports.env.online_field(0, 0), 8);
assert.equal(imports.env.online_field(0, 1), 9);
const length = imports.env.save_length();
imports.env.save_read(16, length);
assert.deepEqual(JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, 16, length))), saved);
const newData = new TextEncoder().encode(JSON.stringify({...saved, level: 6}));
new Uint8Array(memory.buffer, 512, newData.length).set(newData);
imports.env.save_write(512, newData.length);
await new Promise(resolve => setTimeout(resolve, 0));
assert.equal(writes.length, 1);
assert.equal(writes[0][0], 'character-v1');
assert.equal(writes[0][1].level, 6);
imports.env.save_invalid();
assert.equal(imports.env.save_status(), -1);
assert.equal(elements['offline-play'].hidden, false);
elements['offline-play'].onclick();
imports.env.save_write(512, newData.length);
await new Promise(resolve => setTimeout(resolve, 0));
assert.equal(writes.length, 1, 'offline mode must not overwrite storage');
console.log('Browser bridge: presence, load, save, invalid data and offline mode passed.');
