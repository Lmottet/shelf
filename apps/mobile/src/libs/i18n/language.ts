import { isDisplayNameMissing, type Language } from '@shelf/shared';

type Reader = Parameters<typeof isDisplayNameMissing>[0];

/** The device's language when the app has it, else English (the web app falls back to French, on purpose). */
export function deviceLanguage(languageCode: string | null | undefined): Language {
  return languageCode === 'fr' ? 'fr' : 'en';
}

/**
 * The language the app speaks: Me's, whatever the phone's. Signed out, or before the User has a
 * display name, it is the phone's: until then Me's is only the API's default, and the
 * display-name step saves the one on screen.
 */
export function languageToShow(me: Reader | undefined, languageCode: string | null | undefined): Language {
  return me && !isDisplayNameMissing(me) ? me.language : deviceLanguage(languageCode);
}
