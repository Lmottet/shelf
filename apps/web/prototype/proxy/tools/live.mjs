/* live check over DevTools: node live.mjs <browser> <url> <outdir> */
import { spawn } from 'node:child_process';
import fs from 'node:fs';

const [, , exe, url, out] = process.argv,
  port = Number(process.env.PORT ?? 9377);
fs.mkdirSync(out, { recursive: true });
const b = spawn(
  exe,
  [
    '--headless=new',
    ...(process.env.GPU ? [] : ['--disable-gpu']),
    '--hide-scrollbars',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${out}/profile`,
    '--window-size=1000,900',
    'about:blank',
  ],
  { stdio: 'ignore' },
);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let tab;
for (let i = 0; i < 40 && !tab; i++) {
  await wait(250);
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
  else if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
};
const send = (method, params = {}) =>
  new Promise((r) => {
    pend[++id] = r;
    ws.send(JSON.stringify({ id, method, params }));
  });
const ev = async (e) => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true })).result.value;
const snap = async (n) => fs.writeFileSync(`${out}/${n}.png`, Buffer.from((await send('Page.captureScreenshot')).data, 'base64'));
const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, ...extra });
await send('Runtime.enable');
await send('Page.enable');
await send('Page.navigate', { url });
await wait(900);
await snap('0-rest');
console.log(
  'fps',
  await ev(
    `new Promise(r=>{let n=0,t=performance.now(),worst=0,l=t;const f=(x)=>{n++;worst=Math.max(worst,x-l);l=x;x-t<2500?requestAnimationFrame(f):r(Math.round(n/2.5)+' frames/s, longest gap '+Math.round(worst)+' ms')};requestAnimationFrame(f)})`,
  ),
);
const eye = "document.querySelector('.cat [data-p=pupill]').getAttribute('cx')+','+document.querySelector('.cat [data-p=pupill]').getAttribute('cy')",
  box = JSON.parse(await ev("JSON.stringify(document.querySelector('.cat').getBoundingClientRect())"));
const fps =
  'new Promise(r=>{let n=0,t=performance.now();const f=(x)=>{n++;x-t<1500?requestAnimationFrame(f):r(Math.round(n/1.5))};requestAnimationFrame(f)})';
await ev("document.getElementById('still').click()");
console.log('same page with him still:', await ev(fps), 'frames/s');
await ev("document.getElementById('still').click();document.querySelectorAll('.extra').forEach(e=>e.style.display='none')");
console.log('one cat moving:', await ev(fps), 'frames/s');
await ev("document.querySelectorAll('.extra').forEach(e=>e.style.display='')");
await mouse('mouseMoved', 900, 20);
await wait(900);
console.log('pointer top right, pupil', await ev(eye));
await mouse('mouseMoved', 5, 700);
await wait(900);
console.log('pointer bottom left, pupil', await ev(eye));
const X = box.x + box.width / 2,
  Y = box.y + box.height * 0.5;
await mouse('mouseMoved', X, Y);
await wait(850);
await snap('1-hover-slow-blink');
await wait(1500);
await mouse('mousePressed', X, Y, { button: 'left', clickCount: 1 });
await mouse('mouseReleased', X, Y, { button: 'left', clickCount: 1 });
await wait(800);
console.log('click, head', await ev("document.querySelector('.cat [data-p=head]').getAttribute('transform')"));
await snap('2-click-head-up');
await ev("document.querySelector('[data-do=tail]').click()");
await wait(700);
await snap('3-tail');
await wait(500);
await snap('4-tail');
await ev("document.getElementById('still').click()");
const a = await ev("document.querySelector('.cat').innerHTML.length+document.querySelector('.cat [data-p=tailInk]').getAttribute('d')");
await wait(500);
console.log(
  'Still button holds:',
  a === (await ev("document.querySelector('.cat').innerHTML.length+document.querySelector('.cat [data-p=tailInk]').getAttribute('d')")),
);
await ev("document.getElementById('theme').click()");
await wait(300);
await snap('5-light');
console.log('errors', errors);
ws.close();
b.kill();
