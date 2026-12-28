import type { Language, TranslationsOf } from '@shelf/shared';

/** The namespaces registered, by name: each `i18n/index.ts` adds its own, for the types of `t`. */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type -- filled by each folder's `declare module`
export interface Namespaces {}

/** Every namespace registered so far, per language. */
export const registered: Record<Language, Record<string, object>> = { fr: {}, en: {} };

/**
 * The strings of one folder, under its namespace. French is the reference and `en` must have its
 * keys. A route imports the `i18n` folders its page uses; the router imports every route's file at
 * startup, so all are registered before i18next is set up.
 */
export function registerTranslations<French extends object>(namespace: string, strings: { fr: French; en: NoInfer<TranslationsOf<French>> }) {
  for (const language of ['fr', 'en'] as const) {
    registered[language][namespace] = strings[language];
  }
}
