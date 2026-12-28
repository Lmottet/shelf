import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** A member’s Library (namespace `memberLibrary`). */
registerTranslations('memberLibrary', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    memberLibrary: typeof fr;
  }
}
