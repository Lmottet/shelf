import '@/features/library-item/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** A Blog Post as it reads, on the public blog and in the editor's preview (namespace `postView`). */
registerTranslations('postView', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    postView: typeof fr;
  }
}
