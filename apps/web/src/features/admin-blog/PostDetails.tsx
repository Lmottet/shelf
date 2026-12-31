import { Controller, useFormState, useWatch, type UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { AdminBlogPost } from '@shelf/contract/model';
import { isLanguage, languages, LIMITS } from '@shelf/shared';

import { Field } from '@/components/form/Field';
import { useFieldMessage } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { RatingInput } from '@/features/library-item/Rating';
import { ReferencePicker } from '@/features/reference-picker/ReferencePicker';

import { isSlug, type PostValues } from './post-values';
import { PosterField } from './PosterField';

/** What goes with a Post's text. */
export function PostDetails({ post, form }: Readonly<{ post: AdminBlogPost; form: UseFormReturn<PostValues> }>) {
  const { t } = useTranslation(['adminBlog', 'app']);
  const message = useFieldMessage();
  const [posterId, posterAlt, rating, title] = useWatch({ control: form.control, name: ['posterId', 'posterAlt', 'rating', 'title'] });
  const { errors } = useFormState({ control: form.control });
  const posterError = errors.posterAlt?.message;
  const ratingLabel = post.author_name ? t('form.ratingBy', { name: post.author_name }) : t('form.rating');

  return (
    <section aria-labelledby='post-details' className='flex w-full max-w-2xl flex-col gap-6 border-t pt-6'>
      <h2 id='post-details' className='font-serif text-2xl font-semibold tracking-tight'>
        {t('details')}
      </h2>
      <PosterField
        postId={post.id}
        images={post.images}
        posterId={posterId}
        alt={posterAlt}
        onPick={(id) => {
          form.clearErrors('posterAlt');
          if (id !== posterId) form.setValue('posterAlt', id === post.poster_image_id ? (post.poster?.alt ?? '') : '');
          form.setValue('posterId', id);
        }}
        onAlt={(alt) => {
          form.clearErrors('posterAlt');
          form.setValue('posterAlt', alt);
        }}
        error={message(posterError)}
      />
      <Field control={form.control} name='excerpt' label={t('form.excerpt')} description={t('form.excerptHint')}>
        {(field) => <Textarea rows={3} maxLength={LIMITS.postExcerpt} {...field} />}
      </Field>
      <div className='flex flex-col items-start gap-2'>
        <p aria-hidden className='text-sm font-medium'>
          {ratingLabel}
        </p>
        <RatingInput
          title={title}
          label={ratingLabel}
          rating={rating ?? 0}
          onRate={(stars) => {
            form.setValue('rating', stars);
          }}
        />
        {rating ? (
          <Button
            type='button'
            variant='link'
            className='h-auto p-0 max-sm:py-2'
            onClick={() => {
              form.setValue('rating', null);
            }}
          >
            {t('form.noRating')}
          </Button>
        ) : null}
      </div>
      <Field control={form.control} name='language' label={t('form.language')}>
        {(field) => (
          <NativeSelect
            {...field}
            onChange={(event) => {
              if (isLanguage(event.target.value)) field.onChange(event.target.value);
            }}
          >
            {languages.map((code) => (
              <NativeSelectOption key={code} value={code}>
                {t(`app:language.names.${code}`)}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        )}
      </Field>
      <Field
        control={form.control}
        name='slug'
        label={t('form.slug')}
        description={t(post.slug_frozen ? 'form.slugFrozen' : 'form.slugHint')}
        rules={{ validate: (slug) => post.slug_frozen || isSlug(slug.trim()) || 'form.slugInvalid' }}
      >
        {(field) => <Input autoComplete='off' spellCheck={false} maxLength={LIMITS.postSlug} readOnly={post.slug_frozen} {...field} />}
      </Field>
      <Controller
        control={form.control}
        name='references'
        render={({ field }) => (
          <ReferencePicker label={t('form.references')} value={field.value} onChange={field.onChange} max={LIMITS.postReferences} withAuthors />
        )}
      />
    </section>
  );
}
