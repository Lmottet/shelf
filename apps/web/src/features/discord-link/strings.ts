import { NNBSP, type TranslationsOf } from '@shelf/shared';

/** The page a `/link` address opens (namespace `discordLink`). */
export const fr = {
  title: 'Lier Discord',
  loading: 'Chargement…',
  asks: `{{name}}, sur Discord, demande à être lié à ton compte. Confirme seulement si c’est toi qui viens de taper /link.`,
  userLinked: 'Ton compte est déjà lié à une identité Discord.',
  discordLinked: 'Cette identité Discord est déjà liée à un compte.',
  confirm: 'Confirmer',
  cancel: 'Annuler',
  linked: 'C’est lié. Tu peux retourner sur Discord.',
  cancelled: 'Demande annulée. Rien n’a été lié.',
  gone: `Cette adresse ne marche plus. Pour en avoir une nouvelle, tape /link sur Discord.`,
  retry: 'Réessayer',
  home: 'Aller à l’accueil',
  question: `Pas toi${NNBSP}? Annule.`,
} as const;

export const en = {
  title: 'Link Discord',
  loading: 'Loading…',
  asks: '{{name}}, on Discord, asks to be linked to your account. Confirm only if you just typed /link yourself.',
  userLinked: 'Your account is already linked to a Discord identity.',
  discordLinked: 'This Discord identity is already linked to an account.',
  confirm: 'Confirm',
  cancel: 'Cancel',
  linked: 'Linked. You can go back to Discord.',
  cancelled: 'Request cancelled. Nothing was linked.',
  gone: 'This address no longer works. To get a new one, type /link on Discord.',
  retry: 'Try again',
  home: 'Go to Home',
  question: 'Not you? Cancel.',
} as const satisfies TranslationsOf<typeof fr>;
