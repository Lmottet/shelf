import { useId, useRef, useState, type SyntheticEvent } from 'react';

import { Link, useNavigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { AdminBlogPostSummary, Language } from '@shelf/contract/model';
import { errorMessageKey, isLanguage, languages, LIMITS } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useAdminPosts, useCreatePost } from '@/domain/blog/admin';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

/** Asks for what a draft needs, then opens it. */
function NewPostForm() {
  const { t } = useTranslation(['adminBlog', 'errors', 'app']);
  const id = useId();
  const navigate = useNavigate();
  const create = useCreatePost();
  const shown = useLanguage();
  const [title, setTitle] = useState('');
  const [language, setLanguage] = useState<Language>(shown);
  const [isBlank, setIsBlank] = useState(false);
  // Read when the page is left, which a created draft does by itself.
  const dirtyRef = useRef(false);
  const refusal = create.error ? t(errorMessageKey(create.error)) : null;
  const message = isBlank ? t('form.titleRequired') : refusal;

  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    setIsBlank(!title.trim());
    if (!title.trim() || create.isPending || create.isSuccess) return;
    create.mutate(
      { title: title.trim(), language },
      {
        onSuccess: (post) => {
          dirtyRef.current = false;
          void navigate({ to: '/admin/blog/$postId', params: { postId: post.id } });
        },
      },
    );
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-4'>
      <UnsavedChangesGuard unsaved={() => dirtyRef.current} />
      <div className='flex flex-col gap-2'>
        <Label htmlFor={`${id}-title`}>{t('create.name')}</Label>
        <Input
          id={`${id}-title`}
          autoComplete='off'
          maxLength={LIMITS.postTitle}
          aria-required
          aria-invalid={message !== null}
          aria-describedby={message === null ? undefined : `${id}-error`}
          value={title}
          onChange={(event) => {
            setTitle(event.target.value);
            dirtyRef.current = event.target.value.trim() !== '';
            setIsBlank(false);
          }}
        />
        {message === null ? null : (
          <p id={`${id}-error`} role='alert' className='text-sm text-destructive'>
            {message}
          </p>
        )}
      </div>
      <div className='flex flex-col gap-2'>
        <Label htmlFor={`${id}-language`}>{t('create.language')}</Label>
        <NativeSelect
          id={`${id}-language`}
          value={language}
          onChange={(event) => {
            if (isLanguage(event.target.value)) setLanguage(event.target.value);
          }}
        >
          {languages.map((code) => (
            <NativeSelectOption key={code} value={code}>
              {t(`app:language.names.${code}`)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      <DialogFooter>
        <Button type='submit' className='max-sm:h-11' disabled={create.isPending || create.isSuccess}>
          {t('create.submit')}
        </Button>
      </DialogFooter>
    </form>
  );
}

function NewPost() {
  const { t } = useTranslation('adminBlog');
  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button className='max-sm:h-11'>{t('new')}</Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t('new')}</DialogTitle>
          <DialogDescription>{t('create.description')}</DialogDescription>
        </DialogHeader>
        <NewPostForm />
      </DialogContent>
    </Dialog>
  );
}

function Row({ post }: Readonly<{ post: AdminBlogPostSummary }>) {
  const { t } = useTranslation(['adminBlog', 'app']);
  const language = useLanguage();
  return (
    <li className='grid gap-x-6 gap-y-1 py-3 md:grid-cols-[minmax(0,1fr)_18rem]'>
      <div className='flex min-w-0 flex-col items-start'>
        <h3 lang={post.language} className='max-w-full font-serif text-lg leading-snug font-semibold wrap-anywhere'>
          <Link
            to='/admin/blog/$postId'
            params={{ postId: post.id }}
            className='block rounded-sm text-primary focus-ring hover:underline max-sm:py-2'
          >
            {post.title}
          </Link>
        </h3>
        <p className='flex flex-wrap gap-x-3 text-sm text-muted-foreground'>
          <span>{t(`app:language.names.${post.language}`)}</span>
          {post.author_name ? <span className='wrap-anywhere'>{t('by', { name: post.author_name })}</span> : null}
        </p>
      </div>
      {/* A draft has no date: the API gives none for its last edit. */}
      {post.status === 'published' && post.published_at ? (
        <p className='tabular flex flex-wrap gap-x-3 text-sm md:flex-col md:items-end'>
          <span>{t('publishedOn', { date: formatInstantDay(post.published_at, language) })}</span>
          {post.updated_at ? (
            <span className='text-muted-foreground'>{t('updatedOn', { date: formatInstantDay(post.updated_at, language) })}</span>
          ) : null}
        </p>
      ) : null}
    </li>
  );
}

function Section({ title, posts }: Readonly<{ title: string; posts: readonly AdminBlogPostSummary[] }>) {
  const titleId = useId();
  if (posts.length === 0) return null;
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-2'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
        {title}
      </h2>
      <ul className='divide-y border-y'>
        {posts.map((post) => (
          <Row key={post.id} post={post} />
        ))}
      </ul>
    </section>
  );
}

/** Every Post, to find one to work on, and the way to start one. */
export function AdminBlogPage() {
  const { t } = useTranslation('adminBlog');
  const posts = useAdminPosts();
  return (
    <div className='flex w-full flex-col gap-8'>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <PageTitle>{t('title')}</PageTitle>
        {/* With no Post yet, the empty page offers it instead. */}
        {posts.data?.length ? <NewPost /> : null}
      </div>
      <Loaded query={posts}>
        {(found) =>
          found.length === 0 ? (
            <EmptyState message={t('empty')}>
              <NewPost />
            </EmptyState>
          ) : (
            <>
              {/* The API answers the most recently edited first. */}
              <Section title={t('drafts')} posts={found.filter((post) => post.status === 'draft')} />
              <Section title={t('published')} posts={found.filter((post) => post.status === 'published')} />
            </>
          )
        }
      </Loaded>
    </div>
  );
}
