const EXCERPT_CHARS = 40;

/** The start of a text's first line, to name what has no name. Cut by code points. */
export function excerpt(text: string): string {
  const [line = ''] = text.trim().split('\n', 1);
  const chars = Array.from(line.trimEnd());
  const isWhole = chars.length <= EXCERPT_CHARS && line.trimEnd() === text.trim();
  return isWhole ? line.trimEnd() : `${chars.slice(0, EXCERPT_CHARS).join('').trimEnd()}…`;
}
