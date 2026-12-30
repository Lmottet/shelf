import { http, HttpResponse } from 'msw';

import { getGetAdminBlogPostUrl, getListAdminBlogPostsUrl } from '@shelf/contract';
import type { AdminBlogPost } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from './api';

export const POST_ID = '01936f7e-0000-7000-8000-0000000000d1';

/** A draft as the API answers it. */
export function aPost(overrides: Partial<AdminBlogPost> = {}): AdminBlogPost {
  return {
    id: POST_ID,
    status: 'draft',
    slug: 'winter-reads',
    slug_frozen: false,
    title: 'Winter reads',
    excerpt: null,
    list_excerpt: 'Three books.',
    body: 'Three books.',
    language: 'en',
    rating: null,
    author_name: 'Ada',
    published_at: null,
    updated_at: null,
    poster_image_id: null,
    poster: null,
    images: [],
    references: [],
    ...overrides,
  };
}

/** The two reads of the Admin blog, of whatever `posts` answers now. */
export function postReads(posts: () => AdminBlogPost[]) {
  return [
    http.get(apiUrl(getListAdminBlogPostsUrl()), () => HttpResponse.json(posts())),
    http.get<{ id: string }>(apiUrl(getGetAdminBlogPostUrl(':id')), ({ params }) => {
      const post = posts().find((one) => one.id === params.id);
      return post ? HttpResponse.json(post) : problemResponse(aProblem(404, 'not_found'));
    }),
  ];
}
