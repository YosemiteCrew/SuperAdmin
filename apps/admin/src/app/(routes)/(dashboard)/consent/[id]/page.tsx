import { createElement } from 'react';
import type { Metadata } from 'next';
import Link from 'next/link';
import { notFound } from 'next/navigation';
import { IoArrowBack, IoArrowForward, IoLockClosedOutline } from 'react-icons/io5';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { emailInitials } from '@/app/lib/emailInitials';
import { getSubjectDetail } from '@/app/features/consent/store';
import {
  consentBadges,
  consentDate,
  consentDecision,
  consentDetail,
  consentHeading,
  consentLayout,
  consentTrail,
} from '@/app/lib/native';
import { displayLabel } from '@/app/lib/utils';

export const metadata: Metadata = { title: 'Consent history' };

const BACK_LINK =
  'inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:text-[color:var(--ink)]';

const layout = consentLayout();

function SubjectHeader({
  email,
  consentId,
  userId,
}: Readonly<{ email: string | null; consentId: string; userId: string | null }>) {
  return consentHeading(
    {
      initials: emailInitials(email),
      title: email ?? layout.anonymous,
      consentId,
      account: userId ? (
        <Link
          href={`${layout.accountPrefix}${userId}`}
          className="inline-flex flex-none items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--blue-text)] hover:underline"
        >
          Linked account
          <IoArrowForward aria-hidden className="text-[12px]" />
        </Link>
      ) : null,
      unlinked: layout.unlinked,
    },
    createElement
  );
}

export default async function ConsentDetailPage({
  params,
}: Readonly<{ params: Promise<{ id: string }> }>) {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const { id } = await params;
  const detail = await getSubjectDetail(id);
  if (!detail) notFound();

  const { subject, history } = detail;

  // The newest event by `seq`, which the store orders desc — exact even within a
  // millisecond. Only facts read off this row feed the Subject panel; anything
  // needing the OLDEST event (a "first seen") is omitted, because the store caps
  // the trail at its newest 500 and the oldest row fetched is not necessarily
  // the first one that ever landed.
  const latest = history[layout.latestIndex];
  const badges = consentBadges(createElement);

  return consentDetail(
    {
      back: (
        <Link href={layout.register} className={BACK_LINK}>
          <IoArrowBack aria-hidden className="text-[12px]" />
          Back to consent
        </Link>
      ),
      header: (
        <SubjectHeader
          email={subject.email}
          consentId={subject.consentId}
          userId={subject.userId}
        />
      ),
      analytics: badges[subject.state.analytics],
      marketing: badges[subject.state.marketing],
      latest: latest
        ? {
            decision: consentDate(latest.createdAt.getTime(), true),
            policy: latest.policyVersion ?? '—',
          }
        : null,
      lock: <IoLockClosedOutline aria-hidden className="text-[12px]" />,
      count: history.length,
      trail: consentTrail(
        history.map((e) => ({
          id: e.id,
          time: (
            <time dateTime={e.createdAt.toISOString()}>
              {consentDate(e.createdAt.getTime(), true)}
            </time>
          ),
          category: displayLabel(layout.labels, e.category),
          decision: badges[consentDecision(Boolean(e.granted))],
          source: e.source,
          policyVersion: e.policyVersion,
        })),
        createElement
      ),
    },
    createElement
  );
}
