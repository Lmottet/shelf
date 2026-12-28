import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The Discord section of the Admin area (namespace `discord`). */
registerTranslations('discord', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    discord: typeof fr;
  }
}
