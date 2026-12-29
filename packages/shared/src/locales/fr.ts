/** French typesetting puts a narrow no-break space before `: ; ! ?` and inside « », so neither is split from its text. */
export const NNBSP = '\u{202F}';

// French is the reference language: en.ts must have exactly these keys. It says "tu", except in the
// messages a signed-out person can get too (no answer, Session over, limits, server failures).
export const fr = {
  domain: {
    admin: 'Administrateur',
    library: 'Bibliothèque',
    edition: 'Édition',
    wishlist: 'Liste d’envies',
    tag: 'Tag',
    guild: 'Guilde',
    readingStatus: {
      not_started: 'Pas commencé',
      reading: 'En cours',
      finished: 'Terminé',
      abandoned: 'Arrêté',
    },
    format: {
      physical: 'Papier',
      ebook: 'Livre numérique',
      audio: 'Livre audio',
    },
    badge: {
      books_finished_1: 'Premier livre terminé',
      books_finished_10: '10 livres terminés',
      books_finished_25: '25 livres terminés',
      books_finished_50: '50 livres terminés',
      books_finished_100: '100 livres terminés',
      books_finished_250: '250 livres terminés',
      books_finished_500: '500 livres terminés',
      streak_7: '7 jours d’affilée',
      streak_30: '30 jours d’affilée',
      streak_100: '100 jours d’affilée',
      streak_365: '365 jours d’affilée',
      reading_goal_reached: 'Objectif de lecture atteint',
      all_formats: 'Papier, numérique et audio',
      long_book: 'Un livre de 800 pages ou plus',
      first_reread: 'Première relecture',
      first_quote: 'Première citation',
      pages_10000: '10 000 pages lues',
      pages_50000: '50 000 pages lues',
      loans_given_5: '5 livres prêtés',
    },
  },
  errors: {
    generic: 'Quelque chose n’a pas marché. Il faut réessayer.',
    network: 'Le serveur ne répond pas. Il faut vérifier la connexion et réessayer.',
    validation: 'Certaines infos ne sont pas valides.',
    bad_request: 'Cette demande n’est pas valide.',
    malformed_json: 'Cette demande n’est pas valide.',
    unsupported_media_type: 'Cette demande n’est pas valide.',
    payload_too_large: 'Ce contenu est trop lourd.',
    unauthenticated: 'La session a expiré. Il faut se reconnecter.',
    forbidden: 'Cette action n’est pas autorisée.',
    not_found: 'Introuvable.',
    method_not_allowed: 'Ce n’est pas possible.',
    timeout: 'Le serveur met trop de temps à répondre. Il faut réessayer.',
    unavailable: 'Le service est débordé. Mieux vaut réessayer dans un instant.',
    conflict: 'Ça existe déjà.',
    already_decided: 'C’est déjà décidé.',
    reading_closed: `Tu as terminé ou arrêté ce livre${NNBSP}: tu ne peux plus y ajouter de progression.`,
    progress_out_of_bounds: 'Cette position est hors des limites du livre.',
    entry_date_out_of_range: 'Cette date tombe avant le début de ta lecture, après sa fin, ou dans le futur.',
    author_listed: 'Un livre mentionne encore cet auteur.',
    guild_joined: 'Le bot est encore dans cette guilde.',
    discord_already_linked: 'Tu as déjà lié un compte Discord, ou celui-ci est déjà lié à quelqu’un.',
    bot_disconnected: 'Le bot Discord est déconnecté.',
    user_has_blog_posts: `Cette personne a écrit des billets de blog${NNBSP}: supprime-les d’abord.`,
    slug_frozen: 'L’adresse d’un billet de blog déjà publié ne change plus.',
    post_body_blank: 'Un billet de blog publié doit avoir un texte.',
    author_unnamed: 'L’auteur doit choisir un nom d’affichage avant de publier.',
    reference_not_found: 'Une référence ne correspond à rien dans le catalogue partagé.',
    image_type: 'L’image doit être au format PNG, JPEG ou WebP.',
    image_size: 'L’image ne doit pas dépasser 5 Mo.',
    image_missing: 'L’image n’est pas arrivée. Renvoie-la.',
    image_mismatch: 'Ce n’est pas le fichier prévu. Renvoie l’image.',
    poster_image: 'Choisis une image envoyée pour ce billet de blog.',
    image_storage_unavailable: 'L’envoi d’images n’est pas disponible.',
    image_storage_failed: 'Le stockage des images ne répond pas. Réessaie plus tard.',
    quote_text: 'Une citation doit faire entre 1 et 1 000 caractères.',
    meeting_cancelled: 'Cette rencontre est annulée.',
    meeting_started: 'Cette rencontre a commencé.',
    mobile_session_required: 'Ça se fait depuis l’appli mobile.',
    loan_open: 'Ce livre est encore prêté ou emprunté.',
    loan_needs_ownership: 'On ne peut prêter qu’un livre à soi, et noter un prêteur que pour un livre emprunté.',
    lender_not_owner: 'Ce livre n’est pas à cette personne.',
    loan_returned: 'Ce livre a déjà été rendu.',
    already_owned: 'Ce livre est déjà à toi.',
    rate_limited: 'Trop de demandes d’un coup. Il faut patienter un instant avant de réessayer.',
    upstream: 'Un service externe ne répond pas. Mieux vaut réessayer plus tard.',
    internal: 'Le serveur a eu un problème. Mieux vaut réessayer plus tard.',
    displayName: {
      empty: 'Entre un nom d’affichage.',
      too_long: `Ce nom est trop long${NNBSP}: 40 caractères maximum.`,
      control_characters: 'Ce nom contient des caractères interdits.',
      taken: 'Ce nom est déjà pris.',
    },
  },
} as const;

/**
 * The shape a translation of `T` must have: the same keys, with any wording. French is the
 * reference language everywhere: `en satisfies TranslationsOf<typeof fr>`.
 */
export type TranslationsOf<T> = { readonly [K in keyof T]: T[K] extends string ? string : TranslationsOf<T[K]> };

/** The shape of the shared namespaces in every language. */
export type Translations = TranslationsOf<typeof fr>;
