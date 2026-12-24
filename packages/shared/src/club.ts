/** The book club's time zone: what apps show and take Meeting times in. */
export const CLUB_TIME_ZONE = 'Europe/Paris';

/**
 * The Android notification channels, a contract with the API, which names one
 * in every push: the app creates them, and a User switches each off.
 */
export const PUSH_CHANNELS = {
  meetings: 'meetings',
  answerRequests: 'answer-requests',
  reminders: 'reminders',
} as const;
