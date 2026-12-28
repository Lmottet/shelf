import { NNBSP, type TranslationsOf } from '@shelf/shared';

/**
 * The privacy page (namespace `privacy`). It is read signed out, so its French says neither "tu"
 * nor "vous". It states what the code stores and sends: change it in the same pull request as that.
 */
export const fr = {
  title: 'Confidentialité',
  updated: 'Mise à jour le 28 décembre 2026.',
  intro: 'Shelf est l’espace privé d’un groupe de lecture, sur invitation. Voici ce qu’il enregistre, qui le voit et où ça part.',
  responsible: `Les administrateurs de Hexbound sont responsables de ces données. Pour toute question, ou pour demander à consulter, corriger ou supprimer les siennes${NNBSP}:`,
  google: {
    title: 'Ce que Shelf reçoit de Google',
    invitation: 'Un admin enregistre l’adresse e-mail d’une personne pour l’inviter, avant sa première connexion.',
    signIn:
      'À la connexion, Google transmet l’adresse e-mail, un identifiant du compte Google et le nom du profil, qui est gardé pour proposer un nom à afficher.',
    use: 'Ces données servent uniquement au compte et à la connexion. Elles ne sont pas vendues et ne servent à aucune publicité. Shelf n’enregistre aucun mot de passe.',
    email: 'L’adresse e-mail n’est montrée qu’à son propriétaire et aux admins.',
  },
  entered: {
    title: 'Ce qu’on ajoute dans Shelf',
    profile: 'Le nom affiché et la langue.',
    books: 'Les livres de la bibliothèque, de la liste d’envies et les emprunts, y compris les livres ajoutés à la main.',
    reading:
      'Les livres commencés, terminés ou arrêtés, la progression, les évaluations, les notes privées, les citations et leurs commentaires, les tags, les tags proposés et l’objectif de lecture.',
    loans: 'Les prêts et les emprunts, avec le nom de l’autre personne, même si elle ne fait pas partie du groupe.',
    meetings: 'Les réponses aux rencontres du club de lecture.',
    discord: 'Pour qui utilise la commande /link, l’identifiant et le nom Discord, dès la demande de liaison.',
    admins:
      'Les admins écrivent aussi les rencontres, le blog et les textes du bot Discord, dont des anniversaires (un nom et une date), qui peuvent concerner des personnes qui ne sont pas membres.',
  },
  technical: {
    title: 'Les données techniques',
    sessions:
      'Pour chaque connexion, son type (web ou téléphone) et ses dates. Son jeton n’est gardé que sous forme d’empreinte. Elle s’arrête après 30 jours sans activité, et au plus tard après 180 jours.',
    cookies: `Deux cookies, nécessaires à la connexion${NNBSP}: un pour rester connecté, un autre pendant 10 minutes le temps de passer par Google.`,
    browser:
      'Dans le navigateur, la langue choisie et, pendant la connexion, la page où revenir et la liaison Discord en attente. Sur le téléphone, le jeton de connexion et les informations du compte (e-mail, noms, rôle et langue).',
    ip: 'L’adresse IP est gardée en mémoire pour limiter le nombre de requêtes, sans être enregistrée par Shelf. Les hébergeurs la reçoivent forcément.',
    push: 'Si les notifications sont activées sur le téléphone, le jeton qui permet de les lui envoyer.',
    logs: 'Les journaux du serveur notent la page demandée (sans ses valeurs), le résultat, la durée et l’identifiant interne du compte, sans nom, e-mail ni contenu. Ils sont gardés 7 jours.',
    errors: `Quand quelque chose ne marche pas, un rapport part chez Sentry, dans l’Union européenne${NNBSP}: message et trace de l’erreur, page, numéro de requête, version, identifiant interne du compte et détails du navigateur ou du système. Ni contenu des requêtes, ni en-têtes, ni cookies, ni paramètres d’adresse, ni adresse IP.`,
    crashes:
      'Sur Android, un plantage de l’application elle-même peut aussi envoyer des détails sur le téléphone et un identifiant d’installation propre à Sentry.',
    tracking: 'Pas de publicité, pas de mesure d’audience, pas de pistage.',
  },
  visibility: {
    title: 'Qui voit quoi',
    members:
      'Tous les membres connectés voient tout dans chaque bibliothèque, notes privées et commentaires de citations compris, ainsi qu’à qui un livre est prêté ou emprunté, noms de personnes hors du groupe compris. Ils voient aussi les statistiques de chacun et qui vient aux rencontres.',
    signedOut: 'Sur le web et dans l’application, rien d’une bibliothèque n’est lisible sans connexion.',
    discord:
      'En revanche, les commandes /owns, /reading et /wishlist du bot répondent dans un salon Discord, où des personnes qui ne sont pas membres peuvent lire la réponse. Les notes et les commentaires de citations n’y sont jamais publiés.',
    bot: 'Le bot lit les messages des salons auxquels il a accès pour pouvoir y réagir. Il ne les enregistre pas.',
    blog: 'Le blog est public, et chaque article porte le nom affiché de son auteur.',
  },
  thirdParties: {
    title: 'Les services qui reçoivent des données',
    google: `Google${NNBSP}: la connexion, et la recherche d’un livre par son ISBN, envoyé seul.`,
    openLibrary: `Open Library${NNBSP}: la recherche d’un livre par son ISBN, envoyé seul.`,
    covers: `Les sites qui hébergent les couvertures, dont Google et Open Library${NNBSP}: le navigateur ou l’application les charge directement chez eux, qui reçoivent donc l’adresse IP.`,
    hosting: `Render et Neon${NNBSP}: le serveur et la base de données, à Francfort.`,
    cloudflare: `Cloudflare${NNBSP}: le nom de domaine, le site web, les images du blog et la redirection des e-mails envoyés à l’adresse ci-dessus.`,
    github: `GitHub${NNBSP}: les sauvegardes chiffrées.`,
    anthropic: `Anthropic${NNBSP}: son assistant Claude aide à chercher la cause des pannes et lit pour cela les journaux et les rapports d’erreur.`,
    sentry: `Sentry${NNBSP}: les rapports d’erreur, dans l’Union européenne.`,
    discord: `Discord${NNBSP}: le bot, ses réponses et ses annonces.`,
    expo: `Expo${NNBSP}: les mises à jour de l’application Android. Ses notifications passent par Expo, puis Google.`,
  },
  retention: {
    title: 'Conservation et suppression',
    kept: 'Les données d’un compte sont gardées tant qu’il existe. Les invitations restent enregistrées avec leur adresse e-mail, même annulées ou jamais utilisées, et les textes des admins, anniversaires compris, jusqu’à ce qu’un admin les supprime. La base est sauvegardée chaque nuit, chiffrée, et chaque sauvegarde est gardée 30 jours.',
    request: `Sur demande, un admin supprime le compte${NNBSP}: ses connexions, sa bibliothèque, les livres commencés ou terminés, ses citations, ses objectifs, ses réponses aux rencontres, ses étiquettes proposées, sa liaison Discord et les prêts de ses livres. Pour un compte d’admin ou qui a écrit des articles du blog, la suppression demande des étapes en plus.`,
    remains: `Restent ensuite${NNBSP}:`,
    books: `les fiches des livres, partagées par le groupe, même celles ajoutées à la main${NNBSP};`,
    invitation: `l’invitation, annulée, avec l’adresse e-mail${NNBSP};`,
    loans: `le dernier nom affiché, dans les prêts des autres membres${NNBSP};`,
    posted: `les rencontres annoncées, et les messages déjà publiés sur Discord${NNBSP};`,
    backups: 'les sauvegardes et les rapports d’erreur, jusqu’à leur expiration.',
  },
} as const;

