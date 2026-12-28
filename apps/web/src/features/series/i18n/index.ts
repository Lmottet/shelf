import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The page of a Series (namespace `series`). */
registerTranslations('series', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    series: typeof fr;
  }
}
