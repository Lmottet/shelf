// What you can do with a book, by its Format and how you have it. What the screens offer: the API
// refuses none of it.

import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';

type Format = Edition['format'];

const WAYS = ['owned', 'wishlist', 'borrowed'] as const;

/** An audiobook is neither lent nor borrowed. */
export const isLendable = (format: Format | undefined) => format !== 'audio';

/** The ways to have a book of this Format; all of them while it is not known. */
export const waysToHave = (format: Format | undefined): readonly Ownership[] => WAYS.filter((how) => how !== 'borrowed' || isLendable(format));

/** Yours, and not lent to anyone. */
export const isAtHome = ({ ownership, lent }: Pick<OwnLibraryItem, 'ownership' | 'lent'>) => ownership === 'owned' && !lent;

/** Whether you can lend this book of yours. */
export const canBeLent = (item: OwnLibraryItem) => isAtHome(item) && isLendable(item.edition.format);
