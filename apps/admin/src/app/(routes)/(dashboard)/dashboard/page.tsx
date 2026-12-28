import type { Metadata } from 'next';
import { createElement } from 'react';
import Link from 'next/link';
import supertokens from 'supertokens-node';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_API_ENVIRONMENT } from '@/app/config/apiEnvironment';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getRecentAuditEvents } from '@/app/features/audit/store';
import { approvalQueue } from '@/app/features/organizations/approvals';
import { loadOrganizations } from '@/app/features/organizations/load';
import { describeLoginMethods } from '@/app/features/users/filter';
import {
  dashboardApprovals,
  dashboardFetch,
  dashboardInitials,
  dashboardLatest,
  dashboardOverview,
  dashboardPanels,
  dashboardSignup,
  dashboardRelative,
  dashboardSampleHint,
  dashboardSignups,
} from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

export const metadata: Metadata = {
  title: 'Dashboard',
};

function formatDate(ms: number): string {
  return new Date(ms).toLocaleDateString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

function relativeFromNow(ms: number): string {
  return dashboardRelative(Date.now(), +ms) ?? formatDate(ms);
}

function latestSignup(ms: number | undefined) {
  const latest = dashboardLatest(ms);
  if (!latest.hint || ms === undefined) return { value: latest.placeholder, hint: undefined };
  const value = latest.relative ? relativeFromNow(ms) : latest.placeholder;
  const date = formatDate(ms);
  return { value, hint: relativeFromNow(ms) === date ? undefined : date };
}

export default async function DashboardPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const plan = dashboardFetch();
  const [totalUsers, newest, businesses, auditEvents] = await Promise.all([
    supertokens.getUserCount(),
    supertokens.getUsersNewestFirst({
      tenantId: plan.tenantId,
      limit: plan.limit,
    }),
    // Approvals are decisions about businesses, so the count is the production
    // queue /approvals opens on.
    loadOrganizations(plan.demo, DEFAULT_API_ENVIRONMENT),
    getRecentAuditEvents(plan.audit),
  ]);

  const recent = newest.users.slice(0, plan.recent);
  const approvals = dashboardApprovals(
    businesses.loadError ? null : approvalQueue(businesses.organizations).length
  );
  const signups = dashboardSignups(
    getServerTimestamp(),
    newest.users.map((user) => +user.timeJoined),
    newest.users.length,
    recent.length
  );
  const latest = newest.users[0]?.timeJoined;

  return dashboardOverview(
    {
      total: String(totalUsers),
      signups,
      sample: dashboardSampleHint(newest.users.length),
      latest: latestSignup(latest),
      approvals,
    },
    dashboardPanels(
      signups.empty
        ? null
        : recent.map((user) => {
            const primaryEmail = user.emails[0] ?? plan.missingEmail;
            const methods = describeLoginMethods(user.loginMethods).join(', ');
            return dashboardSignup(user.id, (tag, props, ...children) => {
              switch (tag) {
                case 'Avatar':
                  return <span {...props}>{dashboardInitials(primaryEmail)}</span>;
                case 'Account':
                  return (
                    <Link href={`/users/${user.id}`} className={props.className}>
                      {primaryEmail}
                    </Link>
                  );
                case 'Methods':
                  return methods;
                case 'Joined':
                  return (
                    <span title={formatDate(user.timeJoined)}>
                      {relativeFromNow(user.timeJoined)}
                    </span>
                  );
                case 'tr':
                  return createElement(tag, { ...props, key: user.id }, ...children);
                default:
                  return createElement(tag, props, ...children);
              }
            });
          }),
      <AuditTimeline
        events={auditEvents}
        showTarget
        emptyMessage="No super-admin actions recorded yet."
      />,
      createElement,
      Link
    ),
    createElement,
    Link
  );
}
