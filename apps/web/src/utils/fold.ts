/** Lower case, without accents or apostrophes, so that "ete" finds "Été" and "letranger" "L’Étranger". */
export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replaceAll(/\p{Diacritic}/gu, '')
    .replaceAll(/['‘’ʼ]/g, '')
    .toLowerCase();
}
