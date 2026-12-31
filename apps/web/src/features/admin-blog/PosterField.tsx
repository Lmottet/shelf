import { useId, useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { BlogImage } from '@shelf/contract/model';
import { errorMessageKey, LIMITS } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useUploadImage } from '@/domain/blog/admin';
import { cn } from '@/utils/cn';

import { IMAGE_TYPES, isStorageRefusal, refusalOf } from './image-file';

interface PosterFieldProps {
  postId: string;
  images: readonly BlogImage[];
  posterId: string | null;
  alt: string;
  onPick: (posterId: string | null) => void;
  onAlt: (alt: string) => void;
  /** Why the Poster or its description was refused. */
  error: string | undefined;
}

/** The Post's Poster: one of its images or an uploaded one, and what it shows. */
export function PosterField({ postId, images, posterId, alt, onPick, onAlt, error }: Readonly<PosterFieldProps>) {
  const { t } = useTranslation(['adminBlog', 'errors']);
  const id = useId();
  const pickerRef = useRef<HTMLInputElement>(null);
  const upload = useUploadImage(postId);
  const [refusal, setRefusal] = useState<'image.type' | 'image.size' | null>(null);
  const usable = images.filter((one) => one.confirmed && one.url);
  let failure: string | null = refusal ? t(refusal) : null;
  if (upload.error) failure = isStorageRefusal(upload.error) ? t('image.failed') : t(errorMessageKey(upload.error));

  const send = (file: File) => {
    upload.reset();
    const refused = refusalOf(file);
    setRefusal(refused);
    if (refused) return;
    upload.mutate(file, {
      onSuccess: ({ image_id }) => {
        onPick(image_id);
      },
    });
  };

  return (
    <fieldset className='flex min-w-0 flex-col gap-3'>
      <legend className='mb-2 text-sm font-medium'>{t('poster.title')}</legend>
      {usable.length > 0 ? (
        <div role='radiogroup' aria-label={t('poster.choose')} className='flex flex-wrap gap-2'>
          {usable.map((one, index) => (
            <label
              key={one.image_id}
              className={cn(
                'cursor-pointer rounded-lg border-2 p-0.5 has-focus-visible:ring-2 has-focus-visible:ring-ring',
                one.image_id === posterId ? 'border-primary' : 'border-transparent',
              )}
            >
              <input
                type='radio'
                name={`${id}-poster`}
                className='sr-only'
                checked={one.image_id === posterId}
                onChange={() => {
                  onPick(one.image_id);
                }}
              />
              <span className='sr-only'>{t('poster.image', { number: index + 1 })}</span>
              <img src={one.url ?? ''} alt='' loading='lazy' className='h-16 w-24 rounded-md bg-muted object-cover' />
            </label>
          ))}
        </div>
      ) : null}
      <div className='flex flex-wrap items-center gap-3'>
        <Button
          type='button'
          variant='outline'
          className='max-sm:h-11'
          disabled={upload.isPending}
          onClick={() => {
            pickerRef.current?.click();
          }}
        >
          {t('poster.upload')}
        </Button>
        {posterId ? (
          <Button
            type='button'
            variant='ghost'
            className='max-sm:h-11'
            onClick={() => {
              onPick(null);
              onAlt('');
            }}
          >
            {t('poster.remove')}
          </Button>
        ) : null}
        <p role='status' className='text-sm'>
          {upload.isPending ? t('poster.uploading') : null}
        </p>
      </div>
      <input
        ref={pickerRef}
        type='file'
        accept={IMAGE_TYPES.join(',')}
        className='hidden'
        aria-label={t('poster.upload')}
        onChange={(event) => {
          const chosen = event.target.files?.[0];
          event.target.value = '';
          if (chosen) send(chosen);
        }}
      />
      {failure ? <ErrorAlert>{failure}</ErrorAlert> : null}
      {posterId ? (
        <div className='flex flex-col gap-2'>
          <Label htmlFor={id}>{t('poster.alt')}</Label>
          <Input
            id={id}
            autoComplete='off'
            maxLength={LIMITS.imageAlt}
            aria-required
            aria-invalid={error !== undefined}
            aria-describedby={`${id}-hint`}
            value={alt}
            onChange={(event) => {
              onAlt(event.target.value);
            }}
          />
          <p id={`${id}-hint`} className='text-sm text-muted-foreground'>
            {t('poster.altHint')}
          </p>
        </div>
      ) : null}
      {error === undefined ? null : (
        <p role='alert' className='text-sm text-destructive'>
          {error}
        </p>
      )}
    </fieldset>
  );
}
