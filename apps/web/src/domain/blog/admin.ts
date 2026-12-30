import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  confirmBlogImage,
  createBlogPost,
  deleteBlogPost,
  getAdminBlogPost,
  listAdminBlogPosts,
  publishBlogPost,
  setBlogPostReferences,
  signBlogImageUpload,
  unpublishBlogPost,
  updateBlogPost,
} from '@shelf/contract';
import type { AdminBlogPost, AdminBlogPostSummary, BlogPostChanges, BlogReferenceInput, NewBlogPost } from '@shelf/contract/model';
import { adminPostKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { putFile } from '@/libs/upload';

export function useAdminPosts() {
  return useQuery({
    // Each names its author.
    meta: { shows: ['blog-post', 'user'] },
    queryKey: adminPostKeys.list(),
    queryFn: ({ signal }) => unwrap(listAdminBlogPosts({ signal })),
  });
}

/** One Post, asked for again each time its editor opens: what is edited is what is saved now. */
export function useAdminPost(id: string) {
  return useQuery({
    meta: { shows: ['blog-post', 'user', ...editionSubjects] },
    queryKey: adminPostKeys.detail(id),
    queryFn: ({ signal }) => unwrap(getAdminBlogPost(id, { signal })),
    staleTime: 0,
  });
}

/** Writes what a change of a Post answered into its read. */
function useShowPost() {
  const queryClient = useQueryClient();
  return async (post: AdminBlogPost) => {
    await queryClient.cancelQueries({ queryKey: adminPostKeys.detail(post.id) });
    queryClient.setQueryData(adminPostKeys.detail(post.id), post);
  };
}

export function useCreatePost() {
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: (post: NewBlogPost) => unwrap(createBlogPost(post)),
  });
}

/** Changes what `changes` names, and leaves the rest. */
export function useUpdatePost(id: string) {
  const show = useShowPost();
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: (changes: BlogPostChanges) => unwrap(updateBlogPost(id, changes)),
    onSuccess: show,
  });
}

export function useSetPostReferences(id: string) {
  const show = useShowPost();
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: (references: BlogReferenceInput[]) => unwrap(setBlogPostReferences(id, references)),
    onSuccess: show,
  });
}

export function usePublishPost(id: string) {
  const show = useShowPost();
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: () => unwrap(publishBlogPost(id)),
    onSuccess: show,
  });
}

export function useUnpublishPost(id: string) {
  const show = useShowPost();
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: () => unwrap(unpublishBlogPost(id)),
    onSuccess: show,
  });
}

/** Deletes a Post. `leave` runs before its page could read it again and find nothing. */
export function useDeletePost(id: string, leave: () => Promise<unknown>) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: async () => {
      await unwrap(deleteBlogPost(id));
    },
    onSuccess: async () => {
      await queryClient.cancelQueries({ queryKey: adminPostKeys.list() });
      await leave();
      queryClient.setQueryData<AdminBlogPostSummary[]>(adminPostKeys.list(), (held) => held?.filter((post) => post.id !== id));
      queryClient.removeQueries({ queryKey: adminPostKeys.detail(id) });
    },
  });
}

/**
 * Puts an image in a Post: the API signs an upload, the file goes straight to storage, and the API
 * confirms it. Answers the image's id and the URL it is served at.
 */
export function useUploadImage(id: string) {
  return useMutation({
    meta: { modifies: ['blog-post'] },
    mutationFn: async (file: File) => {
      const upload = await unwrap(signBlogImageUpload(id, { content_type: file.type, bytes: file.size }));
      await putFile(upload.upload_url, upload.headers, file);
      return unwrap(confirmBlogImage(id, upload.image_id));
    },
  });
}
