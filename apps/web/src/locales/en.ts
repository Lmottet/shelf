import type { Translations } from './fr';

export const en = {
  common: {
    appName: 'Shelf',
    loading: 'Loading…',
    home: {
      title: 'Home',
      placeholder: 'Your Library will be here soon.',
    },
    notFound: {
      title: 'Page not found',
      description: 'This address doesn’t lead to any page.',
      backHome: 'Back to home',
    },
  },
} as const satisfies Translations;
