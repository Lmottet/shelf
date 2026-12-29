// What the Worker's pages and documents have in common.

/** How long a page or a document waits for the API before saying it can't load. */
export const patience = 15_000;

/** What the API's own answers say (apps/api/src/blog/public.rs): a change shows within minutes. */
export const cached = 'public, max-age=300, stale-while-revalidate=86400';

export function logLoadFailure(address: URL, error: unknown) {
  console.error('the blog could not load', { path: address.pathname, error: String(error) });
}
