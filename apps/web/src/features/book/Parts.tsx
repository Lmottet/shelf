import { useId, useRef, useState, type ReactNode } from 'react';

import { Ellipsis, Pencil, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { cn } from '@/utils/cn';

export const field = 'h-9 max-sm:h-11';
export const touch = 'max-sm:h-11';
export const textLink = 'rounded-sm font-medium text-primary underline underline-offset-4 focus-ring';

/** A section with something in it takes a row of its own, under a rule. */
export const filled = 'basis-full border-t pt-4';
/** An empty one is only the button that fills it: they share a last row. */
export const bare = `relative -left-2.5 order-2 ${touch}`;

/** One part of the page under its own heading, with what can be added to it beside the heading. */
export function Section({
  title,
  action,
  children,
  level = 3,
  className,
  isTitleHidden = false,
}: Readonly<{ title: string; action?: ReactNode; children?: ReactNode; level?: 2 | 3; className?: string; isTitleHidden?: boolean }>) {
  const id = useId();
  const Heading = level === 2 ? 'h2' : 'h3';
  return (
    <section aria-labelledby={id} className={cn('flex flex-col gap-3', className)}>
      <div className={cn('flex flex-wrap items-center justify-between gap-x-4 gap-y-1', isTitleHidden && 'sr-only')}>
        <Heading id={id} className={cn('wrap-anywhere', level === 2 ? 'font-serif text-2xl font-semibold tracking-tight' : 'font-semibold')}>
          {title}
        </Heading>
        {action}
      </div>
      {children}
    </section>
  );
}

/** Why a save was refused, where the action was. */
export function Failure({ error }: Readonly<{ error: Error | null }>) {
  const { t } = useTranslation(['book', 'errors']);
  return error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null;
}

/**
 * What can be done with one row of a list, behind one button: correct it, or delete it, which asks
 * first and names what is lost for good.
 */
export function RowMenu({
  name,
  title,
  description,
  isBusy,
  onCorrect,
  onDelete,
  opener,
}: Readonly<{
  /** Which row, for who cannot see that the button stands beside it. */
  name: string;
  title: string;
  description: string;
  isBusy: boolean;
  /** Absent where the row cannot be corrected. */
  onCorrect?: () => void;
  onDelete: () => void;
  /** Gives the button the focus back once the form it opened is gone. */
  opener?: (node: HTMLElement | null) => void;
}>) {
  const { t } = useTranslation('book');
  const [isAsking, setIsAsking] = useState(false);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  return (
    <>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button
            ref={(node) => {
              triggerRef.current = node;
              opener?.(node);
            }}
            variant='ghost'
            size='icon-sm'
            className='-mr-2 shrink-0'
            isTouchSized
            aria-label={t('actionsOn', { reading: name })}
          >
            <Ellipsis aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align='end'>
          {onCorrect ? (
            <DropdownMenuItem onSelect={onCorrect}>
              <Pencil aria-hidden />
              {t('correct')}
            </DropdownMenuItem>
          ) : null}
          <DropdownMenuItem
            variant='destructive'
            disabled={isBusy}
            onSelect={() => {
              setIsAsking(true);
            }}
          >
            <Trash2 aria-hidden />
            {t('delete')}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <ConfirmDialog
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={title}
        description={description}
        cancel={t('cancel')}
        confirm={t('delete')}
        onConfirm={onDelete}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          triggerRef.current?.focus();
        }}
      />
    </>
  );
}

/** Where a row of labelled fields starts them all at the top, what has no label starts level with their controls. */
export const unlabelled = 'sm:pt-5';

/** Save and Cancel, at the foot of a form. */
export function FormButtons({ isBusy, onCancel, className }: Readonly<{ isBusy: boolean; onCancel?: () => void; className?: string }>) {
  const { t } = useTranslation('book');
  return (
    <div className={cn('flex gap-1', className)}>
      <Button type='submit' variant='outline' className={field} disabled={isBusy}>
        {t('save')}
      </Button>
      {onCancel ? (
        <Button type='button' variant='ghost' className={field} disabled={isBusy} onClick={onCancel}>
          {t('cancel')}
        </Button>
      ) : null}
    </div>
  );
}

/**
 * What is open of a list: one entry being corrected, a new one, or nothing. The button that opened it
 * is gone while its form is open: it takes focus back, through `opener`, when it is there again.
 */
export function useEditing() {
  const [editing, setEditing] = useState<string | null>(null);
  const backRef = useRef<string | null>(null);
  return {
    editing,
    open: (key: string) => {
      backRef.current = key;
      setEditing(key);
    },
    close: () => {
      setEditing(null);
    },
    opener: (key: string) => (node: HTMLElement | null) => {
      if (!node || editing !== null || backRef.current !== key) return;
      backRef.current = null;
      node.focus();
    },
  };
}
