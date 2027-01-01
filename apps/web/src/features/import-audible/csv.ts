/** The rows of a CSV with a header line, each by column name. Quoted fields may hold commas, quotes and line breaks. */
export function parseCsv(text: string): { columns: string[]; rows: Record<string, string>[] } {
  const source = text.replace(/^\u{FEFF}/u, '');
  const lines: string[][] = [];
  let line: string[] = [];
  let read = 0;
  // A field, quoted or not, and what ends it.
  const field = /("(?:[^"]|"")*"|(?:[^",\r\n][^,\r\n]*)?)(,|\r?\n|$)/y;
  while (read < source.length) {
    field.lastIndex = read;
    const match = field.exec(source);
    // A quote never closed: rather nothing than part of the file.
    if (!match) throw new Error('not a CSV');
    const [whole, value = '', end] = match;
    read += whole.length;
    line.push(value.startsWith('"') ? value.slice(1, -1).replaceAll('""', '"') : value);
    if (end === ',') continue;
    lines.push(line);
    line = [];
  }
  if (line.length > 0) lines.push([...line, '']);
  const [columns = [], ...rest] = lines;
  return { columns, rows: rest.map((values) => Object.fromEntries(columns.map((column, index) => [column, values[index] ?? '']))) };
}
