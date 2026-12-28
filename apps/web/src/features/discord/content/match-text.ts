import { fold } from '@/utils/fold';

/** Whether what was typed is in any of the texts. */
export function hasText(typed: string, texts: readonly string[]): boolean {
  const wanted = fold(typed.trim());
  return texts.some((text) => fold(text).includes(wanted));
}
