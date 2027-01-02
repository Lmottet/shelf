import type { Loan } from '@shelf/contract/model';

/** What the other end of a Loan is called: empty for a member who has no name to show. */
export const partyName = (other: Loan['other']) => (other.kind === 'user' ? (other.display_name ?? '') : other.name);
