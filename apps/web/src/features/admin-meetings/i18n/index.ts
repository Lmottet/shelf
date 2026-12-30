import '@/features/meeting-view/i18n';
import '@/features/reference-picker/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode's Meetings: the list and the page of one (namespace `adminMeetings`). */
registerTranslations('adminMeetings', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminMeetings: typeof fr;
  }
}
