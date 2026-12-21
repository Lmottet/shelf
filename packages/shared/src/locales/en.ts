import type { Translations } from './fr';

export const en = {
  domain: {
    user: 'User',
    admin: 'Admin',
    library: 'Library',
    libraryItem: 'Library Item',
    edition: 'Edition',
    wishlist: 'Wishlist',
    reading: 'Reading',
    tag: 'Tag',
    readingStatus: {
      not_started: 'Not started',
      reading: 'Reading',
      finished: 'Finished',
      abandoned: 'Abandoned',
    },
    format: {
      physical: 'Print',
      ebook: 'Ebook',
      audio: 'Audiobook',
    },
  },
  errors: {
    generic: 'Something went wrong. Please try again.',
    network: 'Can’t reach the server. Check your connection and try again.',
    validation: 'Some of the information is not valid.',
    bad_request: 'The request is not valid.',
    malformed_json: 'The request is not valid.',
    unsupported_media_type: 'The request is not valid.',
    payload_too_large: 'What you sent is too large.',
    unauthenticated: 'Your session has expired. Please sign in again.',
    forbidden: 'You don’t have access to this.',
    not_found: 'Not found.',
    method_not_allowed: 'This action is not possible.',
    timeout: 'The server took too long to answer. Please try again.',
    conflict: 'This already exists.',
    rate_limited: 'Too many requests. Wait a moment, then try again.',
    upstream: 'An outside service is unavailable. Please try again later.',
    internal: 'Something went wrong on the server. Please try again later.',
    displayName: {
      empty: 'Enter a display name.',
      too_long: 'The display name must be 40 characters or fewer.',
      control_characters: 'The display name contains characters that are not allowed.',
      taken: 'This display name is already taken.',
    },
  },
} as const satisfies Translations;
