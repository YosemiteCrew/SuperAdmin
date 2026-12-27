'use server';

import { revalidatePath } from 'next/cache';

import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { getInstagramConfig, getTikTokConfig } from '@/app/features/social/config';
import {
  clearConnection,
  clearInstagramConnection,
  readConnection,
  readInstagramConnection,
} from '@/app/features/social/store';
import { socialDisconnectFinish, socialDisconnectStart } from '@/app/lib/native';

export interface DisconnectResult {
  ok: boolean;
  message: string;
}

/** The per-network pieces of an otherwise identical disconnect. */
interface DisconnectSpec<TConfig> {
  network: 'tiktok' | 'instagram';
  loadConfig: () => TConfig | null;
  /** Read before clearing, so the audit entry can name what was disconnected. */
  read: (config: TConfig) => Promise<{ id: string; handle: string } | null>;
  clear: () => Promise<boolean>;
}

async function disconnect<TConfig>(
  userId: string,
  spec: DisconnectSpec<TConfig>
): Promise<DisconnectResult> {
  const config = spec.loadConfig();
  const refusal = socialDisconnectStart(spec.network, Boolean(config));
  if (refusal) return refusal;

  const removal = {
    account: await spec.read(config!),
    cleared: Boolean(await spec.clear()),
  };
  const plan = socialDisconnectFinish(spec.network, removal.cleared, userId, removal.account);
  if (plan.event) await recordAuditEvent(plan.event);
  revalidatePath(plan.path);
  return plan.result;
}

/**
 * Forgets the stored TikTok credentials. TikTok has no token-revocation endpoint
 * on this app's scopes, so this drops our copy - the grant itself is withdrawn by
 * the account owner in TikTok's own settings. The same is true of Instagram.
 */
export async function disconnectTikTokAction(): Promise<DisconnectResult> {
  const { userId } = await requireSuperAdmin();
  return disconnect(userId, {
    network: 'tiktok',
    loadConfig: getTikTokConfig,
    read: async (config) => {
      const connection = await readConnection(config);
      return connection && { id: connection.openId, handle: connection.displayName };
    },
    clear: clearConnection,
  });
}

export async function disconnectInstagramAction(): Promise<DisconnectResult> {
  const { userId } = await requireSuperAdmin();
  return disconnect(userId, {
    network: 'instagram',
    loadConfig: getInstagramConfig,
    read: async (config) => {
      const connection = await readInstagramConnection(config);
      return connection && { id: connection.userId, handle: connection.username };
    },
    clear: clearInstagramConnection,
  });
}
