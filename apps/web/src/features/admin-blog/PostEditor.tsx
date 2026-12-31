import { useEffect, useRef, useState, type SyntheticEvent } from 'react';

import { useNavigate } from '@tanstack/react-router';

import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { AdminBlogPost } from '@shelf/contract/model';
import { ApiError, errorMessageKey, LIMITS } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext, useFieldMessage } from '@/components/form/field-messages';
import { useRefusal, type Refusal } from '@/components/form/use-refusal';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useDeletePost, usePublishPost, useSetPostReferences, useUnpublishPost, useUpdatePost } from '@/domain/blog/admin';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatDateAndTime, formatInstantDay } from '@/utils/format';

import { dropCopy, keepCopy, readCopy, type LocalCopy } from './local-copy';
import { changesOf, isDirty, isSameReferences, referencesOf, valuesOf, type PostValues } from './post-values';
import { PostDetails } from './PostDetails';
import { Preview } from './Preview';
import { TextEditor } from './TextEditor';

/** The field a refusal is about, when it is about one. */
const fieldOf: Partial<Record<string, 'body' | 'posterAlt' | 'slug'>> = {
  post_body_blank: 'body',
  poster_image: 'posterAlt',
  conflict: 'slug',
  slug_frozen: 'slug',
};

function refusalOf(error: Error): Refusal<PostValues> | undefined {
  if (!(error instanceof ApiError) || !error.code) return undefined;
  const field = fieldOf[error.code];
  if (!field) return undefined;
  // A taken address is the one `conflict` of a Post.
  return { field, message: error.code === 'conflict' ? 'form.slugTaken' : errorMessageKey(error) };
}

/**
 * The form of one Post and what saves it. `baseline` is what the API holds of what is typed: it
 * moves only on a save, so that nothing read again undoes typing.
 */
function usePostForm(post: AdminBlogPost) {
  const [baseline, setBaseline] = useState(() => valuesOf(post));
  const form = useForm<PostValues>({ defaultValues: baseline });
  // `form` keeps its identity: what is drawn must be read through `useWatch`, not `form.getValues`.
  const values = useWatch({ control: form.control, compute: (typed: PostValues) => typed });
  const update = useUpdatePost(post.id);
  const references = useSetPostReferences(post.id);

  /** Sends what changed: the text and details, then the references, which the API takes apart. */
  const didSave = async (): Promise<boolean> => {
    update.reset();
    references.reset();
    form.clearErrors();
    if (!(await form.trigger())) return false;
    const sent = structuredClone(form.getValues());
    const changes = changesOf(baseline, sent);
    if (changes.poster && !changes.poster.alt) {
      form.setError('posterAlt', { message: 'poster.altRequired' });
      return false;
    }
    let saved = baseline;
    let isWhole = true;
    if (Object.keys(changes).length > 0) {
      try {
        await update.mutateAsync(changes);
        saved = { ...sent, references: saved.references };
      } catch {
        // Said by its field or by the button, from the mutation.
        isWhole = false;
      }
    }
    if (!isSameReferences(baseline, sent)) {
      try {
        await references.mutateAsync(referencesOf(sent));
        saved = { ...saved, references: sent.references };
      } catch {
        // Said by the button, from the mutation.
        isWhole = false;
      }
    }
    setBaseline(saved);
    return isWhole;
  };

  // The field a refusal is about may be far from the button pressed: focus is the page's to move.
  const textFailure = useRefusal(form, update.error, refusalOf, { shouldFocus: false });

  return { form, baseline, values, didSave, textFailure, update, references };
}

/** Why the last save went wrong, where no field says it. */
function SaveFailures({ text, references }: Readonly<{ text: Error | null; references: Error | null }>) {
  const { t } = useTranslation(['adminBlog', 'errors']);
  return (
    <>
      {text ? <ErrorAlert>{t('actions.textFailed', { reason: t(errorMessageKey(text)) })}</ErrorAlert> : null}
      {references ? <ErrorAlert>{t('actions.referencesFailed', { reason: t(errorMessageKey(references)) })}</ErrorAlert> : null}
    </>
  );
}

function TitleField({ form }: Readonly<{ form: ReturnType<typeof usePostForm>['form'] }>) {
  const { t } = useTranslation('adminBlog');
  return (
    <Field control={form.control} name='title' label={t('form.title')} rules={{ validate: (title) => title.trim() !== '' || 'form.titleRequired' }}>
      {(field) => <Input autoComplete='off' maxLength={LIMITS.postTitle} aria-required className='text-lg font-semibold md:text-lg' {...field} />}
    </Field>
  );
}

