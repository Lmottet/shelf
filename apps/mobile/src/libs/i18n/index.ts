import { useLayoutEffect } from 'react';

import { getLocales, useLocales } from 'expo-localization';
import { createInstance } from 'i18next';
import { initReactI18next } from 'react-i18next';

import { sharedNamespaces, resources as sharedResources } from '@shelf/shared';

import { useSession } from '@/libs/session';

import { deviceLanguage, languageToShow } from './language';
import { onRegistered, registered } from './registry';

const i18n = createInstance();

// Each language holds the shared `domain` and `errors` namespaces plus what the `i18n` folders registered.
void i18n.use(initReactI18next).init({
  resources: { fr: { ...sharedResources.fr, ...registered.fr }, en: { ...sharedResources.en, ...registered.en } },
  ns: [...sharedNamespaces, ...Object.keys(registered.fr)],
  defaultNS: 'home',
  lng: deviceLanguage(getLocales()[0].languageCode),
  fallbackLng: 'en',
  interpolation: { escapeValue: false },
});

onRegistered((language, namespace, strings) => {
  i18n.addResourceBundle(language, namespace, strings);
});

/** Keeps the app in the language `languageToShow` gives, as Me, the phone's or its per-app language changes. */
export function useAppLanguage(): void {
  const languageCode = useLocales()[0].languageCode;
  const language = useSession((s) => languageToShow(s.me, languageCode));
  // Before the screen is drawn, so a launch never flashes the phone's language.
  useLayoutEffect(() => {
    if (i18n.language !== language) void i18n.changeLanguage(language);
  }, [language]);
}

export default i18n;
