import '@/features/post-view/i18n';
import '@/features/reference-picker/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode's Blog: the list and the editor of one Post (namespace `adminBlog`). */
registerTranslations('adminBlog', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminBlog: typeof fr;
  }
}
