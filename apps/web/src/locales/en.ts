import type { Translations } from './fr';

export const en = {
  common: {
    appName: 'Shelf',
    loading: 'Loading…',
    home: {
      title: 'Home',
      placeholder: 'Your Library will be here soon.',
    },
    login: {
      intro: 'Sign in to get to your Library.',
      signInWithGoogle: 'Sign in with Google',
      refused: 'We couldn’t sign you in.',
      googleUnavailable: 'Google is unavailable right now. Try again in a moment.',
    },
    frame: {
      navigation: 'Account and navigation',
      userMenu: 'Account menu: {{name}}',
      signOut: 'Sign out',
      signOutFailed: 'Signing out failed. Try again.',
    },
    displayName: {
      title: 'Choose your display name',
      intro: 'This is the name other Users will see.',
      label: 'Display name',
      submit: 'Continue',
    },
    language: {
      switcher: 'Language: {{language}}',
      // Each language by its own name, whatever the language in use.
      names: { fr: 'Français', en: 'English' },
    },
    admin: {
      link: 'Admin',
      title: 'Admin',
      placeholder: 'Invitations, Tags, Tag Suggestions, Users and Edition corrections will be here.',
    },
    notFound: {
      title: 'Page not found',
      description: 'This address doesn’t lead to any page.',
      backHome: 'Back to home',
    },
  },
} as const satisfies Translations;
