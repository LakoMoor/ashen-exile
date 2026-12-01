// Compiles the game to wasm and writes a static site into dist/.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, cpSync } from 'node:fs';

execFileSync('cargo', ['build', '--release', '--target', 'wasm32-unknown-unknown'], { stdio: 'inherit' });
mkdirSync('dist', { recursive: true });
for (const f of ['web/index.html', 'web/mq_js_bundle.js', 'web/app.webmanifest', 'web/icon.svg', 'web/icon-192.png', 'web/icon-512.png']) copyFileSync(f, 'dist/' + f.slice(4));
copyFileSync('target/wasm32-unknown-unknown/release/ashen-exile.wasm', 'dist/ashen-exile.wasm');

copyFileSync('web/online.js', 'dist/online.js');
copyFileSync('public/manifest.json', 'dist/manifest.json');
cpSync('src/ohmygame', 'dist/ohmygame', { recursive: true });
