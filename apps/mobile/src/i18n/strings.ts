import { en as homeEn, fr as homeFr } from '@/features/home/strings';

/**
 * The app's own namespaces, one per feature, by language. Kept apart from `./index` so Vitest can
 * load them without expo-localization. The shared `domain` and `errors` namespaces come from
 * `@shelf/shared`.
 */
export const appStrings = {
  en: { home: homeEn },
  fr: { home: homeFr },
};

export const appNamespaces = Object.keys(appStrings.en) as (keyof typeof appStrings.en)[];
