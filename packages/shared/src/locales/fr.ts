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
  },
  errors: {
    generic: 'Une erreur est survenue. Merci de réessayer.',
    network: 'Impossible de joindre le serveur. Merci de vérifier la connexion et de réessayer.',
    validation: 'Certaines informations ne sont pas valides.',
    bad_request: 'La requête n’est pas valide.',
    malformed_json: 'La requête n’est pas valide.',
    unsupported_media_type: 'La requête n’est pas valide.',
    payload_too_large: 'Le contenu envoyé est trop volumineux.',
    unauthenticated: 'La session a expiré. Il faut se reconnecter.',
    forbidden: 'Cette action n’est pas autorisée.',
    not_found: 'Introuvable.',
    method_not_allowed: 'Cette action n’est pas possible.',
    timeout: 'Le serveur a mis trop de temps à répondre. Merci de réessayer.',
    unavailable: 'Le service est momentanément indisponible. Merci de réessayer dans un instant.',
    conflict: 'Cet élément existe déjà.',
    already_decided: 'Une décision a déjà été prise.',
    reading_closed: 'Tu as terminé ou arrêté ce livre : on ne peut plus y ajouter de progression.',
    progress_out_of_bounds: 'Cette position est hors des limites du livre.',
    entry_date_out_of_range: 'Cette date est avant le début ou après la fin de ta lecture, ou dans le futur.',
    author_listed: 'Un livre mentionne encore cet auteur.',
    guild_joined: 'Le bot est encore dans cette guilde.',
    bot_disconnected: 'Le bot Discord est déconnecté.',
    user_has_blog_posts: 'Cette personne a écrit des billets de blog : supprime-les d’abord.',
    edition_in_use: 'Ce livre est encore dans ta bibliothèque ou ta liste d’envies : retire-le d’abord.',
    slug_frozen: 'L’adresse d’un billet de blog déjà publié ne change plus.',
    post_body_blank: 'Un billet de blog publié doit avoir un texte.',
    author_unnamed: 'L’auteur doit choisir un nom d’affichage avant la publication.',
    reference_not_found: 'Une référence ne correspond à rien dans le catalogue partagé.',
    image_type: 'L’image doit être au format PNG, JPEG ou WebP.',
    image_size: 'L’image ne doit pas dépasser 5 Mo.',
    image_missing: 'L’image n’a pas été envoyée. Recommence l’envoi.',
    image_mismatch: 'Le fichier reçu ne correspond pas à celui annoncé. Recommence l’envoi.',
    poster_image: 'Choisis une image envoyée pour ce billet de blog.',
    image_storage_unavailable: 'L’envoi d’images n’est pas disponible.',
    image_storage_failed: 'Le stockage des images ne répond pas. Réessaie plus tard.',
    quote_text: 'Une citation doit compter de 1 à 1 000 caractères.',
    meeting_cancelled: 'Cette rencontre est annulée.',
    meeting_started: 'Cette rencontre a commencé.',
    mobile_session_required: 'Cette action se fait depuis l’application mobile.',
    loan_open: 'Ce livre est encore prêté ou emprunté.',
    loan_needs_ownership: 'Seul un livre que tu possèdes peut être prêté, et seul un livre emprunté peut avoir un prêteur.',
    loan_returned: 'Ce livre a déjà été rendu.',
    already_owned: 'Tu possèdes déjà ce livre.',
    manual_edition: 'Un livre ajouté à la main reste dans la bibliothèque de la personne qui l’a ajouté.',
    rate_limited: 'Trop de requêtes. Merci de patienter un instant, puis de réessayer.',
    upstream: 'Un service externe est indisponible. Merci de réessayer plus tard.',
    internal: 'Une erreur est survenue sur le serveur. Merci de réessayer plus tard.',
    displayName: {
      empty: 'Saisis un nom d’affichage.',
      too_long: 'Le nom d’affichage ne doit pas dépasser 40 caractères.',
      control_characters: 'Le nom d’affichage contient des caractères non autorisés.',
      taken: 'Ce nom d’affichage est déjà pris.',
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
