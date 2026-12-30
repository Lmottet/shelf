import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The picker of the books, Series and Authors something points to (namespace `referencePicker`). */
registerTranslations('referencePicker', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    referencePicker: typeof fr;
  }
}