export const en = {
  title: 'Privacy',
  updated: 'Updated on 28 December 2026.',
  intro: 'Shelf is the private, invite-only space of one reading group. This is what it stores, who sees it and where it goes.',
  responsible: 'The Hexbound administrators are responsible for this data. For any question, or to ask to see, correct or delete your data:',
  google: {
    title: 'What Shelf gets from Google',
    invitation: 'An admin records a person’s email address to invite them, before they first sign in.',
    signIn: 'At sign-in, Google gives the email address, a Google account identifier and the profile name, which is kept to suggest a display name.',
    use: 'This data is only used for the account and signing in. It is not sold and not used for advertising. Shelf stores no password.',
    email: 'The email address is only shown to its owner and to the admins.',
  },
  entered: {
    title: 'What you add to Shelf',
    profile: 'Your display name and language.',
    books: 'The books in your library, on your wishlist and borrowed, including books added by hand.',
    reading:
      'The books you started, finished or stopped, your progress, ratings, private notes, quotes and their comments, tags, tag suggestions and your reading goal.',
    loans: 'Loans, lent and borrowed, with the other person’s name, even if they are not in the group.',
    meetings: 'Your answers to book club meetings.',
    discord: 'If you use the /link command, your Discord id and name, from the moment you ask to link.',
    admins:
      'Admins also write the meetings, the blog and the Discord bot’s texts, including birthdays (a name and a date), which may be about people who are not members.',
  },
  technical: {
    title: 'Technical data',
    sessions:
      'For each sign-in, its kind (web or phone) and dates. Its token is only kept as a hash. It ends after 30 days without use, and after 180 days at most.',
    cookies: 'Two cookies, both needed to sign in: one keeps you signed in, another lasts 10 minutes while you go through Google.',
    browser:
      'In the browser, the chosen language and, while signing in, the page to return to and a pending Discord link. On the phone, the sign-in token and the account’s details (email, names, role and language).',
    ip: 'The IP address is held in memory to limit the number of requests, and Shelf does not record it. The hosting services necessarily receive it.',
    push: 'If notifications are turned on for your phone, the token used to send them to it.',
    logs: 'Server logs note the page asked for (without its values), the result, the duration and the account’s internal identifier, with no name, email or content. They are kept for 7 days.',
    errors:
      'When something goes wrong, a report goes to Sentry, in the European Union: the error message and stack, page, request number, version, account’s internal identifier and browser or system details. No request content, headers, cookies, query strings or IP address.',
    crashes: 'On Android, a crash of the app itself can also send details about the phone and an installation identifier of Sentry’s own.',
    tracking: 'No ads, no analytics, no tracking.',
  },
  visibility: {
    title: 'Who sees what',
    members:
      'Every signed-in member sees everything in every library, private notes and quote comments included, and who a book is lent to or borrowed from, names of people outside the group included. They also see each other’s stats and who is coming to meetings.',
    signedOut: 'On the web and in the app, nothing of a library can be read without signing in.',
    discord:
      'However, the bot’s /owns, /reading and /wishlist commands answer in a Discord channel, where people who are not members can read the answer. Notes and quote comments are never posted there.',
    bot: 'The bot reads the messages of the channels it can access, so that it can react to them. It does not store them.',
    blog: 'The blog is public, and each post carries its author’s display name.',
  },
  thirdParties: {
    title: 'Services that receive data',
    google: 'Google: sign-in, and looking a book up by its ISBN, sent on its own.',
    openLibrary: 'Open Library: looking a book up by its ISBN, sent on its own.',
    covers:
      'The sites that host book covers, Google and Open Library among them: the browser or the app loads covers straight from them, so they receive the IP address.',
    hosting: 'Render and Neon: the server and the database, in Frankfurt.',
    cloudflare: 'Cloudflare: the domain, the website, the blog’s images and forwarding of email sent to the address above.',
    github: 'GitHub: the encrypted backups.',
    anthropic: 'Anthropic: its assistant Claude helps find the cause of failures, and reads the logs and error reports to do so.',
    sentry: 'Sentry: error reports, in the European Union.',
    discord: 'Discord: the bot, its replies and its announcements.',
    expo: 'Expo: the Android app’s updates. Its notifications go through Expo, then Google.',
  },
  retention: {
    title: 'How long it is kept, and deletion',
    kept: 'An account’s data is kept as long as the account exists. Invitations stay recorded with their email address, even cancelled or never used, and admins’ texts, birthdays included, until an admin deletes them. The database is backed up every night, encrypted, and each backup is kept for 30 days.',
    request:
      'On request, an admin deletes the account: its sign-ins, library, started and finished books, quotes, goals, meeting answers, tag suggestions, Discord link and the loans of its books. An admin account, or one that wrote blog posts, takes extra steps to delete.',
    remains: 'What stays afterwards:',
    books: 'book records, shared by the group, including those added by hand;',
    invitation: 'the invitation, cancelled, with the email address;',
    loans: 'the last display name, in other members’ loans;',
    posted: 'announced meetings, and messages already posted on Discord;',
    backups: 'backups and error reports, until they expire.',
  },
} as const satisfies TranslationsOf<typeof fr>;
