import '@/features/meeting-view/i18n';
import '@/features/reference-picker/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Writing a Meeting, for a club's Organisers (namespace `meetingEditor`). */
registerTranslations('meetingEditor', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    meetingEditor: typeof fr;
  }
}
