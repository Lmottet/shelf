import '@/features/post-view/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The public blog (namespace `blog`). */
registerTranslations('blog', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    blog: typeof fr;
  }
}
