// What two Editions' titles and Authors are compared by, to tell whether they are one book. How sure
// that must be is each caller's to say.

import { fold } from '@/utils/fold';

// What an Edition adds to a title, in brackets, that says nothing of which book it is.
const BRACKETED = /[([][^()[\]]*[)\]]/g;
const ADDED = /\b(?:book|series|edition|unabridged|novel|dramatized|trilogy|saga)\b/i;
const NUMBERED = /, book \d+$/i;

/** A title without those additions, otherwise as written: fit to search for. */
export const bareTitle = (title: string) =>
  title
    .replaceAll(BRACKETED, (group) => (ADDED.test(group) ? '' : group))
    .replaceAll(/ {2,}/g, ' ')
    // A bracket taken out from before a comma leaves its space.
    .replaceAll(' ,', ',')
    .trim();

/** Without the ", Book 2" that closes it, which an audiobook has more often than a print book. */
export const unnumbered = (title: string) => title.replace(NUMBERED, () => '');

/** An Author's name as compared: "J.K." and "J. K." are one person. */
export const authorKey = (name: string) => fold(name).replaceAll(/[. ]/g, '');

const VOLUME = /(?:\bbook |\bvol(?:ume|\.)? |#)(\d+(?:\.\d+)?)/i;

/** The volume a title says it is, which `bareTitle` may drop. */
export function volumeIn(title: string): number | undefined {
  const volume = VOLUME.exec(title)?.[1];
  return volume === undefined ? undefined : Number(volume);
}
