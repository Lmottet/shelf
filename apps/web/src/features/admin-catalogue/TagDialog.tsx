import { useEffect, useId, type ReactNode } from 'react';

import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { ApiError, errorMessageKey, LIMITS } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';

import { ColorChoice } from './ColorChoice';
import { tagColors } from './tag-colors';

export interface TagValues {
  name: string;
  color: string;
  is_spoiler: boolean;
  is_mood: boolean;
}

/** What a Tag starts as. */
export const newTag = (name = ''): TagValues => ({ name, color: tagColors[0].value, is_spoiler: false, is_mood: false });

interface TagFormProps {
  initial: TagValues;
  /** What the button says: saving, or accepting a Suggestion. */
  submit: string;
  /** Said under the name when another Tag has it. */
  taken: string;
  isPending: boolean;
  error: Error | null;
  /** `changed` holds only what differs from `initial`. */
  onSubmit: (values: TagValues, changed: Partial<TagValues>) => void;
}

function changes(initial: TagValues, values: TagValues): Partial<TagValues> {
  return Object.fromEntries(Object.entries(values).filter(([key, value]) => initial[key as keyof TagValues] !== value));
}

/** Mounted only while the dialog is open, so that each opening starts afresh. */
export function TagForm({ initial, submit, taken, isPending, error, onSubmit }: Readonly<TagFormProps>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const id = useId();
  const form = useForm<TagValues>({ defaultValues: initial });
  const [color, isSpoiler, isMood] = useWatch({ control: form.control, name: ['color', 'is_spoiler', 'is_mood'] });
  const isTaken = error instanceof ApiError && error.code === 'conflict';
  const { setError } = form;
  const { isDirty } = useFormState({ control: form.control });

  useEffect(() => {
    if (isTaken) setError('name', { message: taken }, { shouldFocus: true });
  }, [error, isTaken, setError, taken]);

  const save = form.handleSubmit((values) => {
    const next = { ...values, name: values.name.trim() };
    onSubmit(next, changes(initial, next));
  });

  const toggle = (field: 'is_spoiler' | 'is_mood', isOn: boolean) => {
    const label = field === 'is_spoiler' ? 'tag.spoiler' : 'tag.mood';
    return (
      <div className='flex items-start gap-3'>
        <Switch
          id={`${id}-${field}`}
          aria-describedby={`${id}-${field}-hint`}
          className='mt-0.5'
          checked={isOn}
          onCheckedChange={(checked) => {
            form.setValue(field, checked, { shouldDirty: true });
          }}
        />
        <div className='flex flex-col gap-1'>
          <Label htmlFor={`${id}-${field}`}>{t(label)}</Label>
          <p id={`${id}-${field}-hint`} className='text-sm text-muted-foreground'>
            {t(`${label}Hint`)}
          </p>
        </div>
      </div>
    );
  };

  return (
    <FieldMessagesContext value='adminCatalogue'>
      <UnsavedChangesGuard unsaved={() => isDirty} />
      <Form {...form}>
        <form noValidate className='flex flex-col gap-5' onSubmit={(event) => void save(event)}>
          <Field control={form.control} name='name' label={t('name')} rules={{ validate: (typed) => typed.trim() !== '' || 'nameRequired' }}>
            {(input) => <Input autoComplete='off' maxLength={LIMITS.tagName} isTouchSized {...input} />}
          </Field>
          <ColorChoice
            value={color}
            onChange={(next) => {
              form.setValue('color', next, { shouldDirty: true });
            }}
          />
          {toggle('is_spoiler', isSpoiler)}
          {toggle('is_mood', isMood)}
          {error && !isTaken ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
          <DialogFooter>
            <DialogClose asChild>
              <Button type='button' variant='outline' isTouchSized disabled={isPending}>
                {t('cancel')}
              </Button>
            </DialogClose>
            <Button type='submit' isTouchSized disabled={isPending}>
              {submit}
            </Button>
          </DialogFooter>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

interface TagDialogProps {
  isOpen: boolean;
  title: string;
  onClose: () => void;
  /** Puts the focus back where the dialog was opened from. */
  returnFocus: () => void;
  children: ReactNode;
}

/** The one dialog a Tag is added, edited and accepted in; `children` is its `TagForm`. */
export function TagDialog({ isOpen, title, onClose, returnFocus, children }: Readonly<TagDialogProps>) {
  const { t } = useTranslation('adminCatalogue');
  return (
    <Dialog
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        className='max-h-[calc(100dvh-2rem)] overflow-y-auto'
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocus();
        }}
      >
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className='sr-only'>{t('tag.description')}</DialogDescription>
        </DialogHeader>
        {children}
      </DialogContent>
    </Dialog>
  );
}
