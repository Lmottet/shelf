import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The titles of Admin mode's pages, and the way into it from Profile (namespace `admin`). */
registerTranslations('admin', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    admin: typeof fr;
  }
}
