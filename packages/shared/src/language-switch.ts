import type { Language } from './i18n';

export interface LanguageSwitchDeps {
  /** The language Me has now. */
  current: () => Language;
  /** Puts a language on screen and in the app's Me. */
  show: (language: Language) => void;
  /** Saves it to the User (`PATCH /me`). */
  save: (language: Language) => Promise<unknown>;
}

interface Failure {
  error: unknown;
}

export interface LanguageSwitch {
  /**
   * Shows `language` at once, then saves it. Saves run one at a time and only the last choice is
   * sent, so the server ends on what is on screen. If that save fails, the last saved language is
   * shown again and the promise rejects; a choice overtaken by a newer one resolves quietly.
   */
  switchTo: (language: Language) => Promise<void>;
  /**
   * Call it when asking for Me. Called again with the answer, what it returns says whether a switch
   * was under way meanwhile: the answer's language may then be older than the one on screen.
   */
  watch: () => () => boolean;
}

/** What both apps do when a signed-in User switches language. One per Session. */
export function createLanguageSwitch({ current, show, save }: LanguageSwitchDeps): LanguageSwitch {
  /** The language the server has, known from the first switch on. */
  let saved: Language | undefined;
  let last = 0;
  let pending = 0;
  /** The latest save, which the next one waits for. Never rejects. */
  let saving: Promise<Failure | undefined> = Promise.resolve(undefined);

  /** Saves `language` once `previous` is done, unless a newer choice has overtaken it. */
  async function saveAfter(previous: Promise<unknown>, language: Language, turn: number): Promise<Failure | undefined> {
    await previous;
    if (turn !== last) return undefined;
    try {
      await save(language);
      saved = language;
      return undefined;
    } catch (error) {
      // A newer choice is on screen, and its own save follows.
      if (turn !== last) return undefined;
      if (saved !== undefined) show(saved);
      return { error };
    }
  }

  return {
    async switchTo(language) {
      // Nothing is being saved, so Me holds what the server does.
      if (pending === 0) saved = current();
      last += 1;
      pending += 1;
      show(language);
      saving = saveAfter(saving, language, last);
      const failure = await saving;
      pending -= 1;
      if (failure) throw failure.error;
    },
    watch() {
      const wasSaving = pending > 0;
      const since = last;
      return () => wasSaving || last !== since;
    },
  };
}
