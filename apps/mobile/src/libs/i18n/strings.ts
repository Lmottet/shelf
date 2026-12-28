import { en as crashEn, fr as crashFr } from '@/features/crash/strings';
import { en as displayNameEn, fr as displayNameFr } from '@/features/display-name/strings';
import { en as homeEn, fr as homeFr } from '@/features/home/strings';
import { en as signInEn, fr as signInFr } from '@/features/sign-in/strings';

/**
 * The app's own namespaces, one per feature, by language. Kept apart from `./index` so Vitest can
 * load them without expo-localization. The shared `domain` and `errors` namespaces come from
 * `@shelf/shared`.
 */
export const appStrings = {
  fr: { home: homeFr, signIn: signInFr, displayName: displayNameFr, crash: crashFr },
  en: { home: homeEn, signIn: signInEn, displayName: displayNameEn, crash: crashEn },
};

export const appNamespaces = Object.keys(appStrings.fr) as (keyof typeof appStrings.fr)[];
