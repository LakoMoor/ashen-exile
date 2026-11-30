// Rebuild when inputs have changed; an already-current build starts immediately.
import { createServer } from 'node:http';
import { readFile, stat, readdir } from 'node:fs/promises';

async function newest(path) {
  const info = await stat(path);
  if (!info.isDirectory()) return info.mtimeMs;
  const children = await readdir(path);
  return Math.max(info.mtimeMs, ...(await Promise.all(children.map(name => newest(`${path}/${name}`)))));
}
let rebuild = false;
try {
  const inputs = await Promise.all(['src', 'web', 'public/manifest.json', 'Cargo.toml', 'Cargo.lock', 'tools/build.mjs'].map(newest));
  const outputs = await Promise.all(['dist/index.html', 'dist/online.js', 'dist/ashen-exile.wasm', 'dist/manifest.json'].map(p => stat(p)));
  rebuild = Math.max(...inputs) > Math.min(...outputs.map(s => s.mtimeMs));
} catch { rebuild = true; }
if (rebuild) await import('./build.mjs');

const types = { html: 'text/html', js: 'text/javascript', wasm: 'application/wasm', json: 'application/json' };
const files = ['index.html', 'mq_js_bundle.js', 'ashen-exile.wasm', 'online.js', 'manifest.json'];
createServer(async (req, res) => {
  const name = new URL(req.url, 'http://x').pathname.slice(1) || 'index.html';
  if (!files.includes(name) && !/^ohmygame\/[a-z0-9-]+\.js$/i.test(name)) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': types[name.split('.').pop()], 'cache-control': 'no-store' });
  res.end(await readFile('dist/' + name));
}).listen(Number(process.env.PORT || 5173), process.env.HOST || '127.0.0.1');
