/** An Edition's or a candidate's authors, on one line. */
export const authorNames = (authors: readonly (string | { name: string })[]) =>
  authors.map((author) => (typeof author === 'string' ? author : author.name)).join(', ');
