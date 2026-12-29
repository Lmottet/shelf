import MarkdownIt from 'markdown-it';

// Raw HTML stays off (ADR 0013): a tag in a Post shows as text. markdown-it itself refuses
// `javascript:` and other script links.
const markdown = new MarkdownIt({ html: false });

export const renderMarkdown = (body: string): string => markdown.render(body);