/** The text and its preview: side by side where the screen is wide, one at a time where it isn't. */
function Writing({ post, form, values }: Readonly<{ post: AdminBlogPost; form: ReturnType<typeof usePostForm>['form']; values: PostValues }>) {
  const { t } = useTranslation('adminBlog');
  const message = useFieldMessage();
  const [isPreviewAsked, setIsPreviewAsked] = useState(false);
  const [isPreviewHidden, setIsPreviewHidden] = useState(false);
  const { errors } = useFormState({ control: form.control });
  const bodyError = errors.body?.message;
  // What was refused is in the text, not in its preview.
  const isPreviewShown = isPreviewAsked && !bodyError;

  return (
    <div className='flex flex-col gap-3'>
      <div role='group' aria-label={t('view.label')} className='flex gap-1 self-start rounded-lg bg-muted p-1 lg:hidden'>
        {([false, true] as const).map((isPreview) => (
          <Button
            key={String(isPreview)}
            type='button'
            size='sm'
            variant={isPreviewShown === isPreview ? 'outline' : 'ghost'}
            isTouchSized
            aria-pressed={isPreviewShown === isPreview}
            onClick={() => {
              setIsPreviewAsked(isPreview);
            }}
          >
            {t(isPreview ? 'view.preview' : 'view.write')}
          </Button>
        ))}
      </div>
      <Button
        type='button'
        variant='ghost'
        size='sm'
        className='self-end max-lg:hidden'
        onClick={() => {
          setIsPreviewHidden(!isPreviewHidden);
        }}
      >
        {t(isPreviewHidden ? 'view.show' : 'view.hide')}
      </Button>
      <div className={cn('grid items-start gap-8', !isPreviewHidden && 'lg:grid-cols-2')}>
        <div className={cn('min-w-0', isPreviewShown && 'max-lg:hidden')}>
          <TextEditor
            postId={post.id}
            value={values.body}
            onChange={(body) => {
              form.clearErrors('body');
              form.setValue('body', body);
            }}
            error={message(bodyError)}
          />
        </div>
        <Preview
          post={post}
          values={values}
          className={cn(
            'min-w-0 rounded-xl border bg-card p-5 lg:max-h-[calc(100dvh-10rem)] lg:overflow-y-auto',
            !isPreviewShown && 'max-lg:hidden',
            isPreviewHidden && 'lg:hidden',
          )}
        />
      </div>
    </div>
  );
}

/** Offers the text this browser kept and the API never got. */
function Offer({ copy, onRestore, onDiscard }: Readonly<{ copy: LocalCopy; onRestore: () => void; onDiscard: () => void }>) {
  const { t } = useTranslation('adminBlog');
  const language = useLanguage();
  return (
    <div role='status' className='flex flex-col items-start gap-3 rounded-xl border bg-card p-4'>
      <p>{t('offer.text', { when: formatDateAndTime(new Date(copy.at).toISOString(), language) })}</p>
      <div className='flex flex-wrap gap-3'>
        <Button type='button' isTouchSized onClick={onRestore}>
          {t('offer.restore')}
        </Button>
        <ConfirmDialog
          trigger={
            <Button type='button' variant='outline' isTouchSized>
              {t('offer.discard')}
            </Button>
          }
          title={t('offer.title')}
          description={t('offer.warning')}
          cancel={t('offer.keep')}
          confirm={t('offer.discard')}
          onConfirm={onDiscard}
        />
      </div>
    </div>
  );
}

/** Whether this browser takes a copy at all: the leave warning must not promise one otherwise. */
function canKeep() {
  try {
    localStorage.setItem('shelf.storage-check', '1');
    localStorage.removeItem('shelf.storage-check');
    return true;
  } catch {
    return false;
  }
}

