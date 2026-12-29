import { describe, expect, it } from 'vitest';

import examples from '../../../../packages/shared/src/rule-examples.json';
import { renderMarkdown } from './markdown';

function page(body: string) {
  return new DOMParser().parseFromString(renderMarkdown(body), 'text/html').body;
}

/** What a reader reads, on one line. A space is put after each tag, so that blocks don't run together. */
function textOf(body: string) {
  const spaced = renderMarkdown(body).replaceAll(/<\/(p|h\d|li|td|th|pre|blockquote)>/g, ' </$1>');
  const text = new DOMParser().parseFromString(spaced, 'text/html').body.textContent ?? '';
  return text.split(/\s+/).filter(Boolean).join(' ');
}

describe('a Post’s Markdown', () => {
  // The excerpt the API derives runs the same ones (apps/api/src/blog/excerpt.rs).
  it.each(examples.blogMarkdown)('reads as the excerpt does: $text', ({ markdown, text }) => {
    expect(textOf(markdown)).toBe(text);
  });

  it('sets a top heading as a section, under the page’s title', () => {
    const body = page('# Un\n\n## Deux');
    expect(body.querySelector('h1')).toBeNull();
    expect([...body.querySelectorAll('h2')].map((heading) => heading.textContent)).toEqual(['Un', 'Deux']);
  });

  it('loads an image of the text only as it is reached', () => {
    expect(page('![une carte](https://images.test/a.png)').querySelector('img')?.getAttribute('loading')).toBe('lazy');
  });
});
