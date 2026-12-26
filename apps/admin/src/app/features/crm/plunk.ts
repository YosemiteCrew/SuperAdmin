import 'server-only';

import { serverEnv } from '@/app/config/env.server';
import {
  campaignTally,
  campaignWorkers,
  nextCampaignItem,
  recordCampaignResult,
  startCampaign,
} from '@/app/lib/native';

interface PlunkContact {
  email: string;
  subscribed: boolean;
  data?: Record<string, string>;
}

interface PlunkSendPayload {
  to: string;
  subject: string;
  body: string;
  from?: string;
  name?: string;
}

interface PlunkResponse {
  success: boolean;
  [key: string]: unknown;
}

export function isPlunkConfigured(): boolean {
  return Boolean(serverEnv.plunkApiKey);
}

async function plunkFetch(path: string, body: unknown): Promise<PlunkResponse> {
  const { plunkApiKey, plunkApiEndpoint } = serverEnv;
  if (!plunkApiKey) throw new Error('PLUNK_API_KEY is not configured.');

  const res = await fetch(`${plunkApiEndpoint}/v1${path}`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${plunkApiKey}`,
    },
    body: JSON.stringify(body),
  });

  if (!res.ok) {
    const text = await res.text().catch(() => res.statusText);
    throw new Error(`Plunk ${path} failed (${res.status}): ${text}`);
  }

  return res.json() as Promise<PlunkResponse>;
}

export async function trackContact(contact: PlunkContact): Promise<void> {
  await plunkFetch('/track', {
    event: 'contact.sync',
    email: contact.email,
    subscribed: contact.subscribed,
    data: contact.data ?? {},
  });
}

export async function sendTransactional(payload: PlunkSendPayload): Promise<void> {
  await plunkFetch('/send', {
    to: payload.to,
    subject: payload.subject,
    body: payload.body,
    from: payload.from ?? 'team@yosemitecrew.com',
    name: payload.name ?? 'Yosemite Crew',
  });
}

/**
 * Runs `task` over `items` with bounded concurrency, tallying outcomes. A failure
 * is counted, never thrown: one bad address must not abandon the rest of the
 * send, and the caller reports the tally.
 */
async function tallyBounded<T>(
  items: T[],
  task: (item: T) => Promise<unknown>
): Promise<{ ok: number; failed: number }> {
  const run = startCampaign();
  const read = (index: number) => ({ item: items[index] });

  async function worker(): Promise<void> {
    for (;;) {
      const next = nextCampaignItem(run, Number(items.length), read);
      if (!next) return;
      try {
        await task(next.item);
      } catch {
        recordCampaignResult(run, false);
        continue;
      }
      recordCampaignResult(run, true);
    }
  }

  const workers = campaignWorkers(+items.length);
  await Promise.all(Array.from({ length: workers }, () => worker()));
  return campaignTally(run);
}

/**
 * Creates or updates Plunk contacts for the given emails. Contacts default to
 * unsubscribed: this panel has no marketing-consent source, so opt-in status
 * must come from the customer's own action (e.g. Plunk double opt-in) and must
 * never be manufactured by a bulk sync. A caller that genuinely has consent
 * passes it explicitly.
 */
export async function syncContacts(
  emails: string[],
  opts?: { subscribed?: boolean }
): Promise<{ synced: number; failed: number }> {
  const subscribed = opts?.subscribed ?? false;
  const { ok, failed } = await tallyBounded(emails, (email) => trackContact({ email, subscribed }));
  return { synced: ok, failed };
}

export async function broadcastCampaign(payload: {
  emails: string[];
  subject: string;
  body: string;
}): Promise<{ sent: number; failed: number }> {
  const { ok, failed } = await tallyBounded(payload.emails, (email) =>
    sendTransactional({
      to: email,
      subject: payload.subject,
      body: payload.body,
    })
  );
  return { sent: ok, failed };
}
