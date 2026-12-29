import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoLogoDiscord, IoMailOutline } from 'react-icons/io5';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { getCampaignHistory } from '@/app/features/crm/campaigns/store';
import { getDiscordConfig } from '@/app/features/crm/discord/store';
import { serverEnv } from '@/app/config/env.server';
import { crmCampaigns, crmCampaignRow } from '@/app/lib/native';
import { formatAccountTime } from '@/app/lib/serverTime';

import { SyncContactsButton } from './SyncContactsButton';

export const metadata: Metadata = { title: 'CRM' };

export default async function CrmPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const [{ campaigns, limit }, discordConfig] = await Promise.all([
    getCampaignHistory(),
    getDiscordConfig(),
  ]);

  const mail = Boolean(serverEnv.plunkApiKey);
  const chat = Boolean(discordConfig.webhookUrl);
  const endpoint = serverEnv.plunkApiEndpoint;
  const channel = (chat && discordConfig.channelName) || undefined;

  return crmCampaigns(
    mail,
    chat,
    campaigns.length,
    String(limit),
    createElement,
    { Sync: SyncContactsButton, Link, Mail: IoMailOutline, Discord: IoLogoDiscord },
    {
      Endpoint: endpoint,
      Channel: channel,
      get rows() {
        return campaigns.map((campaign) =>
          crmCampaignRow(
            {
              subject: campaign.subject,
              audience: campaign.audience,
              sentCount: campaign.sentCount,
              failed: Number(campaign.failedCount),
              get failedCount() {
                return campaign.failedCount;
              },
              get when() {
                return formatAccountTime(campaign.sentAt);
              },
              get sentByEmail() {
                return campaign.sentByEmail;
              },
              get id() {
                return campaign.id;
              },
            },
            createElement
          )
        );
      },
    }
  );
}
