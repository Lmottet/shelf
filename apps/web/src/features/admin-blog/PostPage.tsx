import { getRouteApi, Link } from '@tanstack/react-router';

import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { Loading } from '@/components/feedback/Loading';
import { useAdminPost } from '@/domain/blog/admin';

import { PostEditor } from './PostEditor';

const route = getRouteApi('/_authenticated/_frame/admin/blog/$postId');

function ReadPost({ postId }: Readonly<{ postId: string }>) {
  const post = useAdminPost(postId);
  // The editor keeps what it started from: it starts from what was just read, not from what was held.
  const isRead = post.isFetchedAfterMount || post.isError;
  return isRead ? (
    <Loaded query={post} isOneThing>
      {(found) => <PostEditor post={found} />}
    </Loaded>
  ) : (
    <Loading />
  );
}

/** One Post, on the whole width the screen has. */
export function PostPage() {
  const { t } = useTranslation('adminBlog');
  const { postId } = route.useParams();
  return (
    // Wider than the frame's column from 1024 px, so that the text and its preview are both readable.
    <div key={postId} data-wide-page className='flex min-w-0 flex-col gap-6 lg:ml-[calc(50%-min(44rem,50vw-1.5rem))] lg:w-[min(88rem,100vw-3rem)]'>
      <Link
        to='/admin/blog'
        className='inline-flex items-center gap-1.5 self-start rounded-sm text-sm font-medium text-primary focus-ring hover:underline max-sm:py-3'
      >
        <ArrowLeft aria-hidden className='size-4' />
        {t('back')}
      </Link>
      <ReadPost postId={postId} />
    </div>
  );
}
