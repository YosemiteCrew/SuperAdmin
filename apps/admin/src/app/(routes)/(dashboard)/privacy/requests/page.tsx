import type { Metadata } from 'next';
import { createElement } from 'react';

import { requireSuperAdmin } from '@/app/config/backend';
import { getContactRequestEmail } from '@/app/features/contact/store';
import { parseDataRequestLink } from '@/app/features/dataRequests/prefill';
import { getDataRequestStats, listDataRequests } from '@/app/features/dataRequests/store';
import {
  privacyContact,
  privacyPrefill,
  privacyRegisterReads,
  privacyRegister,
} from '@/app/lib/native';
import { RequestsTable } from './RequestsTable';

export const metadata: Metadata = {
  title: 'Data Requests',
};

// searchParams is typed the way Next hands it over: a repeated query param
// arrives as an array, so neither value can be trusted to be a string.
export default async function PrivacyRequestsPage({
  searchParams,
}: Readonly<{
  searchParams: Promise<{ fromContact?: string | string[]; type?: string | string[] }>;
}>) {
  await requireSuperAdmin('page');

  // The link carries the contact request's id; the address is read here, on the
  // server, so it never appears in the URL, the history or an access log.
  const link = parseDataRequestLink(await searchParams);
  const lookup = privacyContact(link, getContactRequestEmail);
  const prefill = privacyPrefill(lookup ? await lookup : undefined, link.type);

  // Fix a single "now" so the deadline badges and the overdue count are
  // computed against the same instant (no SSR/client hydration drift).
  const now = new Date();
  const [requests, stats] = await Promise.all(
    privacyRegisterReads(now, listDataRequests, getDataRequestStats)
  );

  return privacyRegister(
    stats,
    () => <RequestsTable requests={requests} nowMs={now.getTime()} prefill={prefill} />,
    createElement
  );
}
