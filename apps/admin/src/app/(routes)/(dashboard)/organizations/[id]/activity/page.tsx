import type { Metadata } from 'next';
import { createElement } from 'react';
import Link from 'next/link';
import { headers } from 'next/headers';

import {
  DEFAULT_API_ENVIRONMENT,
  apiBaseUrl,
  parseApiEnvironment,
} from '@/app/config/apiEnvironment';
import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getAuditEventsForTarget } from '@/app/features/audit/store';
import type { AuditAction, AuditEvent } from '@/app/features/audit/types';
import { getOrganizationMetadataName } from '@/app/features/organizations/metadata';
import { getOrganization } from '@/app/features/organizations/services/organizationsService';
import {
  businessLoadConfig,
  orgActivityPage,
  orgDetailPlan,
  orgTopActions,
} from '@/app/lib/native';
import { scalarSearchParam, type SearchParam } from '@/app/lib/searchParams';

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
  const cookie = (await headers()).get('cookie');

  let orgName: string | null = null;
  try {
    const org = await getOrganization(id, businessLoadConfig(cookie, apiBaseUrl(environment)));
    orgName = org.name;
  } catch {
    /* backend not connected — activity still available from local audit log */
  }

  const events = await getAuditEventsForTarget(id, activityLimit);

  const actions = summarizeActions(events);
  return orgActivityPage(createElement, Link, AuditTimeline, {
    href: backHref,
    name: orgName,
    heading: orgName ? `${orgName} - Activity` : null,
    limit: activityLimit,
    actions,
    events,
  });
}
