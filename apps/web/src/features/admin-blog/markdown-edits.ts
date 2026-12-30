// What the editor's buttons, shortcuts and keys do to the text. Each answers an edit, a range and
// what replaces it, so that the textarea can make it itself and keep it in its undo history.

export interface Edit {
  from: number;
  to: number;
  insert: string;
  /** What is selected afterwards. */
  select: [number, number];
}

const starsAt = (text: string, at: number, by: 1 | -1) => {
  let count = 0;
  while (text[at + count * by] === '*') count += 1;
  return count;
};

/** Bold (`**`) or italic (`*`) around the selection, or taken off it. */
export function emphasis(text: string, start: number, end: number, marker: '*' | '**'): Edit {
  const size = marker.length;
  const around = Math.min(starsAt(text, start - 1, -1), starsAt(text, end, 1));
  // Three stars are both; two are bold only, one italic only.
  const isThere = size === 2 ? around >= 2 : around === 1 || around === 3;
  const selected = text.slice(start, end);
  // What the edit replaces reaches past the selection when the markers go.
  const reach = isThere ? size : 0;
  const insert = isThere ? selected : `${marker}${selected}${marker}`;
  const shift = isThere ? -size : size;
  return { from: start - reach, to: end + reach, insert, select: [start + shift, end + shift] };
}

export type Block = 'heading' | 'bullet' | 'number' | 'quote';

const blocks: Record<Block, { has: RegExp; prefix: (index: number) => string }> = {
  heading: { has: /^#{1,6} /, prefix: () => '## ' },
  bullet: { has: /^[-*+] /, prefix: () => '- ' },
  number: { has: /^\d{1,9}[.)] /, prefix: (index) => `${index + 1}. ` },
  quote: { has: /^> ?/, prefix: () => '> ' },
};
const listPrefix = /^(?:[-*+] |\d{1,9}[.)] )/;

/** Makes the lines of the selection a heading, a list or a quote, or takes it off them. */
export function block(text: string, start: number, end: number, kind: Block): Edit {
  const from = text.lastIndexOf('\n', start - 1) + 1;
  // A selection ending on a new line stops before that line.
  const last = end > start && text[end - 1] === '\n' ? end - 1 : end;
  const next = text.indexOf('\n', last);
  const to = next === -1 ? text.length : next;
  const { has, prefix } = blocks[kind];
  const lines = text.slice(from, to).split('\n');
  const written = lines.filter((line) => line !== '');
  const isThere = written.length > 0 && written.every((line) => has.test(line));
  const isList = kind === 'bullet' || kind === 'number';
  const insert = lines
    .map((line, index) => {
      const bare = line.replace(isList && !isThere ? listPrefix : has, '');
      return (isThere ? '' : prefix(index)) + bare;
    })
    .join('\n');
  const after = from + insert.length;
  return { from, to, insert, select: [start === end ? after : from, after] };
}

export const isWebAddress = (text: string) => /^https?:\/\/[^\s/]\S*$/i.test(text) && URL.canParse(text);

/** A link from the selection, leaving what is still to type selected. */
export function link(text: string, start: number, end: number): Edit {
  const selected = text.slice(start, end);
  if (isWebAddress(selected)) return { from: start, to: end, insert: `[](${selected})`, select: [start + 1, start + 1] };
  const address = 'https://';
  const insert = `[${selected}](${address})`;
  const at = start + selected.length + 3;
  return { from: start, to: end, insert, select: selected ? [at, at + address.length] : [start + 1, start + 1] };
}

/** A web address pasted over selected words links them; anything else is pasted as usual. */
export function pasteOver(text: string, start: number, end: number, pasted: string): Edit | null {
  const selected = text.slice(start, end);
  const address = pasted.trim();
  if (!selected || selected.includes('\n') || isWebAddress(selected) || !isWebAddress(address)) return null;
  const insert = `[${selected}](${address})`;
  return { from: start, to: end, insert, select: [start + insert.length, start + insert.length] };
}

const item = /^(\s*)(?:([-*+])\s+|(\d{1,9})([.)])\s+|((?:>\s?)+))/;

/** Enter in a list or a quote starts the next line of it, and on an empty one ends it. */
export function enter(text: string, start: number, end: number): Edit | null {
  if (start !== end) return null;
  const from = text.lastIndexOf('\n', start - 1) + 1;
  const found = item.exec(text.slice(from, start));
  if (!found) return null;
  const [prefix, indent = '', bullet = '', number, dot = '', quote = ''] = found;
  const next = text.indexOf('\n', start);
  const isEmpty = text.slice(from + prefix.length, next === -1 ? text.length : next).trim() === '';
  // A blank line ends it: a line right under a list or a quote would still be part of it.
  const gap = from > 0 ? '\n' : '';
  if (isEmpty) return { from, to: from + prefix.length, insert: gap, select: [from + gap.length, from + gap.length] };
  const plain = bullet ? `${bullet} ` : quote;
  const marker = number === undefined ? plain : `${Number(number) + 1}${dot} `;
  const insert = `\n${indent}${marker}`;
  return { from: start, to: start, insert, select: [start + insert.length, start + insert.length] };
}

/** An image's Markdown, its description unable to end it early. */
export function image(url: string, description: string): string {
  const alt = description
    .trim()
    .replaceAll(/\s+/g, ' ')
    .replaceAll(/[[\\\]]/g, String.raw`\$&`);
  return `![${alt}](${url})`;
}

/** Puts an edit in the textarea, as typing would where the browser can, so that Ctrl+Z takes it back. */
export function applyEdit(textarea: HTMLTextAreaElement, edit: Edit, onChange: (value: string) => void) {
  textarea.focus();
  textarea.setSelectionRange(edit.from, edit.to);
  // Deprecated, and still the one way to change a textarea and keep its undo history.
  // eslint-disable-next-line @typescript-eslint/no-deprecated, sonarjs/deprecation
  const isDone = typeof document.execCommand === 'function' && document.execCommand(edit.insert ? 'insertText' : 'delete', false, edit.insert);
  if (!isDone) {
    textarea.setRangeText(edit.insert, edit.from, edit.to, 'end');
    onChange(textarea.value);
  }
  textarea.setSelectionRange(...edit.select);
}
