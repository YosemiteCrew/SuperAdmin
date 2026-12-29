import 'server-only';

import { webhookAllowed, type WebhookSegment } from '@/app/lib/native';

const PREFIX = '/api/webhooks/';

function classifyHost(host: string) {
  if (host === 'discord.com') return 'discord';
  return host === 'discordapp.com' ? 'legacy' : 'other';
}

function classify(path: string, start: number, end: number): WebhookSegment {
  if (start >= end) return 'empty';
  let kind: WebhookSegment = 'decimal';
  for (let i = start; i < end; i++) {
    const c = path.charAt(i);
    if (c >= '0' && c <= '9') continue;
    if (!/[A-Za-z_-]/.test(c)) return 'other';
    kind = 'word';
  }
  return kind;
}

/** Accept only Discord's HTTPS webhook endpoint shape, without URL side channels. */
export function isDiscordWebhookUrl(value: string): boolean {
  try {
    const url = new URL(value);
    const host = url.hostname;
    const path = url.pathname;
    const split = path.indexOf('/', PREFIX.length);
    return (
      webhookAllowed({
        https: url.protocol === 'https:',
        host: classifyHost(host),
        hasPort: url.port !== '',
        hasUserinfo: url.username !== '' || url.password !== '',
        hasQuery: url.search !== '',
        hasFragment: url.hash !== '',
        prefix: path.startsWith(PREFIX),
        first: classify(path, PREFIX.length, split),
        second: split < 0 ? 'empty' : classify(path, split + 1, path.length),
      }) === true
    );
  } catch {
    return false;
  }
}
