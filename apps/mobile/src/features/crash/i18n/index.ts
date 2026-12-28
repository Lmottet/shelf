import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The screen shown when one crashed (namespace `crash`), worded as on the web. */
registerTranslations('crash', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    crash: typeof fr;
  }
}
