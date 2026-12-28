import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The page a `/link` address opens (namespace `discordLink`). */
registerTranslations('discordLink', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    discordLink: typeof fr;
  }
}
