import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoArrowForward, IoSearchOutline } from 'react-icons/io5';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { StateBadge } from '@/app/features/consent/StateBadge';
import { normalizeCursor } from '@/app/features/contact/store';
import { listConsentSubjects } from '@/app/features/consent/store';
import {
  consentEmpty,
  consentLayout,
  consentNextPrefix,
  consentQuery,
  consentRegister,
  consentTruncateAt,
} from '@/app/lib/native';

export const metadata: Metadata = { title: 'Consent' };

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

function truncate(value: string, compact = false): string {
  const max = consentTruncateAt(value.length, compact);
  return max === null ? value : `${value.slice(0, max)}…`;
}

export default async function ConsentPage({
  searchParams,
}: Readonly<{
  searchParams: Promise<{ search?: string | string[]; cursor?: string | string[] }>;
}>) {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const { search, cursor } = await searchParams;
  const { trimmed, params } = consentQuery(search, cursor, normalizeCursor);
  const { subjects, nextCursor } = await listConsentSubjects(params);
  const layout = consentLayout();
  const empty = consentEmpty(subjects.length, Boolean(trimmed));

  return consentRegister(
    {
      icon: (
        <IoSearchOutline
          aria-hidden
          className="pointer-events-none absolute left-[13px] top-1/2 -translate-y-1/2 text-[15px] text-[color:var(--ink-faint)]"
        />
      ),
      input: (
        <input
          type="search"
          name="search"
          defaultValue={trimmed}
          placeholder="Search by email or consent id"
          aria-label="Search consent subjects"
          className="h-10 w-full rounded-[12px] border border-[color:var(--hairline)] bg-[var(--field-bg)] pl-[38px] pr-4 text-[13.5px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[color:var(--blue)]"
        />
      ),
      empty: empty ? `${empty.before}${trimmed}${empty.after}` : null,
      subjects: subjects.map((s) => ({
        id: s.id,
        name: s.email ?? truncate(s.consentId),
        reference: s.email ? truncate(s.consentId, true) : null,
        analytics: <StateBadge state={s.state.analytics} labels={layout.states} />,
        marketing: <StateBadge state={s.state.marketing} labels={layout.states} />,
        updated: (
          <time dateTime={s.updatedAt.toISOString()}>{formatDate(s.updatedAt.getTime())}</time>
        ),
        history: (
          <Link
            href={`${layout.register}/${s.id}`}
            className="inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--blue-text)] hover:underline"
          >
            History
            <IoArrowForward aria-hidden className="text-[11px]" />
          </Link>
        ),
      })),
      next: nextCursor ? (
        <Link
          href={`${consentNextPrefix(trimmed)}${nextCursor}`}
          className="inline-flex h-8 items-center rounded-full bg-[var(--btn)] px-[14px] font-semibold text-[color:var(--btn-ink)] transition-opacity hover:opacity-90"
        >
          Next →
        </Link>
      ) : null,
    },
    createElement
  );
}
