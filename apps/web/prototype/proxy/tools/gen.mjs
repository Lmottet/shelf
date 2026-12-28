/* node gen.mjs <space> <out> <seed> <prompt> : one anonymous request to a public Gradio space, with the two plain cut-outs */
import fs from 'node:fs';

const [, , space, out, seed, prompt] = process.argv;
const S = {
  klein4: [
    'https://black-forest-labs-flux-2-klein-4b.hf.space',
    'infer',
    (g, p, s) => [p, g, 'Distilled (4 steps)', s, false, 1024, 1024, 4, 1, false],
  ],
  klein9: [
    'https://black-forest-labs-flux-2-klein-9b.hf.space',
    'generate',
    (g, p, s) => [p, g, 'Distilled (4 steps)', s, false, 1024, 1024, 4, 1, false],
  ],
  qwenfast: ['https://linoyts-qwen-image-edit-2511-fast.hf.space', 'infer', (g, p, s) => [g, p, s, false, 1, 4, 1024, 1024, false]],
  qwen: ['https://qwen-qwen-image-edit-2511.hf.space', 'infer', (g, p, s) => [g, p, s, false, 4, 40, 1024, 1024, false]],
}[space];
const [base, fn, args] = S,
  refs = (process.env.REFS ?? 'ref-front.jpg,ref-loaf.jpg').split(',');
const form = new FormData();
refs.forEach((f, i) => form.append('files', new Blob([fs.readFileSync(f)], { type: 'image/jpeg' }), `cat-${i + 1}.jpg`));
const up = await fetch(`${base}/gradio_api/upload`, { method: 'POST', body: form, signal: AbortSignal.timeout(40000) });
if (!up.ok) {
  console.log(out, 'upload', up.status, (await up.text()).slice(0, 200));
  process.exit(1);
}
const gallery = (await up.json()).map((path) => ({ image: { path, meta: { _type: 'gradio.FileData' } }, caption: null }));
const call = await fetch(`${base}/gradio_api/call/${fn}`, {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({ data: args(gallery, prompt, Number(seed)) }),
});
const { event_id } = await call.json().catch(() => ({}));
if (!event_id) {
  console.log(out, 'call', call.status);
  process.exit(1);
}
const res = await fetch(`${base}/gradio_api/call/${fn}/${event_id}`, { signal: AbortSignal.timeout(100000) });
const text = await res.text();
const done = text.match(/event: complete\s+data: (.*)/);
if (!done) {
  console.log(out, 'failed:', text.slice(-400));
  process.exit(1);
}
const found = JSON.stringify(JSON.parse(done[1])).match(/"url":"([^"]+)"/);
const img = Buffer.from(await (await fetch(found[1])).arrayBuffer());
fs.writeFileSync(`gen/${out}.bin`, img);
console.log(out, 'ok', img.length);
