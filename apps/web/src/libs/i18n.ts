import i18next, { type i18n } from 'i18next';
import LanguageDetector from 'i18next-browser-languagedetector';
import { initReactI18next } from 'react-i18next';

import { isLanguage, languages, resources as sharedResources, type Language } from '@shelf/shared';

import * as unsavedChanges from '@/capabilities/unsaved-changes/strings';
import * as app from '@/components/strings';
import * as admin from '@/features/admin/strings';
import * as login from '@/features/auth/strings';
import * as author from '@/features/author/strings';
import * as book from '@/features/book/strings';
import * as discordLink from '@/features/discord-link/strings';
import * as discord from '@/features/discord/strings';
import * as displayName from '@/features/display-name/strings';
import * as group from '@/features/group/strings';
import * as home from '@/features/home/strings';
import * as libraryItem from '@/features/library-item/strings';
import * as library from '@/features/library/strings';
import * as meetings from '@/features/meetings/strings';
import * as memberLibrary from '@/features/member-library/strings';
import * as privacy from '@/features/privacy/strings';
import * as profile from '@/features/profile/strings';
import * as series from '@/features/series/strings';
import * as stats from '@/features/stats/strings';

/** Where the User's choice of language is kept on this browser (read by the detector). */
const choiceKey = 'i18nextLng';

/** The language on screen. */
export function shownLanguage(instance: i18n): Language {
  return isLanguage(instance.resolvedLanguage) ? instance.resolvedLanguage : 'fr';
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

/**
 * Per language: the shared `domain` and `errors` namespaces, then one namespace per feature,
 * from the `strings.ts` next to it (French is the reference, `en` satisfies its shape).
 */
export const resources = {
  fr: {
    ...sharedResources.fr,
    app: app.fr,
    login: login.fr,
    privacy: privacy.fr,
    displayName: displayName.fr,
    home: home.fr,
    admin: admin.fr,
    discord: discord.fr,
    discordLink: discordLink.fr,
    profile: profile.fr,
    library: library.fr,
    unsavedChanges: unsavedChanges.fr,
    libraryItem: libraryItem.fr,
    book: book.fr,
    author: author.fr,
    series: series.fr,
    group: group.fr,
    memberLibrary: memberLibrary.fr,
    meetings: meetings.fr,
    stats: stats.fr,
  },
  en: {
    ...sharedResources.en,
    app: app.en,
    login: login.en,
    privacy: privacy.en,
    displayName: displayName.en,
    home: home.en,
    admin: admin.en,
    discord: discord.en,
    discordLink: discordLink.en,
    profile: profile.en,
    library: library.en,
    unsavedChanges: unsavedChanges.en,
    libraryItem: libraryItem.en,
    book: book.en,
    author: author.en,
    series: series.en,
    group: group.en,
    memberLibrary: memberLibrary.en,
    meetings: meetings.en,
    stats: stats.en,
  },
} as const;

declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'app';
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
      defaultNS: 'app',
      interpolation: { escapeValue: false }, // React escapes
      detection: {
        order: ['localStorage', 'navigator'],
        lookupLocalStorage: choiceKey,
        // Only a choice or Me's language is stored (`chooseLanguage`), not the detected language, so a
        // browser whose language changes later is followed.
        caches: [],
      },
      // Resources are bundled, so init finishes before this function returns.
      initAsync: false,
    });
  // For a domain term inside a sentence, where it is written in lower case:
  // `$t(domain:library, lowercase)`.
  instance.services.formatter?.add('lowercase', (value: unknown, language?: string) => String(value).toLocaleLowerCase(language));
  return instance;
}
