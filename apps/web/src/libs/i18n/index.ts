import i18next, { type i18n } from 'i18next';
import LanguageDetector from 'i18next-browser-languagedetector';
import { initReactI18next, useTranslation } from 'react-i18next';

import { isLanguage, languages, resources as sharedResources, type Language } from '@shelf/shared';

import { registered, type Namespaces } from './registry';

/** Where the User's choice of language is kept on this browser (read by the detector). */
const choiceKey = 'i18nextLng';

/** The language on screen. */
export function shownLanguage(instance: i18n): Language {
  return isLanguage(instance.resolvedLanguage) ? instance.resolvedLanguage : 'fr';
}

/** The language shown, following a change of it: what dates, lists and order go by. */
export function useLanguage(): Language {
  return shownLanguage(useTranslation().i18n);
}

/**
 * Puts a language on screen, picked by the User or adopted from Me: every string follows at once,
 * and it is kept on this browser, over its language, for later visits and after sign-out. Nothing
 * goes to the server: once signed in, `useSwitchLanguage` saves it to the User too.
 */
export function chooseLanguage(instance: i18n, language: Language): void {
  try {
    localStorage.setItem(choiceKey, language);
  } catch {
    // Storage refused (private mode, quota): the choice lasts until the page is closed.
  }
  if (shownLanguage(instance) !== language) void instance.changeLanguage(language);
}

/** Per language: the shared `domain` and `errors` namespaces, and what the `i18n` folders registered. */
function resources() {
  return { fr: { ...sharedResources.fr, ...registered.fr }, en: { ...sharedResources.en, ...registered.en } };
}

declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'app';
    fallbackNS: 'app';
    resources: (typeof sharedResources)['fr'] & Namespaces;
  }
}

/** What the app's instances and the blog's pages share: everything but the language. */
function options() {
  return {
    resources: resources(),
    fallbackLng: 'fr',
    ns: Object.keys(resources().fr),
    defaultNS: 'app' as const,
    // A plain word (cancel, save…) is written once, in `app`: a folder says it only to say it otherwise.
    fallbackNS: 'app' as const,
    interpolation: { escapeValue: false }, // React escapes
    // Resources are bundled, so init finishes before the caller returns.
    initAsync: false,
  };
}

/** For a domain term inside a sentence, where it is written in lower case: `$t(domain:library, lowercase)`. */
function addFormats(instance: i18n): i18n {
  instance.services.formatter?.add('lowercase', (value: unknown, language?: string) => String(value).toLocaleLowerCase(language));
  return instance;
}

/** An instance in one given language, for a page rendered outside a browser (the blog's Worker). */
export function createStaticI18n(language: Language): i18n {
  const instance = i18next.createInstance();
  void instance.use(initReactI18next).init({ ...options(), lng: language });
  return addFormats(instance);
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
      ...options(),
      // No `lng`: it would switch the detector off.
      supportedLngs: languages,
      nonExplicitSupportedLngs: true, // fr-CH reads as fr
      load: 'languageOnly',
      detection: {
        order: ['localStorage', 'navigator'],
        lookupLocalStorage: choiceKey,
        // Only a choice or Me's language is stored (`chooseLanguage`), not the detected language, so a
        // browser whose language changes later is followed.
        caches: [],
      },
    });
  return addFormats(instance);
}
