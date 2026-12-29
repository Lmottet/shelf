import type { Language } from '@shelf/shared';

/** The languages offered by hand, by the codes the providers store. */
export const bookLanguages = ['eng', 'fre', 'spa', 'ger', 'ita', 'dut', 'por', 'swe', 'dan', 'nor', 'pol', 'rus', 'jpn', 'chi', 'kor', 'ara', 'lat'];

/** A 3-letter code as a name in the language shown, or the code where the browser has none. */
export function languageName(code: string, language: Language): string {
  try {
    return new Intl.DisplayNames([language], { type: 'language' }).of(code) ?? code;
  } catch {
    return code;
  }
}
