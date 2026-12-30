import type { AdminBlogPost, BlogPostChanges, BlogReference, BlogReferenceInput, Language } from '@shelf/contract/model';

import { chosenAuthor, chosenBook, chosenSeries, type ChosenReference } from '@/features/reference-picker/chosen';

export const MAX_REFERENCES = 30;

/** The form of a Post. */
export interface PostValues {
  title: string;
  slug: string;
  body: string;
  excerpt: string;
  language: Language;
  rating: number | null;
  posterId: string | null;
  posterAlt: string;
  references: ChosenReference[];
}

function chosen(reference: BlogReference): ChosenReference {
  if (reference.kind === 'edition') return chosenBook(reference.edition);
  return reference.kind === 'series' ? chosenSeries(reference.series) : chosenAuthor(reference.author);
}

/** A chosen reference as a Post's cards show it. */
export function cardOf(reference: ChosenReference): BlogReference {
  if (reference.kind === 'edition') return { kind: 'edition', edition: reference.edition };
  const named = { id: reference.id, name: reference.name };
  return reference.kind === 'series' ? { kind: 'series', series: named } : { kind: 'author', author: named };
}

export const valuesOf = (post: AdminBlogPost): PostValues => ({
  title: post.title,
  slug: post.slug,
  body: post.body,
  excerpt: post.excerpt ?? '',
  language: post.language,
  rating: post.rating ?? null,
  posterId: post.poster_image_id ?? null,
  posterAlt: post.poster?.alt ?? '',
  references: post.references.map((reference) => chosen(reference)),
});

const posterOf = ({ posterId, posterAlt }: PostValues) => (posterId ? { image_id: posterId, alt: posterAlt.trim() } : null);

/**
 * Only what was changed from `held`: a field resent as it was could undo the other Admin's change.
 * The References go apart, `referencesOf`.
 */
export function changesOf(held: PostValues, typed: PostValues): BlogPostChanges {
  const sent = (values: PostValues) => ({
    title: values.title.trim(),
    slug: values.slug.trim(),
    body: values.body,
    excerpt: values.excerpt.trim() || null,
    language: values.language,
    rating: values.rating,
    poster: posterOf(values),
  });
  const before: Record<string, unknown> = sent(held);
  return Object.fromEntries(Object.entries(sent(typed)).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key])));
}

export const referencesOf = (values: PostValues): BlogReferenceInput[] => values.references.map(({ kind, id }) => ({ kind, id }));

export const isSameReferences = (held: PostValues, typed: PostValues) => JSON.stringify(referencesOf(held)) === JSON.stringify(referencesOf(typed));

export const isDirty = (held: PostValues, typed: PostValues) => Object.keys(changesOf(held, typed)).length > 0 || !isSameReferences(held, typed);

export const isSlug = (slug: string) => slug.length <= 80 && slug.split('-').every((word) => /^[a-z0-9]+$/.test(word));
