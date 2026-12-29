import MarkdownIt from 'markdown-it';

// Raw HTML stays off (ADR 0013): a tag in a Post shows as text. markdown-it itself refuses
// `javascript:` and other script links.
const markdown = new MarkdownIt({ html: false });

// The title is the page's one `h1`: a `#` in the text is a section.
markdown.core.ruler.push('section_headings', ({ tokens }) => {
  for (const token of tokens) {
    if (token.type.startsWith('heading_') && token.tag === 'h1') token.tag = 'h2';
  }
});

// The images after the first screen wait until a reader gets near them.
markdown.core.ruler.push('lazy_images', ({ tokens }) => {
  const inline = tokens.flatMap((token) => token.children ?? []);
  for (const child of inline) {
    if (child.type === 'image') child.attrSet('loading', 'lazy');
  }
});

export const renderMarkdown = (body: string): string => markdown.render(body);
