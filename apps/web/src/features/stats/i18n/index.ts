import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Your stats (namespace `stats`). */
registerTranslations('stats', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    stats: typeof fr;
  }
}
