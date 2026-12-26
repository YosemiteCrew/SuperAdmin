import Link from 'next/link';

import type { SuperAdminOrganizationMember } from '@/app/features/organizations/types';
import { memberJoinDate, memberUsesCode, organizationMembers } from '@/app/lib/native';

function roleLabel(member: SuperAdminOrganizationMember) {
  const display = member.roleDisplay;
  return memberUsesCode(display === null, display === undefined) ? member.roleCode : display;
}

function formatDate(iso: string): string {
  const ms = Date.parse(iso);
  const date = memberJoinDate(Number.isNaN(ms));
  if ('fallback' in date) return date.fallback;
  return new Date(ms).toLocaleDateString(date.locale, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

/**
 * The people in an organisation, each linked to the account page that can
 * answer why one of them cannot sign in.
 *
 * `members` is `null` when the listing could not be read. That is rendered
 * distinctly from an empty list on purpose: "we could not ask" and "this
 * clinic has nobody in it" would otherwise look identical, and the second one
 * reads as a diagnosis.
 *
 * The failure copy deliberately names no cause. The page catches every failure
 * - 401, 500, timeout, a dropped connection - and an explanation that fits one
 * of them is a diagnosis for the other four. Naming the missing endpoint would
 * also have become permanently wrong the day it shipped, which is the same
 * defect this component exists to avoid, one level up.
 */
export function OrgMembers({
  members,
  memberCount,
}: Readonly<{
  members: SuperAdminOrganizationMember[] | null;
  memberCount: number;
}>) {
  const length = members ? members.length : undefined;
  const view = organizationMembers(
    Boolean(members),
    length ?? -1,
    length === 0 ? Number(memberCount) : 0
  );
  if (view.kind === 'unavailable') {
    return <p className="p-5 text-sm text-ink-3">{view.message}</p>;
  }

  if (view.kind === 'empty') {
    return (
      <p className="p-5 text-sm text-ink-3">
        {view.message}
        {view.notice}
      </p>
    );
  }

  return (
    <ul className="divide-y divide-line">
      {members!.map((member) => (
        <li
          // Uniqueness on the membership table includes the role, so one
          // person holding two roles here is two rows and userId alone collides.
          key={`${member.userId}${view.separator}${member.roleCode}`}
          className="flex flex-col gap-1 px-5 py-3 sm:flex-row sm:items-baseline sm:justify-between"
        >
          <Link
            href={`/users/${encodeURIComponent(member.userId)}`}
            className="font-mono text-sm text-ink hover:underline"
          >
            {member.userId}
          </Link>
          <span className="text-sm text-ink-2">{roleLabel(member)}</span>
          <span className="text-xs text-ink-3">
            {view.since}
            {formatDate(member.since)}
          </span>
        </li>
      ))}
    </ul>
  );
}
