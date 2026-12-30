import { fold } from './fold';

/** Every word typed is in one of the texts, in any order, accents and case aside. Nothing typed matches. */
export function hasWords(typed: string, texts: readonly string[]): boolean {
  const folded = fold(texts.join('\n'));
  // And initials run together, so that "jk" finds "J. K.".
  const haystack = `${folded}\n${folded.replaceAll(/(?<!\p{L})(\p{L})\.[ \t]*(?=\p{L}(?!\p{L}))/gu, '$1')}`;
  // Dots separate like spaces, so that "j.k." finds "J. K.".
  return fold(typed.trim())
    .split(/[\s.]+/)
    .every((word) => haystack.includes(word));
}
