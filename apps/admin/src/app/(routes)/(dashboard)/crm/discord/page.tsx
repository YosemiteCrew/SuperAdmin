import type { Metadata } from 'next';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { campaignView } from '@/app/features/crm/campaignView';
import { getDiscordConfig } from '@/app/features/crm/discord/store';
import { discordScreen } from '@/app/lib/native';

import { DiscordSettings } from './DiscordSettings';

export const metadata: Metadata = { title: 'Discord integration' };

export default async function DiscordPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const config = await getDiscordConfig();

  return campaignView(discordScreen, () => <DiscordSettings config={config} />);
}
