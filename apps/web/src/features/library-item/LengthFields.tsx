import { useForm, type UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Format, LengthChange } from '@shelf/contract/model';

import { Field } from '@/components/form/Field';
import { Input } from '@/components/ui/input';
import { lengthMaximums, MAX_HOURS, typedLength } from '@/domain/library-item/length';

/** What is counted for each Format; audio adds hours to its minutes. */
const labels = { physical: 'length.pages', ebook: 'length.chapters', audio: 'length.minutes' } as const;

interface LengthValues {
  hours: string;
  count: string;
}

/** A Length being typed, empty at first. `onSave` is given none when nothing was. */
export function useLengthForm(format: Format, onSave: (length?: LengthChange) => void) {
  const form = useForm<LengthValues>({ defaultValues: { hours: '', count: '' } });
  const submit = form.handleSubmit(({ hours, count }) => {
    onSave(typedLength(format, Number(hours), Number(count)));
  });
  return { form, submit };
}

/** Its fields. Their messages are those of the `libraryItem` namespace. */
export function LengthFields({ format, form }: Readonly<{ format: Format; form: UseFormReturn<LengthValues> }>) {
  const { t } = useTranslation('libraryItem');
  const field = (name: keyof LengthValues, label: string, max: number) => (
    <Field
      control={form.control}
      name={name}
      label={label}
      className='flex-1 content-start'
      messageValues={{ max }}
      rules={{
        validate: (typed) => (Number.isSafeInteger(Number(typed)) && Number(typed) >= 0 && Number(typed) <= max) || 'length.range',
      }}
    >
      {(input) => <Input type='number' inputMode='numeric' autoComplete='off' {...input} />}
    </Field>
  );
  return (
    <>
      {format === 'audio' ? field('hours', t('length.hours'), MAX_HOURS) : null}
      {field('count', t(labels[format]), lengthMaximums[format])}
    </>
  );
}
