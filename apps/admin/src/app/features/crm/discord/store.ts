import 'server-only';

import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import type { JSONObject } from 'supertokens-node/types';

const STORE_ID = 'superadmin:crm-discord';
const KEY = 'config';

export interface DiscordConfig {
  webhookUrl: string;
  channelName: string;
  notifyOnEvents: boolean;
}

export async function getDiscordConfig(): Promise<DiscordConfig> {
  const { metadata } = await UserMetadataNode.getUserMetadata(STORE_ID);
  const raw = metadata[KEY];
  const record = typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : null;
  const stringTarget = typeof record?.webhookUrl === 'string';
  const booleanEvents = stringTarget && typeof record?.notifyOnEvents === 'boolean';
  const { messageDefaults } = await import('@/app/lib/native');
  return messageDefaults(stringTarget, booleanEvents) ?? (raw as unknown as DiscordConfig);
}

export async function saveDiscordConfig(config: DiscordConfig): Promise<void> {
  await UserMetadataNode.updateUserMetadata(STORE_ID, {
    [KEY]: config,
  } as unknown as JSONObject);
}
