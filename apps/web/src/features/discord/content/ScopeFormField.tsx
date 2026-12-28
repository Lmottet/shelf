import { useController } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { useGuilds } from '@/domain/guild/queries';

import { sentScope, type Scope } from './scope';
import { ScopeField } from './ScopeField';

/** The `scope` of the form around it, which refuses one that would show nowhere. */
export function ScopeFormField({ allowAll }: Readonly<{ allowAll?: boolean }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  const { field, fieldState } = useController<{ scope: Scope }, 'scope'>({
    name: 'scope',
    rules: {
      validate: (scope) => {
        const sent = sentScope(scope, guilds.data);
        return sent.all_guilds || sent.guild_ids.length > 0 || 'content.scopeRequired';
      },
    },
  });
  return (
    <ScopeField
      {...(allowAll === undefined ? {} : { allowAll })}
      value={field.value}
      onChange={field.onChange}
      error={fieldState.error ? t('content.scopeRequired') : undefined}
    />
  );
}
