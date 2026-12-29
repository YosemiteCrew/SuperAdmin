'use server';

import { revalidatePath } from 'next/cache';

import { requireSuperAdmin } from '@/app/config/backend';
import { sendDiscordMessage } from '@/app/features/crm/discord/dispatcher';
import { saveDiscordConfig } from '@/app/features/crm/discord/store';
import { isDiscordWebhookUrl } from '@/app/features/crm/discord/webhookUrl';

export interface DiscordActionResult {
  error?: string;
  success?: boolean;
}

export async function saveDiscordConfigAction(formData: FormData): Promise<DiscordActionResult> {
  await requireSuperAdmin();

  const webhookUrl = formData.get('webhookUrl');
  const channelName = formData.get('channelName');
  const notifyOnEvents = formData.get('notifyOnEvents') === 'on';

  const normalizedWebhookUrl = typeof webhookUrl === 'string' ? webhookUrl.trim() : '';
  const empty = normalizedWebhookUrl.length === 0;
  const valid = !empty && isDiscordWebhookUrl(normalizedWebhookUrl);
  const { messageSettings } = await import('@/app/lib/native');
  const plan = messageSettings(empty, valid, notifyOnEvents);
  if ('error' in plan) return plan;

  await saveDiscordConfig({
    webhookUrl: normalizedWebhookUrl,
    channelName: typeof channelName === 'string' ? channelName.trim() : '',
    notifyOnEvents: plan.notifyOnEvents,
  });

  revalidatePath(plan.revalidate);
  return { success: true };
}

export async function testDiscordWebhookAction(formData: FormData): Promise<DiscordActionResult> {
  await requireSuperAdmin();

  const webhookUrl = formData.get('webhookUrl');
  const valid = typeof webhookUrl === 'string' && isDiscordWebhookUrl(webhookUrl.trim());
  const { messageTest } = await import('@/app/lib/native');
  const plan = messageTest(valid);
  if ('error' in plan) return plan;

  try {
    await sendDiscordMessage('Test message from Yosemite Crew SuperAdmin.');
    return { success: true };
  } catch (err) {
    return { error: err instanceof Error ? err.message : plan.fallback };
  }
}

export async function broadcastDiscordAction(formData: FormData): Promise<DiscordActionResult> {
  await requireSuperAdmin();

  const message = formData.get('message');
  const text = typeof message === 'string' ? message : '';
  const units = text.trim().length;
  const { messageBroadcast } = await import('@/app/lib/native');
  const plan = messageBroadcast(units);
  if ('error' in plan) return plan;

  try {
    await sendDiscordMessage(text.trim());
    return { success: true };
  } catch (err) {
    return { error: err instanceof Error ? err.message : plan.fallback };
  }
}
