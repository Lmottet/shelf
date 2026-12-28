import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The page of an Author (namespace `author`). */
registerTranslations('author', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    author: typeof fr;
  }
}
