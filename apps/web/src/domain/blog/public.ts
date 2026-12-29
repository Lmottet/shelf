import { getBlogPost, listBlogPosts } from '@shelf/contract';
import type { ListBlogPostsParams } from '@shelf/contract/model';

import { unwrap } from '@/libs/api';

// What anyone reads of the blog, signed in or not. The Worker is the only caller, and it keeps
// nothing: no query keys, and `signal` says how long it waits.

export const listPublicPosts = (params: ListBlogPostsParams, signal: AbortSignal) => unwrap(listBlogPosts(params, { signal }));

export const getPublicPost = (slug: string, signal: AbortSignal) => unwrap(getBlogPost(slug, { signal }));
