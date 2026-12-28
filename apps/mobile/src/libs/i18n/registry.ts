import type { Language, TranslationsOf } from '@shelf/shared';

/** The namespaces registered, by name: each `i18n/index.ts` adds its own, for the types of `t`. */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type -- filled by each folder's `declare module`
export interface Namespaces {}

type Listener = (language: Language, namespace: string, strings: object) => void;

/** Every namespace registered so far, per language. */
export const registered: Record<Language, Record<string, object>> = { fr: {}, en: {} };

let listener: Listener | undefined;

/**
 * The strings of one folder, under its namespace. French is the reference and `en` must have its
 * keys. A route imports the `i18n` folders its page uses.
 */
export function registerTranslations<French extends object>(namespace: string, strings: { fr: French; en: NoInfer<TranslationsOf<French>> }) {
  for (const language of ['fr', 'en'] as const) {
    registered[language][namespace] = strings[language];
    listener?.(language, namespace, strings[language]);
  }
}

/** Told of what is registered from now on: a route's file may load after i18next is set up. */
export function onRegistered(told: Listener) {
  listener = told;
}
