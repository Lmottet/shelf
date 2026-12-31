import { useId, useState, type SyntheticEvent } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey, LIMITS } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useUploadImage } from '@/domain/blog/admin';

import { isStorageRefusal, refusalOf } from './image-file';

interface ImageFormProps {
  postId: string;
  file: File;
  onAdded: (url: string, description: string) => void;
  onCancel: () => void;
}

/** Asks what the image shows, sends it, and hands back where it is served. */
function ImageForm({ postId, file, onAdded, onCancel }: Readonly<ImageFormProps>) {
  const { t } = useTranslation(['adminBlog', 'errors']);
  const id = useId();
  const upload = useUploadImage(postId);
  const [description, setDescription] = useState('');
  const refusal = refusalOf(file);
  let failure: string | null = refusal ? t(refusal) : null;
  if (upload.error) failure = isStorageRefusal(upload.error) ? t('image.failed') : t(errorMessageKey(upload.error));

  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    // The dialog is inside no form, but its events reach the ones around it.
    event.stopPropagation();
    if (refusal || upload.isPending) return;
    upload.mutate(file, {
      onSuccess: ({ url }) => {
        onAdded(url, description);
      },
    });
  };

  return (
    <form noValidate onSubmit={submit} className='flex min-w-0 flex-col gap-4'>
      <p className='text-sm wrap-anywhere'>{file.name}</p>
      <div className='flex flex-col gap-2'>
        <Label htmlFor={id}>{t('image.alt')}</Label>
        <Input
          id={id}
          autoComplete='off'
          maxLength={LIMITS.imageAlt}
          value={description}
          onChange={(event) => {
            setDescription(event.target.value);
          }}
        />
      </div>
      {failure ? <ErrorAlert>{failure}</ErrorAlert> : null}
      <p role='status' className='text-sm'>
        {upload.isPending ? t('image.adding') : null}
      </p>
      <DialogFooter>
        <Button type='button' variant='outline' className='max-sm:h-11' onClick={onCancel}>
          {t('image.cancel')}
        </Button>
        <Button type='submit' className='max-sm:h-11' disabled={refusal !== null || upload.isPending}>
          {t('image.add')}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Opens for a file dropped, pasted or chosen. `onClosed` says where focus goes back to. */
export function ImageDialog({
  postId,
  file,
  onAdded,
  onCancel,
  onClosed,
}: Readonly<Omit<ImageFormProps, 'file'> & { file: File | null; onClosed: () => void }>) {
  const { t } = useTranslation('adminBlog');
  return (
    <Dialog
      open={file !== null}
      onOpenChange={(isOpen) => {
        if (!isOpen) onCancel();
      }}
    >
      <DialogContent
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          onClosed();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t('image.title')}</DialogTitle>
          <DialogDescription>{t('image.description')}</DialogDescription>
        </DialogHeader>
        {file ? <ImageForm postId={postId} file={file} onAdded={onAdded} onCancel={onCancel} /> : null}
      </DialogContent>
    </Dialog>
  );
}
