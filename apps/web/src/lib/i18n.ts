import i18next, { type i18n } from 'i18next';
import LanguageDetector from 'i18next-browser-languagedetector';
import { initReactI18next } from 'react-i18next';

import { resources as sharedResources } from '@shelf/shared';

import { en } from '@/locales/en';
import { fr } from '@/locales/fr';

export const languages = ['fr', 'en'] as const;
export type Language = (typeof languages)[number];

export function isLanguage(value: unknown): value is Language {
  return languages.includes(value as Language);
}

/** Where the User's choice of language is kept on this browser (read by the detector). */
const choiceKey = 'i18nextLng';

/**
 * The User picked a language (the language switcher): every string follows at once, and the
 * choice is kept on this browser, over its language, for later visits. Nothing goes to the server.
 */
export function chooseLanguage(instance: i18n, language: Language): void {
  try {
    localStorage.setItem(choiceKey, language);
  } catch {
    // Storage refused (private mode, quota): the choice lasts until the page is closed.
  }
  void instance.changeLanguage(language);
}

/** Per language: the shared `domain` and `errors` namespaces, then the app's own. */
export const resources = {
  fr: { ...sharedResources.fr, ...fr },
  en: { ...sharedResources.en, ...en },
} as const;

declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'common';
    resources: (typeof resources)['fr'];
  }
}

/**
 * A new i18next instance (one per app, one per test), ready on return. The language is a choice
 * stored on this browser if there is one, else the browser's, else French.
 */
export function createI18n(): i18n {
  const instance = i18next.createInstance();
  // The language in use (fr, en), not the browser's tag (en-US), for <html lang>.
  instance.on('languageChanged', (language) => {
    document.documentElement.lang = instance.resolvedLanguage ?? language;
  });
  void instance
    .use(LanguageDetector)
    .use(initReactI18next)
    .init({
      resources,
      // No `lng`: it would switch the detector off.
      supportedLngs: languages,
      nonExplicitSupportedLngs: true, // fr-CH reads as fr
      load: 'languageOnly',
      fallbackLng: 'fr',
      ns: Object.keys(resources.fr),
      defaultNS: 'common',
      interpolation: { escapeValue: false }, // React escapes
      detection: {
        order: ['localStorage', 'navigator'],
        lookupLocalStorage: choiceKey,
        // Only an explicit choice is stored (`chooseLanguage`), not the detected language, so a
        // browser whose language changes later is followed.
        caches: [],
      },
      // Resources are bundled, so init finishes before this function returns.
      initAsync: false,
    });
  // For a domain term inside a sentence, where French writes it in lower case:
  // `$t(domain:library, lowercase)`.
  instance.services.formatter?.add('lowercase', (value: unknown, language?: string) => String(value).toLocaleLowerCase(language));
  return instance;
}