/** Writing one Post: its text, what goes with it, and publishing it. */
export function PostEditor({ post }: Readonly<{ post: AdminBlogPost }>) {
  const { t } = useTranslation(['adminBlog', 'errors']);
  const language = useLanguage();
  const navigate = useNavigate();
  const { form, baseline, values, didSave, textFailure, references } = usePostForm(post);
  const publish = usePublishPost(post.id);
  const unpublish = useUnpublishPost(post.id);
  const goneRef = useRef(false);
  const remove = useDeletePost(post.id, async () => {
    goneRef.current = true;
    dropCopy(post.id);
    await navigate({ to: '/admin/blog', replace: true });
  });
  const [isKeeping] = useState(canKeep);
  const [isSaving, setIsSaving] = useState(false);
  const [isSaved, setIsSaved] = useState(false);
  const [offer, setOffer] = useState<LocalCopy | null>(() => {
    const copy = readCopy(post.id);
    return copy && isDirty(valuesOf(post), copy.values) ? copy : null;
  });
  const isUnsaved = isDirty(baseline, values);

  // While a copy is on offer, it is not written over.
  useEffect(() => {
    if (offer || goneRef.current) return;
    if (isUnsaved) keepCopy(post.id, values);
    else dropCopy(post.id);
  });

  const isPublished = post.status === 'published';
  const isBusy = isSaving || publish.isPending || unpublish.isPending || remove.isPending;

  const presses = latestPress(publish, unpublish, remove);
  const submit = async (andThen?: () => void) => {
    presses.reset();
    setIsSaved(false);
    setIsSaving(true);
    const isWhole = await didSave();
    setIsSaving(false);
    setIsSaved(isWhole);
    if (isWhole) andThen?.();
  };
  const onSubmit = (event: SyntheticEvent) => {
    event.preventDefault();
    if (!isBusy) void submit();
  };

  const failure = useRefusal(form, presses.error, refusalOf, { shouldFocus: false });
  // The field a refusal is about may be far from the button pressed.
  const { errors } = useFormState({ control: form.control });
  const refusedField = (['title', 'body', 'posterAlt', 'slug'] as const).find((name) => errors[name]);
  useEffect(() => {
    if (!refusedField) return;
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
  }, [refusedField]);

  return (
    <FieldMessagesContext value='adminBlog'>
      <Form {...form}>
        <div className='flex flex-col gap-1'>
          <PageTitle>{post.title}</PageTitle>
          <p className='tabular flex flex-wrap gap-x-4 text-sm text-muted-foreground'>
            <span className='font-semibold text-foreground'>
              {isPublished && post.published_at ? t('publishedOn', { date: formatInstantDay(post.published_at, language) }) : t('draft')}
            </span>
            {post.updated_at ? <span>{t('updatedOn', { date: formatInstantDay(post.updated_at, language) })}</span> : null}
          </p>
        </div>
        {offer ? (
          <Offer
            copy={offer}
            onRestore={() => {
              const kept = offer.values;
              form.reset({ ...kept, slug: post.slug_frozen ? post.slug : kept.slug }, { keepDefaultValues: true });
              setOffer(null);
            }}
            onDiscard={() => {
              dropCopy(post.id);
              setOffer(null);
            }}
          />
        ) : null}
        {/* Nothing is typed until the kept text is restored or discarded. */}
        <form noValidate onSubmit={onSubmit} inert={offer !== null} className='flex flex-col gap-6'>
          <div className='sticky top-0 z-20 flex flex-col items-start gap-2 border-b bg-background py-3'>
            <div className='flex flex-wrap items-center gap-3'>
              <Button type='submit' isTouchSized disabled={!isUnsaved || isBusy}>
                {t('save')}
              </Button>
              {isPublished ? (
                <Button
                  type='button'
                  variant='outline'
                  isTouchSized
                  disabled={isBusy}
                  onClick={() => {
                    unpublish.mutate();
                  }}
                >
                  {t('actions.unpublish')}
                </Button>
              ) : (
                <Button
                  type='button'
                  variant='outline'
                  isTouchSized
                  disabled={isBusy}
                  onClick={() => {
                    void submit(() => {
                      publish.mutate();
                    });
                  }}
                >
                  {t('actions.publish')}
                </Button>
              )}
              <p role='status' className='text-sm'>
                {isSaved && !isUnsaved ? t('actions.saved') : null}
              </p>
            </div>
            <SaveFailures text={textFailure} references={references.error} />
            {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
          </div>
          <div className='-mt-4 flex flex-col gap-1 empty:hidden'>
            {isPublished ? <p className='text-sm text-muted-foreground'>{t('actions.liveNote')}</p> : null}
            {post.slug_frozen ? null : <p className='text-sm text-muted-foreground'>{t('actions.firstNote')}</p>}
          </div>
          <TitleField form={form} />
          <Writing post={post} form={form} values={values} />
          <PostDetails post={post} form={form} />
        </form>
        <div className='border-t pt-5'>
          <ConfirmDialog
            trigger={
              <Button variant='outline' className='text-destructive' isTouchSized disabled={isBusy}>
                {t('delete.action')}
              </Button>
            }
            title={t('delete.title', { name: post.title })}
            description={t('delete.warning')}
            cancel={t('delete.keep')}
            confirm={t('delete.confirm')}
            onConfirm={() => {
              remove.mutate();
            }}
          />
        </div>
      </Form>
      <UnsavedChangesGuard unsaved={() => !goneRef.current && isDirty(baseline, form.getValues())} warning={isKeeping ? t('leave') : undefined} />
    </FieldMessagesContext>
  );
}
