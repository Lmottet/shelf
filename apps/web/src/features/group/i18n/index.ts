import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The Circle page (namespace `group`). */
registerTranslations('group', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    group: typeof fr;
  }
}
