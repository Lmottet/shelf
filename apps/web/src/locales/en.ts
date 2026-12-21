import type { Translations } from './fr';

export const en = {
  common: {
    appName: 'Shelf',
    loading: 'Loading…',
    home: {
      title: 'Home',
      placeholder: 'Your $t(domain:library) will be here soon.',
    },
    login: {
      intro: 'Sign in to get to your $t(domain:library).',
      signInWithGoogle: 'Sign in with Google',
      refused: 'We couldn’t sign you in.',
      googleUnavailable: 'Google is unavailable right now. Try again in a moment.',
    },
    frame: {
      navigation: 'Navigation',
      userMenu: 'User menu: {{name}}',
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
      // Starts with the code the button shows, so its name holds the visible text (WCAG 2.5.3).
      switcher: '{{code}} (Language: {{language}})',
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
