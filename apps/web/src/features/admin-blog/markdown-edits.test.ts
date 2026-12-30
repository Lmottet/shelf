import { describe, expect, it } from 'vitest';

import { block, emphasis, enter, image, link, pasteOver, type Edit } from './markdown-edits';

/** A text with its selection between `[[` and `]]`, or a caret at `|`. */
function marked(text: string): [string, number, number] {
  const caret = text.indexOf('|^');
  if (caret !== -1) return [text.replace('|^', ''), caret, caret];
  const start = text.indexOf('[[');
  const end = text.indexOf(']]') - 2;
  return [text.replace('[[', '').replace(']]', ''), start, end];
}

function after(text: string, edit: Edit | null) {
  if (!edit) return null;
  const result = text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  const [start, end] = edit.select;
  return start === end
    ? `${result.slice(0, start)}|^${result.slice(start)}`
    : `${result.slice(0, start)}[[${result.slice(start, end)}]]${result.slice(end)}`;
}

const run = (input: string, command: (text: string, start: number, end: number) => Edit | null) => {
  const [text, start, end] = marked(input);
  return after(text, command(text, start, end));
};

describe('bold and italic', () => {
  it.each([
    ['a [[word]] b', '**', 'a **[[word]]** b'],
    ['a **[[word]]** b', '**', 'a [[word]] b'],
    ['a **[[word]]** b', '*', 'a ***[[word]]*** b'],
    ['a ***[[word]]*** b', '*', 'a **[[word]]** b'],
    ['a *[[word]]* b', '*', 'a [[word]] b'],
    ['a |^ b', '*', 'a *|^* b'],
  ] as const)('turns %s with %s into %s', (input, marker, output) => {
    expect(run(input, (text, start, end) => emphasis(text, start, end, marker))).toBe(output);
  });
});

describe('lines', () => {
  it.each([
    ['one\ntw|^o', 'heading', 'one\n## two|^'],
    ['## two|^', 'heading', 'two|^'],
    ['[[one\ntwo\n]]three', 'bullet', '[[- one\n- two]]\nthree'],
    ['[[- one\n- two]]', 'number', '[[1. one\n2. two]]'],
    ['[[one\ntwo]]', 'quote', '[[> one\n> two]]'],
    ['|^', 'bullet', '- |^'],
  ] as const)('turns %s into a %s', (input, kind, output) => {
    expect(run(input, (text, start, end) => block(text, start, end, kind))).toBe(output);
  });
});

describe('links', () => {
  it('wraps words and leaves the address to type', () => {
    expect(run('see [[this]]', link)).toBe('see [this]([[https://]])');
  });

  it('wraps an address and leaves the words to type', () => {
    expect(run('[[https://example.org]]', link)).toBe('[|^](https://example.org)');
  });

  it('links selected words to an address pasted over them, and only then', () => {
    expect(run('[[this]]', (text, start, end) => pasteOver(text, start, end, ' https://example.org '))).toBe('[this](https://example.org)|^');
    expect(run('[[this]]', (text, start, end) => pasteOver(text, start, end, 'words'))).toBeNull();
    expect(run('|^', (text, start, end) => pasteOver(text, start, end, 'https://example.org'))).toBeNull();
  });
});

describe('Enter', () => {
  it.each([
    ['- one|^', '- one\n- |^'],
    ['  * one|^', '  * one\n  * |^'],
    ['9. nine|^', '9. nine\n10. |^'],
    ['> said|^', '> said\n> |^'],
    ['- one\n- |^', '- one\n\n|^'],
    ['- |^', '|^'],
  ])('continues or ends %s', (input, output) => {
    expect(run(input, enter)).toBe(output);
  });

  it.each(['plain|^', '-|^ one', '[[- one]]'])('leaves %s to the browser', (input) => {
    expect(run(input, enter)).toBeNull();
  });
});

it('keeps an image’s description from ending it', () => {
  expect(image('https://img.test/a.png', 'a [cat]\n\\o/')).toBe(String.raw`![a \[cat\] \\o/](https://img.test/a.png)`);
});
