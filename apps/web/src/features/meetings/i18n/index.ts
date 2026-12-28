import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Book club and a Meeting (namespace `meetings`). */
registerTranslations('meetings', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    meetings: typeof fr;
  }
}
