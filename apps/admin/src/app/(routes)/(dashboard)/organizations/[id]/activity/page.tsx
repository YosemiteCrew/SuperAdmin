import type { Metadata } from 'next';
import Link from 'next/link';
import { headers } from 'next/headers';

import {
  DEFAULT_API_ENVIRONMENT,
  apiBaseUrl,
  parseApiEnvironment,
} from '@/app/config/apiEnvironment';
import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { AUDIT_META } from '@/app/features/audit/audit';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getAuditEventsForTarget } from '@/app/features/audit/store';
import type { AuditAction, AuditEvent } from '@/app/features/audit/types';
import { getOrganizationMetadataName } from '@/app/features/organizations/metadata';
import { getOrganization } from '@/app/features/organizations/services/organizationsService';
import { orgDetailPlan, orgTopActions } from '@/app/lib/native';
import { scalarSearchParam, type SearchParam } from '@/app/lib/searchParams';

const CARD =
  'overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';
const CARD_HEAD =
  'border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[10px] text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]';
const BACK_LINK =
  'inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:text-[color:var(--ink)]';

export async function generateMetadata({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: Promise<{ env?: SearchParam }>;
}): Promise<Metadata> {
  const { id } = await params;
  const { env } = await searchParams;
  const organizationName = await getOrganizationMetadataName(id, scalarSearchParam(env));
  return { title: organizationName ? `${organizationName} - Activity` : 'Organization Activity' };
}

function ActionPill({ action }: { readonly action: AuditAction }) {
  const label = AUDIT_META[action]?.label ?? action;
  return (
    <span className="inline-flex w-fit items-center rounded-full border border-[var(--hairline)] bg-[var(--inset)] px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] text-[color:var(--ink-muted)]">
      {label}
    </span>
  );
}

function summarizeActions(events: readonly AuditEvent[]) {
  // Keep the original action strings in JS, including any unpaired UTF-16 units.
  const keys = new Map<AuditAction, number>();
  function index(action: AuditAction): number {
    const known = keys.get(action);
    if (known !== undefined) return known;
    const next = keys.size;
    keys.set(action, next);
    return next;
  }
  const entries: [number, number][] = [];
  for (const event of events) {
    entries.push([index(event.action), index(event.action)]);
  }
  const actions = [...keys.keys()];
  return orgTopActions(entries).map(([key, count]) => ({ action: actions[key], count }));
}

export default async function OrgActivityPage({
  params,
  searchParams,
}: Readonly<{
  params: Promise<{ id: string }>;
  searchParams: Promise<{ env?: SearchParam }>;
}>) {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const { id } = await params;
  const { env } = await searchParams;
  const environment = parseApiEnvironment(scalarSearchParam(env));
  const { environmentQuery, activityLimit } = orgDetailPlan(
    undefined,
    undefined,
    environment === DEFAULT_API_ENVIRONMENT ? '' : environment
  );
  const backHref = `/organizations/${encodeURIComponent(id)}${environmentQuery}`;
  const cookie = (await headers()).get('cookie') ?? '';

  let orgName: string | null = null;
  try {
    const org = await getOrganization(id, {
      headers: { cookie },
      baseUrl: apiBaseUrl(environment),
    });
    orgName = org.name;
  } catch {
    /* backend not connected — activity still available from local audit log */
  }

  const events = await getAuditEventsForTarget(id, activityLimit);

  const topActions = summarizeActions(events);

  return (
    <div className="flex flex-col gap-[22px]">
      <div className="flex flex-col gap-1">
        <Link href={backHref} className={BACK_LINK}>
          ← Back to {orgName ?? 'organization'}
        </Link>
      </div>

      <header className="flex flex-col gap-[3px]">
        <h1 className="font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]">
          {orgName ? `${orgName} - Activity` : 'Organization activity'}
        </h1>
        <p className="text-[13.5px] text-[color:var(--ink-muted)]">
          Admin actions targeting this organization (last {activityLimit} events).
        </p>
      </header>

      {topActions.length > 0 ? (
        <section className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          {topActions.map(({ action, count }) => (
            <div key={action} className={`flex flex-col gap-2 p-[18px] ${CARD}`}>
              <p className="text-[32px] font-bold leading-none tracking-[-0.02em] text-[color:var(--ink)] tabular-nums">
                {count}
              </p>
              <ActionPill action={action} />
            </div>
          ))}
        </section>
      ) : null}

      <section className={CARD}>
        <h2 className={CARD_HEAD}>Event history</h2>
        <AuditTimeline
          events={events}
          showTarget={false}
          emptyMessage="No admin actions have been recorded for this organization yet."
        />
      </section>

      <p className="text-[12px] text-[color:var(--ink-faint)]">
        Showing the most recent {activityLimit} events. Full history is in the{' '}
        <Link href="/audit" className="underline transition-colors hover:text-[color:var(--ink)]">
          audit log
        </Link>
        .
      </p>
    </div>
  );
}
