import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** What a Meeting says and offers, wherever it shows (namespace `meetingView`). */
registerTranslations('meetingView', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    meetingView: typeof fr;
  }
}
