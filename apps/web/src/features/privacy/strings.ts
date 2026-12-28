import { NNBSP, type TranslationsOf } from '@shelf/shared';

/**
 * The privacy page (namespace `privacy`). It is read signed out, so its French says neither "tu"
 * nor "vous". It states what the code stores and sends: change it in the same pull request as that.
 */
export const fr = {
  title: 'Confidentialité',
  updated: 'Mise à jour le 28 décembre 2026.',
  intro: 'Shelf est l’espace d’un groupe de lecture, sur invitation. Voici ce qu’il enregistre, qui le voit et où ça part.',
  responsible: `Les administrateurs de Hexbound sont responsables de ces données. Pour toute question, ou pour consulter, corriger ou supprimer les siennes${NNBSP}:`,
  stored: {
    title: 'Ce que Shelf enregistre',
    account: `Pour inviter quelqu’un, un admin enregistre son adresse e-mail. À la connexion, Google transmet cette adresse, un identifiant de compte et le nom du profil, qui sert à proposer un nom à afficher. Tout cela ne sert qu’au compte${NNBSP}: rien n’est vendu, il n’y a pas de publicité et Shelf n’a aucun mot de passe. L’adresse e-mail n’est visible que par la personne concernée et les admins.`,
    reading: `S’y ajoute ce qu’on fait dans Shelf${NNBSP}: le nom affiché et la langue${NNBSP}; les livres qu’on a, qu’on voudrait ou qu’on a empruntés${NNBSP}; ceux qu’on a commencés, terminés ou arrêtés, avec la progression, les évaluations, les notes, les citations et leurs commentaires${NNBSP}; les tags et ceux qu’on propose${NNBSP}; l’objectif de lecture${NNBSP}; les prêts et emprunts, avec le nom de l’autre personne, même hors du groupe${NNBSP}; les réponses aux rencontres du club.`,
    others:
      'La commande /link du bot Discord enregistre l’identifiant et le nom Discord, dès la demande de liaison. Les admins écrivent aussi les rencontres, le blog et les textes du bot, dont des anniversaires (un nom et une date) qui peuvent concerner des personnes hors du groupe.',
  },
  technical: {
    title: 'Côté technique',
    signIn:
      'Pour rester connecté, Shelf utilise un cookie, et un second pendant 10 minutes le temps de passer par Google. Chaque connexion est notée avec ses dates et s’arrête après 30 jours sans activité, ou 180 jours au plus. Le navigateur retient aussi la langue et, le temps de se connecter, où revenir ensuite. Le téléphone garde de quoi rester connecté et les informations du compte, et, si les notifications sont activées, Shelf enregistre de quoi les lui envoyer.',
    logs: 'L’adresse IP sert à limiter le nombre de requêtes et n’est pas enregistrée par Shelf, même si les hébergeurs la reçoivent. Les journaux du serveur, gardés 7 jours, notent les pages demandées et un identifiant interne du compte, sans nom, e-mail ni contenu.',
    errors: `Quand quelque chose ne marche pas, un rapport d’erreur part chez Sentry, dans l’Union européenne${NNBSP}: l’erreur, la page, la version, l’identifiant interne et le type de navigateur ou de système, sans le contenu des échanges, les cookies ni l’adresse IP. Si l’application Android plante, le rapport peut aussi décrire le téléphone et contenir un identifiant d’installation. Il n’y a ni mesure d’audience ni pistage.`,
  },
  visibility: {
    title: 'Qui voit quoi',
    members:
      'Entre membres, rien n’est privé. Toute personne du groupe connectée voit tout dans chaque bibliothèque, y compris les notes, les commentaires de citations et les prêts avec les noms, ainsi que les statistiques et qui vient aux rencontres. Sans connexion, aucune bibliothèque n’est lisible sur le web ni dans l’application.',
    discord: `Discord fait exception${NNBSP}: les commandes /owns, /reading et /wishlist répondent dans un salon, que des personnes hors du groupe peuvent lire. Les notes et les commentaires n’y sont jamais publiés. Le bot lit les messages des salons auxquels il a accès pour y réagir, sans les enregistrer. Le blog, lui, est public, et chaque article porte le nom affiché de son auteur.`,
  },
  services: {
    title: 'Les services utilisés',
    hosting:
      'Le serveur et la base de données sont chez Render et Neon, à Francfort. Cloudflare gère le nom de domaine, le site, les images du blog et les e-mails envoyés à l’adresse ci-dessus. GitHub conserve les sauvegardes chiffrées.',
    books:
      'Google sert à se connecter. Pour trouver un livre, Google et Open Library ne reçoivent que son ISBN. Les couvertures sont chargées directement depuis les sites qui les hébergent, qui voient donc l’adresse IP.',
    others:
      'Les rapports d’erreur vont chez Sentry, et l’assistant Claude d’Anthropic les lit, ainsi que les journaux, pour aider à trouver les pannes. Le bot passe par Discord. Expo distribue les mises à jour de l’application Android, et ses notifications passent par Expo puis Google.',
  },
  retention: {
    title: 'Conservation et suppression',
    kept: 'Les données d’un compte sont gardées tant qu’il existe. Les invitations restent enregistrées avec leur adresse e-mail, même annulées ou jamais utilisées, et les textes des admins jusqu’à ce qu’un admin les supprime. La base est sauvegardée chaque nuit, et chaque sauvegarde est gardée 30 jours.',
    deletion:
      'Sur demande, un admin supprime le compte, avec ses connexions, sa bibliothèque et les prêts de ses livres, ses lectures, ses citations, ses objectifs, ses réponses, ses tags proposés et sa liaison Discord. Un compte d’admin, ou qui a écrit des articles du blog, demande des étapes en plus.',
    remains:
      'Restent ensuite les fiches des livres, partagées par le groupe, l’invitation annulée avec l’adresse e-mail, le dernier nom affiché dans les prêts des autres, les rencontres annoncées et les messages déjà publiés sur Discord. Les sauvegardes et les rapports d’erreur disparaissent à leur expiration.',
  },
} as const;

