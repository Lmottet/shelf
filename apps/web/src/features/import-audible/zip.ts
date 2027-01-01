// Reads named files out of a zip, without the rest of it: Amazon's export holds billing and devices too.

const END_OF_DIRECTORY = 0x06_05_4b_50;
const DIRECTORY_ENTRY = 0x02_01_4b_50;
const STORED = 0;
const DEFLATED = 8;

async function inflate(data: Uint8Array<ArrayBuffer>): Promise<string> {
  const inflated = new Response(data).body?.pipeThrough(new DecompressionStream('deflate-raw'));
  return new Response(inflated).text();
}

/** The text of each file whose name, without its folders, is wanted. Throws on what is not a zip. */
export async function readFromZip(buffer: ArrayBuffer, wanted: readonly string[]): Promise<Map<string, string>> {
  const view = new DataView(buffer);
  let end = buffer.byteLength - 22;
  while (end >= 0 && view.getUint32(end, true) !== END_OF_DIRECTORY) end -= 1;
  if (end < 0) throw new Error('not a zip');

  const found = new Map<string, string>();
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  for (let entry = 0; entry < count; entry += 1) {
    if (view.getUint32(at, true) !== DIRECTORY_ENTRY) throw new Error('not a zip');
    const method = view.getUint16(at + 10, true);
    const size = view.getUint32(at + 20, true);
    const nameLength = view.getUint16(at + 28, true);
    const local = view.getUint32(at + 42, true);
    const name =
      new TextDecoder()
        .decode(new Uint8Array(buffer, at + 46, nameLength))
        .split('/')
        .at(-1) ?? '';
    at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
    if (!wanted.includes(name) || (method !== STORED && method !== DEFLATED)) continue;
    // The local header has its own name and extra lengths.
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
    const data = new Uint8Array(buffer, start, size);
    found.set(name, method === STORED ? new TextDecoder().decode(data) : await inflate(data));
  }
  return found;
}
