import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The app frame's strings (namespace `app`): header and navigation, loading, language switcher, not found. */
registerTranslations('app', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    app: typeof fr;
  }
}
