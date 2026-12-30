import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode's Members: who is in the group, and who is invited (namespace `adminMembers`). */
registerTranslations('adminMembers', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminMembers: typeof fr;
  }
}
