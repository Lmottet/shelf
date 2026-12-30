import type { ComponentProps, ReactNode } from 'react';

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog';

interface ConfirmDialogProps {
  /** Opens the dialog. Without one, `isOpen` does. */
  trigger?: ReactNode;
  isOpen?: boolean;
  onOpenChange?: (isOpen: boolean) => void;
  title: ReactNode;
  /** What would be lost. */
  description: ReactNode;
  cancel: ReactNode;
  confirm: ReactNode;
  /** Where confirming loses nothing: the button is not the destructive one. */
  isHarmless?: boolean;
  onCancel?: () => void;
  onConfirm: () => void;
  onCloseAutoFocus?: ComponentProps<typeof AlertDialogContent>['onCloseAutoFocus'];
}

/** Asks before something typed or recorded is lost for good, or before two things are done at once. */
export function ConfirmDialog({
  trigger,
  isOpen,
  onOpenChange,
  title,
  description,
  cancel,
  confirm,
  isHarmless = false,
  onCancel,
  onConfirm,
  onCloseAutoFocus,
}: Readonly<ConfirmDialogProps>) {
  return (
    <AlertDialog open={isOpen} onOpenChange={onOpenChange}>
      {trigger ? <AlertDialogTrigger asChild>{trigger}</AlertDialogTrigger> : null}
      <AlertDialogContent className='max-h-[calc(100dvh-2rem)] overflow-y-auto' onCloseAutoFocus={onCloseAutoFocus}>
        <AlertDialogHeader>
          <AlertDialogTitle className='wrap-break-word'>{title}</AlertDialogTitle>
          <AlertDialogDescription>{description}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel className='max-sm:h-11' onClick={onCancel}>
            {cancel}
          </AlertDialogCancel>
          <AlertDialogAction variant={isHarmless ? 'default' : 'destructive'} className='max-sm:h-11' onClick={onConfirm}>
            {confirm}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
