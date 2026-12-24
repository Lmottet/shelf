import { useId } from 'react';

import { useQuery } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { listGuildChannels, type Guild } from '@shelf/contract';
import { guildChannelsQueryOptions } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { unwrap } from '@/lib/api';

interface ChannelPickerProps {
  guild: Guild;
  disabled: boolean;
  onPick: (channelId: string | null) => void;
}

/** The channel for timed posts, among those Discord says the bot can post in right now. */
export function ChannelPicker({ guild, disabled, onPick }: Readonly<ChannelPickerProps>) {
  const { t } = useTranslation('discord');
  const id = useId();
  const channels = useQuery(guildChannelsQueryOptions(guild.id, (signal) => unwrap(listGuildChannels(guild.id, { signal }))));

  if (channels.isError) return <ErrorAlert>{t('channelsError')}</ErrorAlert>;

  const saved = guild.post_channel_id ?? '';
  const isListed = channels.data?.some((channel) => channel.discord_id === saved) ?? false;
  // Saved, but not offered: still shown, as what it is.
  const isMissing = saved !== '' && !isListed;

  return (
    <div className='flex flex-col gap-1.5'>
      <Label htmlFor={id}>{t('channel')}</Label>
      <NativeSelect
        id={id}
        value={saved}
        disabled={disabled || channels.isPending}
        onChange={(event) => {
          onPick(event.target.value || null);
        }}
      >
        <NativeSelectOption value=''>{t('noChannel')}</NativeSelectOption>
        {isMissing ? (
          <NativeSelectOption value={saved} disabled>
            {channels.isPending ? t('loading') : t('unavailableChannel')}
          </NativeSelectOption>
        ) : null}
        {channels.data?.map((channel) => (
          <NativeSelectOption key={channel.discord_id} value={channel.discord_id}>
            #{channel.name}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      {isMissing && channels.isSuccess ? <p className='text-destructive text-sm'>{t('unavailableChannelHint')}</p> : null}
    </div>
  );
}
