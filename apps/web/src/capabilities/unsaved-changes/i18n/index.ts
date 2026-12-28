import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The question asked before unsaved changes are left (namespace `unsavedChanges`). */
registerTranslations('unsavedChanges', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    unsavedChanges: typeof fr;
  }
}
