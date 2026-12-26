import type { Metadata } from 'next';
import Link from 'next/link';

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
  type RequestStatus,
} from '@/app/features/contact/store';
import { crmCard, crmEmpty, crmInitials, crmQueue } from '@/app/lib/native';

import { DataRequestFlag } from './DataRequestFlag';
import { StatusControl } from './StatusControl';

export const metadata: Metadata = { title: 'Contact requests' };

const STATUS_STYLE: Record<RequestStatus, string> = {
  new: 'border-[color:var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]',
  in_progress:
    'border-[color:var(--blue-soft)] bg-[var(--blue-soft)] text-[color:var(--blue-text)]',
  closed: 'border-[color:var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]',
  spam: 'border-[color:var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]',
};

const CARD =
  'rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';

/** Same rotation the users list uses, so a person keeps one colour identity
 *  across the panel. The design draws request avatars from this palette. */
const AVATAR_PALETTE = [
  'bg-[var(--avatar-violet-bg)] text-[color:var(--avatar-violet-ink)]',
  'bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]',
  'bg-[var(--avatar-amber-bg)] text-[color:var(--avatar-amber-ink)]',
];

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

/** A single submission. Extracted from the page body so the list stays a plain
 *  map and the page keeps its cognitive complexity within the Sonar limit. */
function RequestCard({
  request: r,
  account,
}: Readonly<{
  request: Awaited<ReturnType<typeof listContactRequests>>['requests'][number];
  account: { userId: string; signedUpAt: number } | undefined;
}>) {
  const id = r.id;
  const card = crmCard(
    [...id].map((char) => char.codePointAt(0)!),
    AVATAR_PALETTE.length
  );
  return (
    <article className={`${CARD} flex flex-col gap-2 px-5 pb-[14px] pt-4`}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex min-w-0 items-center gap-[11px]">
          <span
            aria-hidden
            className={`flex h-[34px] w-[34px] flex-none items-center justify-center rounded-full text-[11.5px] font-bold ${AVATAR_PALETTE[card.color]}`}
          >
            {initialsFor(r.name, r.email)}
          </span>
          <div className="flex min-w-0 flex-col">
            <p className="truncate text-[13.5px] font-bold text-[color:var(--ink)]">
              {r.name ?? r.email}
            </p>
            <p className="truncate text-[12px] text-[color:var(--ink-faint)]">
              {r.email}
              {r.company ? ` · ${r.company}` : ''}
              {/* Added to the intake after this card was designed; a lead's phone
                  number is on the row in `main` and must not disappear here. */}
              {r.phone ? ` · ${r.phone}` : ''}
            </p>
          </div>
        </div>
        <div className="flex flex-none items-center gap-[10px]">
          <span
            className={`inline-flex rounded-full border px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] ${STATUS_STYLE[r.status]}`}
          >
            {describeContactRequestStatus(r.status)}
          </span>
          {/* Keyed on status so a rejected stale write, or another admin's
              change landing via revalidatePath, remounts the control: its
              local selection and any leftover error both reset to the real
              row instead of a stale useState(status) closure. */}
          <StatusControl key={`${r.id}:${r.status}`} requestId={r.id} status={r.status} />
        </div>
      </div>

      <div className="flex flex-col gap-0.5">
        {r.subject ? (
          <p className="text-[13px] font-bold text-[color:var(--ink)]">{r.subject}</p>
        ) : null}
        <p className="whitespace-pre-wrap text-[13px] leading-[1.55] text-[color:var(--ink-muted)]">
          {r.message}
        </p>
      </div>

      {/* Reads the wording, not the dropdown the sender happened to pick. It
          renders nothing at all unless a phrase matched. */}
      <DataRequestFlag contactId={r.id} email={r.email} subject={r.subject} message={r.message} />

      <div className="flex flex-wrap items-center gap-x-4 gap-y-[6px] border-t border-[var(--hairline)] pt-[9px] text-[11.5px] text-[color:var(--ink-faint)]">
        <time dateTime={new Date(r.createdAt).toISOString()}>
          {formatDate(r.createdAt.getTime())}
        </time>
        {/* Green marks a real opt-in; a missing consent stays faint. */}
        {r.newsletterConsent ? (
          <span className="font-semibold text-[color:var(--success-text)]">
            {card.subscribed}
            {r.consentAt ? ` (${formatDate(r.consentAt.getTime())})` : ''}
          </span>
        ) : (
          <span className="font-semibold">{card.unsubscribed}</span>
        )}
        {account ? (
          <Link
            href={`${card.accountPrefix}${account.userId}`}
            className="font-semibold text-[color:var(--blue-text)] hover:underline"
          >
            Signed up {formatDate(account.signedUpAt)} · View account
          </Link>
        ) : (
          <span className="font-semibold">{card.prospect}</span>
        )}
      </div>
    </article>
  );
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
    count: tab.key === 'all' ? undefined : counts[tab.key],
  }));
  const empty = crmEmpty('requests', requests.length);

  return (
    <div className="flex flex-col gap-[22px]">
      <header className="flex flex-col gap-[3px]">
        <h1 className="font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]">
          Contact requests
        </h1>
        <p className="text-[13.5px] text-[color:var(--ink-muted)]">
          Every submission from the yosemitecrew.com contact form. Each person becomes a contact
          card; requests from the same email are grouped. Set a request to Spam to move it out of
          the other views.
        </p>
      </header>

      <nav className="flex items-center gap-2" aria-label="Filter by status">
        {tabs.map(({ key, label, count, active, href }) => (
          <Link
            key={key}
            href={href}
            className={`inline-flex h-[34px] items-center gap-[7px] rounded-full border px-[15px] text-[12.5px] font-semibold transition-colors ${
              active
                ? 'border-[color:var(--btn)] bg-[var(--btn)] text-[color:var(--btn-ink)]'
                : 'border-[color:var(--divider)] text-[color:var(--ink-muted)] hover:bg-[var(--surface-soft)]'
            }`}
          >
            {label}
            {/* Weight, not opacity: see the same count on /approvals. */}
            {count ? <span className="font-normal tabular-nums">{count}</span> : null}
          </Link>
        ))}
      </nav>

      {empty ? (
        <section className={`${CARD} p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]`}>
          <p>{empty}</p>
        </section>
      ) : (
        <div className="flex flex-col gap-4">
          {requests.map((r) => (
            <RequestCard key={r.id} request={r} account={accounts.get(r.email.toLowerCase())} />
          ))}
        </div>
      )}

      <nav className="flex items-center justify-end" aria-label="Pagination">
        {nextCursor ? (
          <Link
            href={`${queue.nextPrefix}${nextCursor}`}
            className="inline-flex h-8 items-center rounded-full bg-[var(--btn)] px-[14px] text-[12.5px] font-semibold text-[color:var(--btn-ink)] transition-opacity hover:opacity-90"
          >
            Next -&gt;
          </Link>
        ) : null}
      </nav>
    </div>
  );
}
