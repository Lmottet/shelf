/* Proxy's loaf from the original photo. Coordinates below are on a 980 px square, scaled by S. */
import sharp from 'sharp';

const w = 1400,
  h = 1400,
  N = w * h,
  S = w / 980;
const poly = async (pts, blur = 0) => {
  let i = sharp(
    Buffer.from(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="100%" height="100%"/><path d="${pts}" transform="scale(${S})" fill="#fff"/></svg>`,
    ),
  ).greyscale();
  if (blur) i = i.blur(blur);
  return i.raw().toBuffer();
};
const rgb = await sharp('../cat/20.jpg').resize(w, h).removeAlpha().raw().toBuffer();
const auto = await sharp('mask20.png').resize(w, h).greyscale().raw().toBuffer();
/* everything that can be him: left of his chest, above the line he rests on */
const allowed = await poly(
  'M0 0H846V318C866 352 888 384 908 414C930 448 944 496 944 556C944 636 926 716 898 776C884 806 870 832 846 843C700 872 480 912 330 940C290 946 240 940 200 926L0 860Z',
);
/* under the belly the blanket hid him: fill it, he is black there */
const under = await poly(
  'M200 926C240 940 290 946 330 940C480 912 700 872 852 842C870 832 884 806 898 776C926 716 944 636 944 556C944 496 930 448 908 414C888 384 866 352 846 318L800 560L560 700L300 800Z',
);
const paw = await poly('M892 548H980V980H880L905 800L890 690Z');
const blanket = await poly('M250 940L380 880L470 885L525 850L545 812L600 806L660 838L700 818L850 835L980 800V980H200Z');
const M = new Float32Array(N);
for (let i = 0; i < N; i++) {
  M[i] = Math.max(Math.min(auto[i], allowed[i]), under[i]);
}
{
  const soft = await sharp(Buffer.from(Uint8Array.from(M)), { raw: { width: w, height: h, channels: 1 } })
    .blur(13)
    .toColourspace('b-w')
    .raw()
    .toBuffer();
  for (let i = 0; i < N; i++) {
    const x = (i % w) / S,
      y = Math.floor(i / w) / S;
    const head = Math.max(0, Math.min(1, (1.15 - Math.hypot((x - 660) / 300, (y - 250) / 260)) / 0.2));
    const v = Math.max(0, Math.min(255, (soft[i] - 122) * 22));
    M[i] = M[i] * head + v * (1 - head);
  }
}
const C = [0, 1, 2].map((c) => Float32Array.from({ length: N }, (_, i) => rgb[3 * i + c]));
/* known fur: well inside the automatic outline, not tabby paw, not blanket */
let ring = Uint8Array.from({ length: N }, (_, i) => (auto[i] > 250 && allowed[i] > 250 && paw[i] < 10 && blanket[i] < 10 ? 1 : 0));
for (let s = 0; s < 9; s++) {
  const n = ring.slice();
  for (let y = 1; y < h - 1; y++)
    for (let x = 1; x < w - 1; x++) {
      const i = y * w + x;
      if (ring[i] && !(ring[i - 1] && ring[i + 1] && ring[i - w] && ring[i + w])) n[i] = 0;
    }
  ring = n;
}
for (let i = 0; i < N; i++) {
  const y = Math.floor(i / w) / S;
  if (y < 330 && (i % w) / S > 385 && auto[i] > 253) ring[i] = 1;
}
const real = ring.slice();
for (let s = 0; s < 170; s++) {
  const n = ring.slice();
  let any = 0;
  for (let y = 1; y < h - 1; y++)
    for (let x = 1; x < w - 1; x++) {
      const i = y * w + x;
      if (ring[i] || M[i] < 2) continue;
      let c = 0;
      const a = [0, 0, 0];
      for (const j of [i - 1, i + 1, i - w, i + w, i - w - 1, i - w + 1, i + w - 1, i + w + 1])
        if (ring[j]) {
          c++;
          for (let k = 0; k < 3; k++) a[k] += C[k][j];
        }
      if (c) {
        for (let k = 0; k < 3; k++) C[k][i] = a[k] / c;
        n[i] = 1;
        any = 1;
      }
    }
  ring = n;
  if (!any) break;
}
for (let k = 0; k < 3; k++) {
  const b = await sharp(Buffer.from(Uint8Array.from(C[k], (v) => Math.max(0, Math.min(255, v)))), { raw: { width: w, height: h, channels: 1 } })
    .blur(22)
    .toColourspace('b-w')
    .raw()
    .toBuffer();
  for (let i = 0; i < N; i++) {
    const y = Math.floor(i / w) / S;
    if (!real[i] && M[i] > 1 && ((y > 600 && (i % w) / S > 330) || (i % w) / S > 820)) C[k][i] = Math.min(b[i], 26);
  }
}
const lum = (i) => 0.3 * C[0][i] + 0.59 * C[1][i] + 0.11 * C[2][i];
const L0 = Float32Array.from({ length: N }, (_, i) => lum(i));
/* soft-sector Kuwahara steered by luminance, applied to colour */
function painterly(src, r) {
  const G = Float32Array.from({ length: N }, (_, i) => 0.3 * src[0][i] + 0.59 * src[1][i] + 0.11 * src[2][i]);
  const sect = Array.from({ length: 8 }, () => ({ j: [], g: [], t: 0 }));
  for (let dy = -r; dy <= r; dy++)
    for (let dx = -r; dx <= r; dx++) {
      const d = Math.hypot(dx, dy);
      if (d > r) continue;
      const g = Math.exp(-(d * d) / (r * r * 0.5));
      for (let k = 0; k < 8; k++) {
        let a = Math.atan2(dy, dx) - (k * Math.PI) / 4;
        a = Math.atan2(Math.sin(a), Math.cos(a));
        const c = d < 0.5 ? 0.125 : Math.max(0, 1 - Math.abs(a) / (Math.PI / 4));
        if (c > 0.05) {
          sect[k].j.push(dy * w + dx);
          sect[k].g.push(g * c);
          sect[k].t += g * c;
        }
      }
    }
  const o = src.map(() => new Float32Array(N));
  for (let y = r; y < h - r; y++)
    for (let x = r; x < w - r; x++) {
      const i = y * w + x;
      if (M[i] < 2) continue;
      let B = 0,
        a0 = 0,
        a1 = 0,
        a2 = 0;
      for (const s of sect) {
        let q = 0,
          m = 0,
          c0 = 0,
          c1 = 0,
          c2 = 0;
        for (let e = 0; e < s.j.length; e++) {
          const p = i + s.j[e],
            g = s.g[e],
            v = G[p];
          m += v * g;
          q += v * v * g;
          c0 += src[0][p] * g;
          c1 += src[1][p] * g;
          c2 += src[2][p] * g;
        }
        m /= s.t;
        q = Math.max(0, q / s.t - m * m);
        const k = 1 / (1 + (q * 0.6) ** 3);
        B += k;
        a0 += (c0 / s.t) * k;
        a1 += (c1 / s.t) * k;
        a2 += (c2 / s.t) * k;
      }
      o[0][i] = a0 / B;
      o[1][i] = a1 / B;
      o[2][i] = a2 / B;
    }
  return o;
}
console.time('paint');
const body = painterly(C, 7),
  face = painterly(C, 3);
console.timeEnd('paint');
const calm = await Promise.all(
  body.map((b) =>
    sharp(Buffer.from(Uint8Array.from(b, (v) => Math.min(255, v))), { raw: { width: w, height: h, channels: 1 } })
      .blur(7)
      .toColourspace('b-w')
      .raw()
      .toBuffer(),
  ),
);
/* whiskers: thin bright lines the brush lost, given back on the face and tuft only */
const smooth = await sharp(Buffer.from(Uint8Array.from(L0, (v) => Math.min(255, v))), { raw: { width: w, height: h, channels: 1 } })
  .median(9)
  .toColourspace('b-w')
  .raw()
  .toBuffer();
const ramp = [
  [0, [16, 12, 11]],
  [0.14, [23, 17, 15]],
  [0.32, [42, 32, 28]],
  [0.55, [84, 66, 56]],
  [0.8, [150, 124, 104]],
  [1, [226, 208, 188]],
];
const tone = (t) => {
  for (let k = 1; k < ramp.length; k++)
    if (t <= ramp[k][0]) {
      const [a, A] = ramp[k - 1],
        [b, B] = ramp[k],
        f = (t - a) / (b - a);
      return A.map((v, j) => v + (B[j] - v) * f);
    }
  return ramp.at(-1)[1];
};
for (const [name, steps] of [
  ['painted', 0],
  ['flat', 1],
]) {
  const out = Buffer.alloc(N * 4);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      if (M[i] < 2) continue;
      const X = x / S,
        Y = y / S;
      const f = Math.max(0, Math.min(1, (1.2 - Math.hypot((X - 680) / 230, (Y - 300) / 250)) / 0.35));
      const c = [0, 1, 2].map((k) => (steps ? calm : body)[k][i] * (1 - f) + face[k][i] * f);
      const l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
      let t = Math.min(1, (Math.max(0, l - 5) / 215) ** 0.85 * 1.08);
      const inEye = Math.max(
        ...[
          [638, 352, 30, 25, -0.62],
          [752, 265, 25, 30, -0.62],
        ].map(([ex, ey, rx, ry]) => Math.max(0, Math.min(1, (1.12 - Math.hypot((X - ex) / rx, (Y - ey) / ry)) / 0.12))),
      );
      if (!inEye) t *= 1 - 0.3 * Math.max(0, Math.min(1, (430 - X) / 260)); // window light on the rump, calmer
      const warm = Math.max(0, c[0] - c[2]); // copper of the ears, gold of the eyes
      if (steps) {
        const lv = [0.02, 0.1, 0.24, 0.44, 0.72];
        const e = [0.075, 0.17, 0.33, 0.56];
        let v = lv[0];
        e.forEach((cut, k) => {
          const s = Math.max(0, Math.min(1, (t - cut) / 0.012 + 0.5));
          v += (lv[k + 1] - lv[k]) * s;
        });
        t = v;
      }
      const hair = f > 0 ? Math.max(0, L0[i] - smooth[i] - 9) * Math.min(1, f * 1.4) : 0;
      const base = tone(t);
      const k = Math.min(1, warm / 22) * (1 - inEye) * 0.62;
      const eyeL = Math.min(1, Math.max(0, l - 40) / 135);
      const eye = [18 + eyeL * 205, 16 + eyeL * 198, 12 + eyeL * 138];
      const o = 4 * i;
      base.forEach((v, q) => (base[q] = v * (1 - inEye) + eye[q] * inEye));
      out[o] = Math.min(255, base[0] + k * (c[0] - l) * 1.35 + hair * 1.1);
      out[o + 1] = Math.min(255, Math.max(0, base[1] + k * (c[1] - l) * 1.35 + hair * 1.02));
      out[o + 2] = Math.min(255, Math.max(0, base[2] + k * (c[2] - l) * 1.35 + hair * 0.94));
      out[o + 3] = Math.max(0, Math.min(255, (M[i] - 90) * 2.2));
    }
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  let strokes = '';
  for (let k = 0; k < 95; k++) {
    const u = rnd() * 2 - 1,
      v = (rnd() * 2 - 1) * Math.sqrt(1 - u * u);
    const x = 880 + u * 20 - v * 4 + (rnd() - 0.5) * 6,
      y = 441 + v * 13 - u * 5 + (rnd() - 0.5) * 4;
    const len = 9 + rnd() * 13,
      a = -0.25 + v * 0.3 + (rnd() - 0.5) * 0.7;
    const x2 = x + Math.cos(a) * len,
      y2 = y + Math.sin(a) * len;
    const edge = Math.hypot(u, v);
    strokes += `<path d="M${x} ${y}Q${x + len * 0.55} ${y + Math.sin(a) * len * 0.3 - 1.5} ${x2} ${y2}" stroke="${['#f4ece0', '#e6dacb', '#cdbfaf'][Math.floor(rnd() * 3)]}" stroke-width="${1.7 - edge * 0.8}" opacity="${0.95 - edge * 0.45}"/>`;
  }
  const tuft = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><g transform="scale(${S}) translate(-9 0)" fill="none" stroke-linecap="round">${strokes}</g></svg>`,
  );
  const flatPng = await sharp(out, { raw: { width: w, height: h, channels: 4 } })
    .composite([{ input: tuft, blend: 'atop' }])
    .png()
    .toBuffer();
  await sharp(flatPng)
    .rotate(9.6, { background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .png()
    .toFile(`${name}20.png`);
}
const m = await sharp('painted20.png').metadata();
console.log(m.width, m.height);
await sharp({ create: { width: m.width * 2, height: m.height, channels: 3, background: '#8a5a38' } })
  .composite([
    { input: 'painted20.png', left: 0, top: 0 },
    { input: 'flat20.png', left: m.width, top: 0 },
  ])
  .png()
  .toFile('view20.png');