export const en = {
  title: 'Privacy',
  updated: 'Updated on 28 December 2026.',
  intro: 'Shelf is the space of one reading group, by invitation only. This is what it stores, who sees it and where it goes.',
  responsible: 'The Hexbound administrators are responsible for this data. For any question, or to see, correct or delete your data:',
  stored: {
    title: 'What Shelf stores',
    account:
      'To invite someone, an admin records their email address. At sign-in, Google gives that address, an account identifier and the profile name, which is used to suggest a display name. All of it is only used for the account: nothing is sold, there is no advertising and Shelf has no password. The email address is only visible to its owner and the admins.',
    reading:
      'To that is added what you do in Shelf: your display name and language; the books you have, want or have borrowed; those you started, finished or stopped, with your progress, ratings, notes, quotes and their comments; tags and the ones you suggest; your reading goal; loans, with the other person’s name, even outside the group; your answers to club meetings.',
    others:
      'The Discord bot’s /link command records your Discord id and name, from the moment you ask to link. Admins also write the meetings, the blog and the bot’s texts, including birthdays (a name and a date), which may be about people outside the group.',
  },
  technical: {
    title: 'The technical side',
    signIn:
      'To keep you signed in, Shelf uses a cookie, and a second one for 10 minutes while you go through Google. Each sign-in is noted with its dates and ends after 30 days without use, or after 180 days at most. The browser also remembers your language and, while you sign in, where to take you next. The phone keeps what it needs to stay signed in and your account’s details, and, if notifications are turned on, Shelf stores what it needs to send them to it.',
    logs: 'Your IP address is used to limit the number of requests and Shelf does not record it, though the hosting services receive it. Server logs, kept for 7 days, note the pages asked for and an internal account identifier, with no name, email or content.',
    errors:
      'When something goes wrong, an error report goes to Sentry, in the European Union: the error, the page, the version, the internal identifier and the kind of browser or system, without the content exchanged, cookies or IP address. If the Android app crashes, the report may also describe the phone and hold an installation identifier. There are no analytics and no tracking.',
  },
  visibility: {
    title: 'Who sees what',
    members:
      'Between members, nothing is private. Every signed-in person of the group sees everything in every library, including notes, quote comments and loans with their names, as well as stats and who is coming to meetings. Without signing in, no library can be read on the web or in the app.',
    discord:
      'Discord is the exception: the /owns, /reading and /wishlist commands answer in a channel, which people outside the group may read. Notes and comments are never posted there. The bot reads the messages of the channels it can access so that it can react to them, without storing them. The blog is public, and each post carries its author’s display name.',
  },
  services: {
    title: 'The services used',
    hosting:
      'The server and the database are with Render and Neon, in Frankfurt. Cloudflare handles the domain, the website, the blog’s images and email sent to the address above. GitHub keeps the encrypted backups.',
    books:
      'Google is used to sign in. To find a book, Google and Open Library only receive its ISBN. Covers are loaded straight from the sites that host them, which therefore see your IP address.',
    others:
      'Error reports go to Sentry, and Anthropic’s assistant Claude reads them, along with the logs, to help find failures. The bot goes through Discord. Expo delivers the Android app’s updates, and its notifications go through Expo, then Google.',
  },
  retention: {
    title: 'How long it is kept, and deletion',
    kept: 'An account’s data is kept as long as the account exists. Invitations stay recorded with their email address, even cancelled or never used, and admins’ texts until an admin deletes them. The database is backed up every night, and each backup is kept for 30 days.',
    deletion:
      'On request, an admin deletes the account, with its sign-ins, its library and the loans of its books, its reading history, quotes, goals, answers, suggested tags and Discord link. An admin account, or one that wrote blog posts, takes extra steps.',
    remains:
      'What stays afterwards: book records, shared by the group, the cancelled invitation with its email address, the last display name in other people’s loans, announced meetings and messages already posted on Discord. Backups and error reports go when they expire.',
  },
} as const satisfies TranslationsOf<typeof fr>;
