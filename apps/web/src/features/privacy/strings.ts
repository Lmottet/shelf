import { NNBSP, type TranslationsOf } from '@shelf/shared';

/**
 * The privacy page (namespace `privacy`). It is read signed out, so its French says neither "tu"
 * nor "vous". It states what the code stores and sends: change it in the same pull request as that.
 */
export const fr = {
  title: 'Confidentialité',
  updated: 'Mise à jour le 28 décembre 2026.',
  intro: 'Hexbound est l’espace d’un groupe de lecture, sur invitation.',
  responsible: `Les administrateurs de Hexbound sont responsables des données. Pour les contacter${NNBSP}:`,
  data: {
    title: 'Les données collectées',
    list: `L’adresse e-mail, et avec la connexion Google l’identifiant du compte et le nom du profil. Ce que les membres ajoutent${NNBSP}: nom affiché, livres, lectures, notes, prêts et réponses aux rencontres, ainsi que le compte Discord s’il est lié. Les anniversaires confiés au bot Discord. Des données techniques nécessaires à la connexion, à la sécurité et au diagnostic des pannes.`,
  },
  purpose: {
    title: 'Pourquoi',
    text: 'Ces données servent à fournir le service demandé, à le protéger et à le réparer (intérêt légitime). Elles ne sont pas vendues, et il n’y a ni publicité, ni mesure d’audience, ni pistage.',
  },
  access: {
    title: 'Qui y a accès',
    members:
      'Les membres voient tout le contenu des bibliothèques des autres, notes comprises, mais pas leur adresse e-mail. Une partie peut apparaître sur Discord, et le nom affiché sur le blog public.',
    providers: `Des prestataires traitent des données pour le service${NNBSP}: Render, Neon, Cloudflare, Google, GitHub, Sentry, Anthropic, Discord et Expo. Certains sont américains, et des données peuvent donc sortir de l’Union européenne.`,
  },
  retention: {
    title: 'Combien de temps',
    text: 'Tant que le compte existe, et 30 jours de plus dans les sauvegardes. Après sa suppression, l’adresse e-mail de l’invitation, le nom dans les prêts des autres membres et les messages déjà publiés sur Discord sont conservés.',
  },
  rights: {
    title: 'Les droits de chacun',
    text: 'Toute personne concernée peut demander à consulter, corriger, récupérer ou supprimer ses données, ou s’opposer à leur traitement, en écrivant à l’adresse ci-dessus. Elle peut aussi saisir l’autorité de protection des données (en France, la CNIL).',
  },
} as const;

export const en = {
  title: 'Privacy',
  updated: 'Updated on 28 December 2026.',
  intro: 'Hexbound is the space of one reading group, by invitation only.',
  responsible: 'The Hexbound administrators are responsible for the data. To contact them:',
  data: {
    title: 'What is collected',
    list: 'The email address, and with Google sign-in the account identifier and profile name. What members add: display name, books, reading history, notes, loans and answers to meetings, as well as the Discord account if linked. Birthdays given to the Discord bot. Technical data needed for sign-in, security and fixing failures.',
  },
  purpose: {
    title: 'Why',
    text: 'This data is used to provide the service you ask for, to protect it and to repair it (legitimate interest). It is not sold, and there is no advertising, analytics or tracking.',
  },
  access: {
    title: 'Who has access',
    members:
      'Members see everything in each other’s libraries, notes included, but not each other’s email address. Some of it may appear on Discord, and the display name on the public blog.',
    providers:
      'Providers process data for the service: Render, Neon, Cloudflare, Google, GitHub, Sentry, Anthropic, Discord and Expo. Some are American, so data may leave the European Union.',
  },
  retention: {
    title: 'How long',
    text: 'As long as the account exists, and 30 days more in backups. After it is deleted, the invitation’s email address, the name in other members’ loans and messages already posted on Discord are kept.',
  },
  rights: {
    title: 'Your rights',
    text: 'You can ask to see, correct, receive or delete your data, or object to its processing, by writing to the address above. You can also complain to your data protection authority (in France, the CNIL).',
  },
} as const satisfies TranslationsOf<typeof fr>;
