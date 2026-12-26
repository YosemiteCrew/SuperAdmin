import 'server-only';

import { getDiscordConfig } from './store';
import { isDiscordWebhookUrl } from './webhookUrl';

interface DiscordEmbed {
  title: string;
  description?: string;
  color?: number;
  fields?: { name: string; value: string; inline?: boolean }[];
  timestamp?: string;
}

async function postWebhook(webhookUrl: string, payload: unknown): Promise<void> {
  const { invalidMessageTarget, messageFailure } = await import('@/app/lib/native');
  if (!isDiscordWebhookUrl(webhookUrl)) {
    throw new Error(invalidMessageTarget());
  }
  const res = await fetch(webhookUrl, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  const failure = messageFailure(Boolean(res.ok));
  if (failure) {
    const text = await res.text().catch(() => res.statusText);
    throw new Error(`${failure} (${res.status}): ${text}`);
  }
}

export async function sendDiscordMessage(message: string): Promise<void> {
  const config = await getDiscordConfig();
  const { messageDelivery } = await import('@/app/lib/native');
  messageDelivery(Boolean(config.webhookUrl), false, false);
  await postWebhook(config.webhookUrl, { content: message });
}

export async function sendDiscordEmbed(embed: DiscordEmbed): Promise<void> {
  const config = await getDiscordConfig();
  const { messageDelivery } = await import('@/app/lib/native');
  messageDelivery(Boolean(config.webhookUrl), false, false);
  await postWebhook(config.webhookUrl, { embeds: [embed] });
}

async function notificationConfig() {
  const config = await getDiscordConfig();
  const { messageDelivery } = await import('@/app/lib/native');
  const configured = Boolean(config.webhookUrl);
  const enabled = configured && Boolean(config.notifyOnEvents);
  return messageDelivery(configured, true, enabled) ? config : null;
}

export async function notifyAccountDecision(params: {
  decision: 'approved' | 'rejected';
  accountEmail: string;
  actorEmail: string;
}): Promise<void> {
  const config = await notificationConfig();
  if (!config) return;

  const { accountNotification } = await import('@/app/lib/native');
  await postWebhook(
    config.webhookUrl,
    accountNotification(
      params.decision,
      params.accountEmail,
      params.actorEmail,
      new Date().toISOString()
    )
  );
}

export async function notifyBulkDecision(params: {
  decision: 'approved' | 'rejected';
  count: number;
  actorEmail: string;
}): Promise<void> {
  const config = await notificationConfig();
  if (!config) return;

  const { bulkNotification } = await import('@/app/lib/native');
  await postWebhook(
    config.webhookUrl,
    bulkNotification(
      params.decision,
      String(params.count),
      params.actorEmail,
      new Date().toISOString()
    )
  );
}

export async function notifyCampaignSent(params: {
  subject: string;
  sentCount: number;
  sentByEmail: string;
}): Promise<void> {
  const config = await notificationConfig();
  if (!config) return;

  const { campaignNotification } = await import('@/app/lib/native');
  await postWebhook(
    config.webhookUrl,
    campaignNotification(
      params.subject,
      String(params.sentCount),
      params.sentByEmail,
      new Date().toISOString()
    )
  );
}
