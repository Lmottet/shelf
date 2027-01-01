import { useId, useState, type ReactNode, type SyntheticEvent } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey, isWithin, LIMITS } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

interface Props {
  trigger: ReactNode;
  title: string;
  submit: string;
  name?: string;
  isBusy: boolean;
  error: Error | null;
  /** Resolves once saved; the dialog then closes. */
  onSave: (name: string) => Promise<unknown>;
}

function NameForm({ title, submit, name = '', isBusy, error, onSave, onSaved }: Readonly<Omit<Props, 'trigger'> & { onSaved: () => void }>) {
  const { t } = useTranslation(['meetings', 'errors']);
  const [typed, setTyped] = useState(name);
  const id = useId();
  const trimmed = typed.trim();
  const isValid = trimmed !== '' && isWithin(trimmed, LIMITS.bookClubName);
  const send = async (event: SyntheticEvent) => {
    event.preventDefault();
    if (!isValid || isBusy) return;
    try {
      await onSave(trimmed);
      onSaved();
    } catch {
      // Shown under the field.
    }
  };
  return (
    <form className='flex flex-col gap-4' onSubmit={(event) => void send(event)}>
      <DialogHeader>
        <DialogTitle>{title}</DialogTitle>
      </DialogHeader>
      <div className='flex flex-col gap-2'>
        <Label htmlFor={id}>{t('club.name')}</Label>
        <Input
          id={id}
          value={typed}
          autoComplete='off'

          onChange={(event) => {
            setTyped(event.target.value);
          }}
        />
        {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      </div>
      <DialogFooter>
        <DialogClose asChild>
          <Button type='button' variant='outline'>
            {t('cancel')}
          </Button>
        </DialogClose>
        <Button type='submit' disabled={!isValid || isBusy}>
          {submit}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Names a Book club: a new one, or one being renamed. */
export function ClubNameDialog({ trigger, ...form }: Readonly<Props>) {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <Dialog open={isOpen} onOpenChange={setIsOpen}>
      <DialogTrigger asChild>{trigger}</DialogTrigger>
      <DialogContent aria-describedby={undefined}>
        <NameForm
          {...form}
          onSaved={() => {
            setIsOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
