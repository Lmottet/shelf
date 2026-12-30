import { useBlocker } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';

/**
 * Asks before the page is left, closed or reloaded while `unsaved` answers true. It is asked at the
 * moment of leaving, so that a page that has just saved can answer false before navigating. `warning`
 * says what is lost where that is not everything typed.
 */
export function UnsavedChangesGuard({ unsaved, warning }: Readonly<{ unsaved: () => boolean; warning?: string }>) {
  const { t } = useTranslation('unsavedChanges');
  const blocker = useBlocker({
    // A change of the search or hash alone leaves nothing behind.
    shouldBlockFn: ({ current, next }) => current.pathname !== next.pathname && unsaved(),
    enableBeforeUnload: unsaved,
    withResolver: true,
  });

  return (
    <ConfirmDialog
      isOpen={blocker.status === 'blocked'}
      title={t('title')}
      description={warning ?? t('warning')}
      cancel={t('stay')}
      confirm={t('leave')}
      onCancel={() => blocker.reset?.()}
      onConfirm={() => blocker.proceed?.()}
    />
  );
}
