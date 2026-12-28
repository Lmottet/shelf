import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The profile page (namespace `profile`). */
registerTranslations('profile', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    profile: typeof fr;
  }
}
