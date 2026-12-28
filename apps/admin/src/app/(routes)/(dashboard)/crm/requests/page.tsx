import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { linkEmailsToAccounts } from '@/app/features/contact/link';
import {
  CONTACT_REQUEST_STATUS_LABELS,
  describeContactRequestStatus,
} from '@/app/features/contact/labels';
import {
  countRequestsByStatus,
  listContactRequests,
  normalizeCursor,
  REQUEST_STATUSES,
  type ContactRequestView,
} from '@/app/features/contact/store';
import { crmInbox, crmInitials, crmQueue, crmSubmission } from '@/app/lib/native';

import { DataRequestFlag } from './DataRequestFlag';
import { StatusControl } from './StatusControl';

export const metadata: Metadata = { title: 'Contact requests' };

function initialsFor(name: string | null | undefined, email: string): string {
  const source = name?.trim() || (email.split('@')[0] ?? '');
  const positions = crmInitials(source.replace(/[^\s._-]/g, 'x'));
  return (
    positions
      .map((index) => source[index])
      .join('')
      .toUpperCase() || '—'
  );
}

function formatDate(ms: number): string {
  return new Date(ms).toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: 'UTC',
  });
}

function consentDate(request: ContactRequestView) {
  if (!request.newsletterConsent) return undefined;
  return request.consentAt ? ` (${formatDate(request.consentAt.getTime())})` : '';
}

function accountDestination(account: { userId: string } | undefined) {
  const id = account ? `${account.userId}` : '';
  return (prefix: string) => prefix + id;
}

function RequestCard({
  request: r,
  account,
}: Readonly<{
  request: ContactRequestView;
  account: { userId: string; signedUpAt: number } | undefined;
}>) {
  const id = r.id;
  return crmSubmission(createElement, Link, {
    points: [...id].map((char) => char.codePointAt(0)!),
    initials: initialsFor(r.name, r.email),
    name: r.name ?? r.email,
    address: [r.email, r.company ? ` · ${r.company}` : '', r.phone ? ` · ${r.phone}` : ''],
    status: r.status,
    label: describeContactRequestStatus(r.status),
    // A changed status remounts the selector with the saved value.
    control: <StatusControl key={`${r.id}:${r.status}`} requestId={r.id} status={r.status} />,
    subject: r.subject ? r.subject : undefined,
    message: r.message,
    flag: (
      <DataRequestFlag contactId={r.id} email={r.email} subject={r.subject} message={r.message} />
    ),
    stamp: new Date(r.createdAt).toISOString(),
    date: formatDate(r.createdAt.getTime()),
    consent: consentDate(r),
    destination: accountDestination(account),
    signup: account ? formatDate(account.signedUpAt) : undefined,
  });
}

// searchParams is typed the way Next actually hands it over: a repeated query
// param arrives as an array, so neither value can be trusted to be a string.
export default async function ContactRequestsPage({
  searchParams,
}: Readonly<{
  searchParams: Promise<{ status?: string | string[]; cursor?: string | string[] }>;
}>) {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const { status, cursor } = await searchParams;
  const queue = crmQueue(REQUEST_STATUSES, status);

  const [{ requests, nextCursor }, counts] = await Promise.all([
    listContactRequests({
      status: queue.status ?? undefined,
      cursor: normalizeCursor(cursor),
    }),
    countRequestsByStatus(),
  ]);

  const accounts = await linkEmailsToAccounts(requests.map((r) => r.email));

  const tabs = queue.tabs.map((tab) => ({
    ...tab,
    label: tab.key === 'all' ? 'All' : CONTACT_REQUEST_STATUS_LABELS[tab.key],
    count: tab.key === 'all' ? undefined : counts[tab.key] || undefined,
  }));
  return crmInbox(createElement, Link, {
    tabs,
    size: requests.length,
    more: Boolean(nextCursor),
    get rows() {
      return requests.map((r) => (
        <RequestCard key={r.id} request={r} account={accounts.get(r.email.toLowerCase())} />
      ));
    },
    destination: () => `${queue.nextPrefix}${nextCursor}`,
  });
}
