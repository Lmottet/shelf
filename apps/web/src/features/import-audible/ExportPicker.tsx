import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

const AMAZON = 'https://www.amazon.com/hz/privacy-central/data-requests/preview.html';

interface ExportPickerProps {
  fileName: string | undefined;
  isBusy: boolean;
  onFile: (file: File) => void;
}

/** How to get the export from Amazon, and where to give it. */
export function ExportPicker({ fileName, isBusy, onFile }: Readonly<ExportPickerProps>) {
  const { t } = useTranslation('importAudible');
  const id = useId();
  return (
    <div className='flex flex-col items-start gap-3'>
      <ol className='list-decimal pl-5 text-sm'>
        <li>{t('step1')}</li>
        <li>{t('step2')}</li>
        <li>{t('step3')}</li>
      </ol>
      <a
        href={AMAZON}
        target='_blank'
        rel='noreferrer'
        className='rounded-sm touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'
      >
        {t('amazon')}
      </a>
      <div className='flex w-full flex-col gap-1.5'>
        <Label htmlFor={id}>{t('file')}</Label>
        <Input
          id={id}
          type='file'
          accept='.zip,.csv'
          disabled={isBusy}
          aria-describedby={`${id}-private`}
          onChange={(event) => {
            const file = event.target.files?.[0];
            // So that the same file can be chosen again.
            event.target.value = '';
            if (file) onFile(file);
          }}
        />
        {/* The field itself empties: the file read is said here. */}
        {fileName ? <p className='text-sm wrap-anywhere'>{t('chosen', { name: fileName })}</p> : null}
        <p id={`${id}-private`} className='text-sm text-muted-foreground'>
          {t('private')}
        </p>
      </div>
    </div>
  );
}
