// An invented Audible export, never a real one.

const LIBRARY_COLUMNS = {
  ASIN: '',
  Title: 'A book',
  Authors: 'Mira Vale',
  'Acquisition Method': 'Purchase',
  'Book Series Info': 'Not Available',
  'Content Type': 'Product',
  'Is Finished': 'No',
  Language: 'en',
  'Length in Minutes': '600',
  Ownership: 'Active',
  Subtitle: 'Not Available',
};

// So that a reader meets the byte order mark the real file starts with.
const BOM = '\u{FEFF}';

const quoted = (value: string) => `"${value.replaceAll('"', '""')}"`;

const csv = (rows: readonly Record<string, string>[], columns: readonly string[]) =>
  `${BOM}${[columns, ...rows.map((row) => columns.map((column) => row[column] ?? ''))].map((line) => line.map((value) => quoted(value)).join(',')).join('\r\n')}\r\n`;

export const aLibraryCsv = (books: readonly Record<string, string>[]) =>
  csv(
    books.map((book) => ({ ...LIBRARY_COLUMNS, ...book })),
    Object.keys(LIBRARY_COLUMNS),
  );

export const aHistoryCsv = (rows: readonly Record<string, string>[]) =>
  csv(rows, ['ASIN', 'Audio Type', 'Book Length Milliseconds', 'Start Date', 'End Date', 'End Position Milliseconds', 'Start Position Milliseconds']);

/** One stretch listened, from and to a percentage of the book. */
export const listened = (asin: string, day: string, from: number, to: number, type = 'FullTitle') => ({
  ASIN: asin,
  'Audio Type': type,
  'Book Length Milliseconds': '100000',
  'End Date': day,
  'Start Position Milliseconds': String(from * 1000),
  'End Position Milliseconds': String(to * 1000),
});

/** A zip of these files, deflated. Its checksums are left blank: nothing reads them. */
export async function aZip(files: Record<string, string>): Promise<Uint8Array<ArrayBuffer>> {
  const parts: Uint8Array[] = [];
  const directory: Uint8Array[] = [];
  let offset = 0;
  const header = (size: number, fields: [number, number, 2 | 4][]) => {
    const view = new DataView(new ArrayBuffer(size));
    for (const [at, value, bytes] of fields) {
      if (bytes === 2) view.setUint16(at, value, true);
      else view.setUint32(at, value, true);
    }
    return new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
  };
  for (const [path, text] of Object.entries(files)) {
    const name = new TextEncoder().encode(path);
    const deflated = new Response(text).body?.pipeThrough(new CompressionStream('deflate-raw'));
    const data = new Uint8Array(await new Response(deflated).arrayBuffer());
    const local = header(30, [
      [0, 0x04_03_4b_50, 4],
      [8, 8, 2],
      [18, data.length, 4],
      [26, name.length, 2],
    ]);
    directory.push(
      header(46, [
        [0, 0x02_01_4b_50, 4],
        [10, 8, 2],
        [20, data.length, 4],
        [28, name.length, 2],
        [42, offset, 4],
      ]),
      name,
    );
    parts.push(local, name, data);
    offset += local.length + name.length + data.length;
  }
  const size = directory.reduce((total, part) => total + part.length, 0);
  const end = header(22, [
    [0, 0x06_05_4b_50, 4],
    [10, Object.keys(files).length, 2],
    [12, size, 4],
    [16, offset, 4],
  ]);
  const all = [...parts, ...directory, end];
  const zip = new Uint8Array(all.reduce((total, part) => total + part.length, 0));
  let at = 0;
  for (const part of all) {
    zip.set(part, at);
    at += part.length;
  }
  return zip;
}
