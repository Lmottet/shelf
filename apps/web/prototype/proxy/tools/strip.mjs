/* one live yawn, frames every ~0.25 s: node strip.mjs <browser> <url> <profile dir> <out.png> */
import { spawn } from 'node:child_process';

import sharp from 'sharp';

const [, , exe, url, prof, out] = process.argv,
  port = 9391,
  wait = (ms) => new Promise((r) => setTimeout(r, ms));
const b = spawn(
  exe,
  [
    '--headless=new',
    '--disable-gpu',
    '--hide-scrollbars',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${prof}`,
    '--window-size=1000,900',
    'about:blank',
  ],
  { stdio: 'ignore' },
);
let tab;
for (let i = 0; i < 40 && !tab; i++) {
  await wait(200);
  tab = await fetch(`http://127.0.0.1:${port}/json`)
    .then((r) => r.json())
    .then((l) => l.find((t) => t.type === 'page'))
    .catch(() => null);
}
const ws = new WebSocket(tab.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const pend = {},
  errors = [];
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id) pend[d.id]?.(d.result);
  else if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description);
};
const send = (method, params = {}) =>
  new Promise((r) => {
    pend[++id] = r;
    ws.send(JSON.stringify({ id, method, params }));
  });
await send('Runtime.enable');
await send('Page.enable');
await send('Page.navigate', { url });
await wait(700);
await send('Runtime.evaluate', {
  expression: "document.querySelectorAll('.extra').forEach(e=>e.style.display='none');document.querySelector('[data-do=yawn]').click()",
});
const t0 = Date.now(),
  shots = [];
while (Date.now() - t0 < 4700) {
  const t = Date.now() - t0;
  const d = (await send('Page.captureScreenshot', { clip: { x: 280, y: 0, width: 430, height: 330, scale: 0.75 } })).data;
  shots.push([t, Buffer.from(d, 'base64')]);
  await wait(Math.max(0, 260 - (Date.now() - t0 - t)));
}
console.log('frames at', shots.map((s) => (s[0] / 1000).toFixed(2)).join(' '), '| errors', errors.length, errors[0] ?? '');
const { width: w, height: h } = await sharp(shots[0][1]).metadata(),
  n = 6;
await sharp({ create: { width: n * (w + 4), height: Math.ceil(shots.length / n) * (h + 4), channels: 3, background: '#fff' } })
  .composite(shots.map((s, i) => ({ input: s[1], left: (i % n) * (w + 4), top: Math.floor(i / n) * (h + 4) })))
  .png()
  .toFile(out);
ws.close();
b.kill();
