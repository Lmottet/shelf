import { fold } from './fold';

/** Every word typed is in one of the texts, in any order, accents and case aside. Nothing typed matches. */
export function hasWords(typed: string, texts: readonly string[]): boolean {
  const haystack = fold(texts.join('\n'));
  // Dots separate like spaces, so that "j.k." finds "J. K.".
  return fold(typed.trim())
    .split(/[\s.]+/)
    .every((word) => haystack.includes(word));
}
