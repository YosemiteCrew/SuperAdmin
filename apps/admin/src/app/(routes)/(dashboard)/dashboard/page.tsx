import type { Metadata } from 'next';
import Link from 'next/link';
import supertokens from 'supertokens-node';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_API_ENVIRONMENT } from '@/app/config/apiEnvironment';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getRecentAuditEvents } from '@/app/features/audit/store';
import { approvalQueue } from '@/app/features/organizations/approvals';
import { loadOrganizations } from '@/app/features/organizations/load';
import { describeRecipeId } from '@/app/features/users/filter';
import {
  dashboardApprovals,
  dashboardFetch,
  dashboardInitials,
  dashboardLatest,
  dashboardMethods,
  dashboardRelative,
  dashboardSampleHint,
  dashboardSignups,
  dashboardTone,
} from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

export const metadata: Metadata = {
  title: 'Dashboard',
};

const AVATAR_TONES = [
  { bg: 'var(--avatar-green-bg)', ink: 'var(--avatar-green-ink)' },
  { bg: 'var(--avatar-violet-bg)', ink: 'var(--avatar-violet-ink)' },
  { bg: 'var(--avatar-amber-bg)', ink: 'var(--avatar-amber-ink)' },
] as const;

const CARD_CLASS =
  'rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';
const PANEL_HEAD_CLASS =
  'flex items-center justify-between border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-3';
const PANEL_LABEL_CLASS =
  'text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]';
const PANEL_LINK_CLASS =
  'text-[12.5px] font-semibold text-[color:var(--blue-text)] hover:underline';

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

function Stat({ label, value, hint }: Readonly<{ label: string; value: string; hint?: string }>) {
  return (
    <div className={`${CARD_CLASS} flex flex-col gap-2 px-[22px] py-5`}>
      <p className="text-[10.5px] font-bold uppercase tracking-[0.12em] text-[color:var(--ink-faint)]">
        {label}
      </p>
      <p className="text-[32px] font-bold leading-none tracking-[-0.02em] text-[color:var(--ink)] tabular-nums">
        {value}
      </p>
      {hint ? <p className="text-xs text-[color:var(--ink-faint)]">{hint}</p> : null}
    </div>
  );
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

  return (
    <div className="flex flex-col gap-[22px]">
      <header className="flex flex-col gap-1">
        <h1 className="font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]">
          Dashboard
        </h1>
        <p className="text-[13.5px] text-[color:var(--ink-muted)]">
          Overview of activity in your Super Admin account.
        </p>
      </header>

      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Total users" value={String(totalUsers)} />
        <Stat
          label={signups.label}
          value={signups.value}
          hint={dashboardSampleHint(newest.users.length) ?? undefined}
        />
        <Stat label="Latest signup" {...latestSignup(latest)} />
        <Link href="/approvals" className="group">
          <Stat label="Businesses awaiting approval" {...approvals} />
        </Link>
      </section>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-[1.35fr_1fr] sm:items-start">
        <section className={`${CARD_CLASS} overflow-hidden`}>
          <div className={PANEL_HEAD_CLASS}>
            <h2 className={PANEL_LABEL_CLASS}>Recent signups</h2>
            <Link href="/users" className={PANEL_LINK_CLASS}>
              View all →
            </Link>
          </div>
          {signups.empty ? (
            <div className="p-5 text-sm text-[color:var(--ink-faint)]">No signups yet.</div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full min-w-[560px] border-collapse text-[13.5px]">
                <thead>
                  <tr className="border-b border-[var(--hairline)] bg-[var(--screen-2)] text-left text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]">
                    <th className="px-[18px] py-2.5 font-bold">Email</th>
                    <th className="px-[18px] py-2.5 font-bold">Login method</th>
                    <th className="px-[18px] py-2.5 font-bold">Joined</th>
                  </tr>
                </thead>
                <tbody>
                  {recent.map((user) => {
                    const primaryEmail = user.emails[0] ?? plan.missingEmail;
                    const ids = user.loginMethods.map((method) => method.recipeId);
                    const methods = dashboardMethods(ids)
                      .map((index) => describeRecipeId(ids[index]))
                      .join(', ');
                    const tone = AVATAR_TONES[dashboardTone(user.id)];
                    return (
                      <tr
                        key={user.id}
                        className="border-b border-[var(--hairline)] last:border-b-0 hover:bg-[var(--screen-2)]"
                      >
                        <td className="px-[18px] py-3">
                          <span className="flex min-w-0 items-center gap-2.5">
                            <span
                              aria-hidden
                              className="flex h-[30px] w-[30px] flex-none items-center justify-center rounded-full text-[10.5px] font-bold"
                              style={{ background: tone.bg, color: tone.ink }}
                            >
                              {dashboardInitials(primaryEmail)}
                            </span>
                            <Link
                              href={`/users/${user.id}`}
                              className="truncate font-semibold text-[color:var(--ink)] hover:underline"
                            >
                              {primaryEmail}
                            </Link>
                          </span>
                        </td>
                        <td className="px-[18px] py-3 text-[color:var(--ink-muted)]">{methods}</td>
                        <td className="px-[18px] py-3 text-[color:var(--ink-muted)]">
                          <span title={formatDate(user.timeJoined)}>
                            {relativeFromNow(user.timeJoined)}
                          </span>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>

        <section className={`${CARD_CLASS} overflow-hidden`}>
          <div className={PANEL_HEAD_CLASS}>
            <h2 className={PANEL_LABEL_CLASS}>Recent admin activity</h2>
            <Link href="/audit" className={PANEL_LINK_CLASS}>
              Audit log →
            </Link>
          </div>
          <AuditTimeline
            events={auditEvents}
            showTarget
            emptyMessage="No super-admin actions recorded yet."
          />
        </section>
      </div>
    </div>
  );
}
