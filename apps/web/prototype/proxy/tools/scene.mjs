import fs from 'node:fs';

import sharp from 'sharp';

const D = process.argv[2]; // the prototype folder
for (const n of ['painted', 'flat']) {
  const t = await sharp(`${n}20.png`)
    .trim({ threshold: 1 })
    .resize({ width: 1100 })
    .webp({ quality: 86, alphaQuality: 95 })
    .toFile(`${D}/proxy-loaf-${n}.webp`);
  console.log(n, t.width, t.height, Math.round(t.size / 1024) + ' KB');
}
await sharp('../cat/20.jpg').resize(900).jpeg({ quality: 85 }).toFile('photo20.jpg');
