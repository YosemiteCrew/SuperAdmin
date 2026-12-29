import 'server-only';

import { memberJoinDate } from '@/app/lib/native';

export function formatOrganizationDate(iso?: string): string {
  const ms = iso ? Date.parse(iso) : Number.NaN;
  const date = memberJoinDate(Number.isNaN(ms));
  if ('fallback' in date) return date.fallback;
  return new Date(ms).toLocaleDateString(date.locale, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}
