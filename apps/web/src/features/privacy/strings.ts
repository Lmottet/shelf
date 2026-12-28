import { NNBSP, type TranslationsOf } from '@shelf/shared';

/**
 * The privacy page (namespace `privacy`). It is read signed out, so its French says neither "tu"
 * nor "vous". It states what the code stores and sends: change it in the same pull request as that.
 */
export const fr = {
  title: 'Confidentialité',
  updated: 'Mise à jour le 28 décembre 2026.',
  intro: 'Shelf est l’espace d’un groupe de lecture, sur invitation.',
  responsible: `Les administrateurs de Hexbound sont responsables de ces données. Pour toute question, ou pour consulter, corriger ou supprimer les siennes${NNBSP}:`,
  stored: {
    title: 'Ce que Shelf enregistre',
    account: `L’adresse e-mail saisie pour l’invitation, puis, à la connexion avec Google, l’identifiant du compte et le nom du profil. Ensuite, ce qu’on ajoute soi-même${NNBSP}: un nom affiché, des livres, des lectures, des notes, des prêts (avec le nom de l’autre personne) et les réponses aux rencontres. Pour Discord, l’identifiant et le nom du compte qu’on veut lier, et les anniversaires que les admins confient au bot.`,
    technical: `S’y ajoute le nécessaire pour que tout fonctionne${NNBSP}: connexion, notifications, journaux et rapports d’erreur. Il n’y a ni publicité, ni mesure d’audience, ni pistage, et rien n’est vendu.`,
  },
  visibility: {
    title: 'Qui voit quoi',
    members: `Entre membres, rien n’est privé${NNBSP}: chacun voit tout dans chaque bibliothèque, y compris les notes, les commentaires de citations et les prêts. L’adresse e-mail n’est visible que par la personne concernée et les admins.`,
    outside:
      'Sans connexion, les bibliothèques ne sont pas lisibles sur le site ni dans l’application. Sur Discord, en revanche, les réponses aux commandes sur les livres peuvent être lues par des personnes hors du groupe, sans les notes ni les commentaires. Le bot lit les messages pour y réagir, sans les enregistrer. Le blog est public et signé du nom affiché.',
  },
  services: {
    title: 'Où vont les données',
    hosting: `Elles sont hébergées à Francfort (Render et Neon). D’autres services en traitent une partie${NNBSP}: Google (connexion), Cloudflare (site, images et e-mails), GitHub (sauvegardes chiffrées), Sentry (rapports d’erreur, dans l’Union européenne), Anthropic (aide à résoudre les pannes, à partir des journaux et de ces rapports), Discord (le bot) et Expo (application Android). Les couvertures des livres viennent d’autres sites, qui voient l’adresse IP.`,
  },
  retention: {
    title: 'Conservation et suppression',
    kept: 'Les données sont gardées tant que le compte existe, et les sauvegardes 30 jours.',
    deletion:
      'Sur demande, un admin supprime le compte. Restent l’adresse e-mail de l’invitation, le nom dans les prêts des autres membres, les livres ajoutés au catalogue commun et les messages déjà publiés sur Discord.',
  },
} as const;

export const en = {
  title: 'Privacy',
  updated: 'Updated on 28 December 2026.',
  intro: 'Shelf is the space of one reading group, by invitation only.',
  responsible: 'The Hexbound administrators are responsible for this data. For any question, or to see, correct or delete your data:',
  stored: {
    title: 'What Shelf stores',
    account:
      'The email address entered to invite you, then, when you sign in with Google, your account identifier and profile name. After that, what you add yourself: a display name, books, reading history, notes, loans (with the other person’s name) and answers to meetings. For Discord, the id and name of the account you ask to link, and the birthdays admins give the bot.',
    technical:
      'Added to that is what it takes to make things work: sign-in, notifications, logs and error reports. There is no advertising, analytics or tracking, and nothing is sold.',
  },
  visibility: {
    title: 'Who sees what',
    members:
      'Between members, nothing is private: everyone sees everything in every library, including notes, quote comments and loans. Your email address is only visible to you and the admins.',
    outside:
      'Without signing in, libraries cannot be read on the website or in the app. On Discord, however, answers to the book commands can be read by people outside the group, without notes or comments. The bot reads messages to react to them, without storing them. The blog is public and signed with the display name.',
  },
  services: {
    title: 'Where the data goes',
    hosting:
      'It is hosted in Frankfurt (Render and Neon). Other services handle part of it: Google (sign-in), Cloudflare (website, images and email), GitHub (encrypted backups), Sentry (error reports, in the European Union), Anthropic (help fixing failures, from the logs and those reports), Discord (the bot) and Expo (Android app). Book covers come from other sites, which see your IP address.',
  },
  retention: {
    title: 'How long it is kept, and deletion',
    kept: 'Data is kept as long as the account exists, and backups for 30 days.',
    deletion:
      'On request, an admin deletes the account. What stays: the invitation’s email address, the name in other members’ loans, books added to the shared catalogue and messages already posted on Discord.',
  },
} as const satisfies TranslationsOf<typeof fr>;
