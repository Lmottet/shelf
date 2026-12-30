import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The fields of a book shared by the pages that edit one (namespace `editionFields`). */
registerTranslations('editionFields', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    editionFields: typeof fr;
  }
}
