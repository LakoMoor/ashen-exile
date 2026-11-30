import { init } from './ohmygame/client.js';
import { createMultiplayerClient, Smoother } from './ohmygame/multiplayer.js';

const ui = document.getElementById('online');
const status = document.getElementById('online-status');
const play = document.getElementById('online-play');
const leave = document.getElementById('online-leave');
const invite = document.getElementById('online-invite');
const offline = document.getElementById('offline-play');
const chat = document.getElementById('chat');
const chatLog = document.getElementById('chat-log');
const chatForm = document.getElementById('chat-form');
const chatInput = document.getElementById('chat-input');
let client, self, code, snapshot, smoother, remotes = [], latest, ready = false;
let leader, localWorld;
let remoteWorldBytes = new Uint8Array(), remoteWorldKey = '', remoteWorldArea, remoteWorldRevision = 0;
let pendingHits = [];
let hitQueue = [];
let errorText = '';
let storage, saveState = 0, saveBytes = new Uint8Array(), queuedSave, writing = false, savingEnabled = true;
const encoder = new TextEncoder(), decoder = new TextDecoder();
async function flushSave() {
  if (writing || !storage || !queuedSave) return;
  writing = true; const value = queuedSave; queuedSave = undefined;
  let failed = false;
  try { await storage.set('character-v1', value); }
  catch (e) { failed = true; queuedSave ||= value; showError(e); }
  finally { writing = false; if (queuedSave) { if (failed) setTimeout(flushSave, 5000); else flushSave(); } }
}

