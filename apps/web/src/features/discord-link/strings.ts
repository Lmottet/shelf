import { NNBSP, type TranslationsOf } from '@shelf/shared';

/** The page a `/link` address opens (namespace `discordLink`). */
export const fr = {
  title: 'Lier Discord',
  loading: 'Chargement…',
  asks: '{{name}}, sur Discord, demande à être lié à ton compte.',
  onlyYours: 'Confirme seulement si c’est toi qui viens de taper /link.',
  userLinked: 'Tu as déjà lié un compte Discord.',
  discordLinked: 'Ce compte Discord est déjà lié à quelqu’un.',
  confirm: 'Confirmer',
  cancel: 'Annuler',
  linked: 'C’est lié. Tu peux retourner sur Discord.',
  cancelled: 'Demande annulée. Rien n’a été lié.',
  gone: `Cette adresse ne marche plus. Pour en avoir une nouvelle, tape /link sur Discord.`,
  retry: 'Réessayer',
  home: 'Aller à l’accueil',
  profile: 'Aller à mon profil',
  question: `Pas toi${NNBSP}? Annule.`,
} as const;

export const en = {
  title: 'Link Discord',
  loading: 'Loading…',
  asks: '{{name}}, on Discord, asks to be linked to your account.',
  onlyYours: 'Confirm only if you just typed /link yourself.',
  userLinked: 'You have already linked a Discord account.',
  discordLinked: 'This Discord account is already linked to someone.',
  confirm: 'Confirm',
  cancel: 'Cancel',
  linked: 'Linked. You can go back to Discord.',
  cancelled: 'Request cancelled. Nothing was linked.',
  gone: 'This address no longer works. To get a new one, type /link on Discord.',
  retry: 'Try again',
  home: 'Go to Home',
  profile: 'Go to my profile',
  question: 'Not you? Cancel.',
} as const satisfies TranslationsOf<typeof fr>;
