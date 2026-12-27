/** Lower case and without accents, so that "ete" finds "Été". */
function fold(text: string): string {
  return text
    .normalize('NFD')
    .replaceAll(/\p{Diacritic}/gu, '')
    .toLowerCase();
}

/** Whether what was typed is in any of the texts. */
export function hasText(typed: string, texts: readonly string[]): boolean {
  const wanted = fold(typed.trim());
  return texts.some((text) => fold(text).includes(wanted));
}