function showError(error) { errorText = error?.message || String(error); status.textContent = errorText; }
function appendChat(name, text) {
  const line = document.createElement('div');
  line.textContent = `${name}: ${text}`;
  chatLog.appendChild(line);
  while (chatLog.children.length > 40) chatLog.firstChild.remove();
  chatLog.scrollTop = chatLog.scrollHeight;
}
function cleanText(value) { return typeof value === 'string' ? value.replace(/[\u0000-\u001f\u007f-\u009f]/g, '').trim().slice(0, 200) : ''; }
function updateRemoteWorld(frame) {
  let key = '', bytes = new Uint8Array(), area;
  if (frame && frame.v === 1 && Array.isArray(frame.mobs) && frame.mobs.length <= 60 && frame.area === latest?.area) {
    key = JSON.stringify(frame);
    bytes = encoder.encode(key);
    if (bytes.length > 3600) { key = ''; bytes = new Uint8Array(); }
    else area = frame.area;
  }
  if (key === remoteWorldKey) return;
  remoteWorldKey = key; remoteWorldBytes = bytes; remoteWorldArea = area;
  remoteWorldRevision = (remoteWorldRevision + 1) >>> 0 || 1;
}
function refresh() {
  if (errorText) { status.textContent = errorText; return; }
  const n = snapshot?.state?.players?.filter(p => p.connected !== false).length || 0;
  status.textContent = self ? `Группа · общий мир (лидер ведёт врагов) · ${n} / 4 · комната ${code || '…'}` : 'Не в сети';
}
function publishLocal() {
  if (!client || !self || !latest) return;
  const {at, ...state} = latest;
  if (leader === self && localWorld?.area === state.area) state.world = localWorld;
  if (leader !== self && pendingHits.length) {
    state.hits = pendingHits;
    pendingHits = [];
  }
  try {
    if (encoder.encode(JSON.stringify(state)).length > 4096) {
      delete state.world;
      showError(new Error('Снимок мира слишком велик для комнаты'));
    }
    client.setState(state);
  } catch (e) { showError(e); }
}
miniquad_add_plugin({ name: 'ashen_online', version: '1', register_plugin(imports) {
  imports.env.save_status = () => saveState;
  imports.env.save_invalid = () => { saveState = -1; offline.hidden = false; showError(new Error('Сохранение повреждено или создано другой версией. Оно не перезаписано.')); };
  imports.env.save_length = () => saveBytes.length;
  imports.env.save_read = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len).set(saveBytes.subarray(0, len));
  imports.env.save_write = (ptr, len) => {
    if (!savingEnabled) return;
    try { queuedSave = JSON.parse(decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len))); flushSave(); }
    catch (e) { showError(e); }
  };
  imports.env.online_publish = (x,y,dx,dy,walk,swing,area,dead,level,life) => {
    const now = performance.now();
    const moving = latest && now - latest.at < 250 && Math.hypot(x-latest.x,y-latest.y) > 0.0001 ? 1 : 0;
    if (remoteWorldKey && remoteWorldArea !== area) updateRemoteWorld(undefined);
    latest = {x,y,dx,dy,walk,swing,area,dead,moving,level,life,at:now};
    publishLocal();
  };
  imports.env.online_follows_leader = area => {
    if (!self || !leader || leader === self) return 0;
    const p = snapshot?.state?.game?.players?.[leader];
    return p && p.area === area ? 1 : 0;
  };
  imports.env.online_in_room = () => self ? 1 : 0;
  imports.env.online_text = (kind, i, ptr, cap) => {
    let t = '';
    if (kind === 0) t = self ? (code || '') : '';
    else { const r = remotes[i]; t = r ? (cleanText(snapshot?.state?.players?.find(p => p.playerId === r.id)?.displayName) || 'Exile') : ''; }
    const bytes = encoder.encode(t).subarray(0, cap);
    new Uint8Array(wasm_memory.buffer, ptr, bytes.length).set(bytes);
    return bytes.length;
  };
  imports.env.online_action = kind => {
    if (kind === 1) invite.onclick();
    else if (kind === 2) leave.onclick();
    else if (kind === 3) play.onclick();
  };
  imports.env.online_is_leader = () => self && leader === self ? 1 : 0;
  imports.env.online_world_revision = () => remoteWorldRevision;
  imports.env.online_world_length = () => remoteWorldBytes.length;
  imports.env.online_world_read = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len).set(remoteWorldBytes.subarray(0, len));
  imports.env.online_world_ack = (revision, accepted) => {
    if (revision === remoteWorldRevision) { ui.dataset.worldRevision = String(revision); ui.dataset.worldAccepted = String(accepted); }
  };
  imports.env.online_hit_publish = (ptr, len) => {
    const bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
    try {
      const hits = JSON.parse(decoder.decode(bytes));
      if (!Array.isArray(hits) || hits.length === 0) return;
      pendingHits = hits.slice(0, 10).map(h => ({ from: self?.id || '', area: h.area|0, seed: h.seed|0, sequence: h.sequence|0, enemy: h.enemy|0, damage: +h.damage || 0 }));
    } catch (e) { pendingHits = []; }
  };
  imports.env.online_hit_length = () => encoder.encode(JSON.stringify(hitQueue)).length;
  imports.env.online_hit_read = (ptr, len) => {
    const bytes = encoder.encode(JSON.stringify(hitQueue));
    new Uint8Array(wasm_memory.buffer, ptr, len).set(bytes);
    hitQueue = [];
  };
  imports.env.online_world_publish = (ptr, len) => {
    if (leader !== self) return;
    if (len > 3600) { localWorld = undefined; showError(new Error('Снимок мира слишком велик для комнаты')); return; }
    try {
      const frame = JSON.parse(decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len)));
      if (frame.v !== 1 || !Array.isArray(frame.mobs) || frame.mobs.length > 60 || frame.area !== latest?.area) return;
      localWorld = frame;
      publishLocal();
    } catch (e) { showError(e); }
  };
  imports.env.online_count = () => remotes.length;
  imports.env.online_field = (i,field) => {
    const r = remotes[i]; if (!r) return 0;
    const p = smoother?.get(r.id); if (!p) return 0;
    return [p.x,p.y,r.dx,r.dy,r.walk,r.moving,r.swing > 0 ? 1-r.swing/0.2 : 0,r.area,r.dead,r.level,r.life,r.id === leader ? 1 : 0][field] || 0;
  };
}});
async function start() {
  try {
    const game = await init({ allowLocalhost: true });
    storage = game.storage;
    const saved = await storage.get('character-v1');
    if (saved !== undefined) { saveBytes = encoder.encode(JSON.stringify(saved)); saveState = 2; }
    else saveState = 1;
    client = createMultiplayerClient(game, {
      onStatus(s) { if (s === 'closed') { self = undefined; leader = undefined; localWorld = undefined; updateRemoteWorld(undefined); remotes = []; chat.hidden = true; } status.textContent = `Сеть: ${s}`; },
      onReady(id, roomCode) { if (code && code !== roomCode) chatLog.replaceChildren(); self = id; leader = undefined; localWorld = undefined; updateRemoteWorld(undefined); code = roomCode; errorText = ''; invite.hidden = false; leave.hidden = false; play.hidden = true; chat.hidden = false; refresh(); },
      onSnapshot(s) {
        snapshot = s;
        const nextLeader = s.state?.players?.find(p => p.connected)?.playerId;
        if (nextLeader !== leader) { leader = nextLeader; localWorld = undefined; updateRemoteWorld(undefined); }
        const states = s.state?.game?.players || {};
        updateRemoteWorld(leader && leader !== self ? states[leader]?.world : undefined);
        hitQueue = [];
        for (const [id, p] of Object.entries(states)) {
          if (id === self || !p || !Array.isArray(p.hits)) continue;
          for (const hit of p.hits.slice(0, 10)) {
            if (typeof hit?.enemy !== 'number' || typeof hit?.damage !== 'number' || !Number.isFinite(hit.damage) || hit.damage <= 0 || hit.damage > 10000) continue;
            hitQueue.push({ from: id, area: p.area|0, seed: hit.seed|0, sequence: hit.sequence|0, enemy: hit.enemy|0, damage: hit.damage });
          }
        }
        remotes = Object.entries(states).filter(([id,p]) => id !== self && p && Number.isFinite(p.x) && Number.isFinite(p.y)).map(([id,p]) => ({ id, ...p }));
        for (const p of remotes) smoother.push(p.id, { x:p.x, y:p.y });
        smoother.retain(remotes.map(p=>p.id)); refresh();
      },
      onMessage(from, message) {
        const text = cleanText(message?.text);
        if (!text) return;
        const name = cleanText(snapshot?.state?.players?.find(p => p.playerId === from)?.displayName) || 'Игрок';
        appendChat(name, text);
      },
      onError: showError,
    });
    smoother = new Smoother({ intervalMs: client.tickMs, snapDistance: 10 });
    ready = true; play.disabled = false;
    const roomCode = new URL(location.href).searchParams.get('room');
    if (roomCode) await client.joinRoom({ roomCode });
    else refresh();
  } catch (e) {
    // No OhMyGame service (for example on GitHub Pages): play solo and keep the
    // character in this browser's local storage.
    if (!saveState) {
      storage = {
        async get(key) { const v = localStorage.getItem('ashen-' + key); return v === null ? undefined : JSON.parse(v); },
        async set(key, value) { localStorage.setItem('ashen-' + key, JSON.stringify(value)); },
      };
      try {
        const saved = await storage.get('character-v1');
        if (saved !== undefined) { saveBytes = encoder.encode(JSON.stringify(saved)); saveState = 2; } else saveState = 1;
        play.hidden = true;
        status.textContent = 'Одиночная игра · сохранение в браузере';
        return;
      } catch (err) { saveState = -1; offline.hidden = false; }
    }
    showError(e);
  }
}
offline.onclick = () => { savingEnabled = false; saveState = 1; offline.hidden = true; status.textContent = 'Игра без сохранения'; };
play.onclick = async () => { if (!ready) return; play.disabled = true; errorText = ''; try { await client.quickPlay(); } catch(e) { showError(e); } finally { play.disabled = false; } };
leave.onclick = async () => { try { await client.leave(); self = undefined; leader = undefined; localWorld = undefined; updateRemoteWorld(undefined); remotes = []; leave.hidden = invite.hidden = chat.hidden = true; chatLog.replaceChildren(); play.hidden = false; refresh(); } catch(e) { showError(e); } };
invite.onclick = async () => { const url = new URL(location.href); url.searchParams.set('room', code); try { await navigator.clipboard.writeText(url.href); status.textContent = 'Ссылка приглашения скопирована'; } catch { status.textContent = `Код комнаты: ${code}`; } };
chatForm.onsubmit = event => {
  event.preventDefault();
  const text = cleanText(chatInput.value);
  if (!text || !client || !self) return;
  try { if (client.emit({text})) { appendChat('Вы', text); chatInput.value = ''; } else showError(new Error('Нет соединения с комнатой')); }
  catch (e) { showError(e); }
};
chatInput.addEventListener('keydown', event => event.stopPropagation());
chatInput.addEventListener('keyup', event => event.stopPropagation());
chatInput.addEventListener('keypress', event => event.stopPropagation());
window.addEventListener('beforeunload', () => client?.dispose());
start();
