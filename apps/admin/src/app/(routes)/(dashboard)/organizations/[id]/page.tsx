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
import { corroborateBusiness } from '@/app/features/organizations/corroboration';
import { formatOrganizationDate } from '@/app/features/organizations/date';
import { getDemoOrganization } from '@/app/features/organizations/demo';
import { getOrganizationMetadataName } from '@/app/features/organizations/metadata';
import { getOrgNotes } from '@/app/features/organizations/notes';
import {
  getOrganization,
  listOrganizationMembers,
} from '@/app/features/organizations/services/organizationsService';
import type {
  OrganizationAddress,
  SuperAdminOrganizationDetail,
  SuperAdminOrganizationMember,
} from '@/app/features/organizations/types';
import { VERIFICATION_META, verificationState } from '@/app/features/organizations/verification';
import { businessLoadConfig, orgDetailPlan, orgProfilePage } from '@/app/lib/native';
import { scalarSearchParam, type SearchParam } from '@/app/lib/searchParams';

import { CorroborationFlag, CorroborationPanel } from '../CorroborationPanel';
import { OrganizationAvatar } from '../OrganizationAvatar';
import { OrganizationRowActions } from '../OrganizationRowActions';
import { OrgMembers } from './OrgMembers';
import { OrgNotes } from './OrgNotes';

export async function generateMetadata({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: Promise<{ env?: SearchParam }>;
}): Promise<Metadata> {
  const { id } = await params;
  const { env } = await searchParams;
  return {
    title: (await getOrganizationMetadataName(id, scalarSearchParam(env))) ?? 'Organization',
  };
}

function composeAddress(address?: OrganizationAddress): string {
  if (!address) return '—';
  const parts = [
    address.addressLine,
    address.city,
    address.state,
    address.postalCode,
    address.country,
  ].filter((p): p is string => Boolean(p?.trim()));
  return parts.length ? parts.join(', ') : '—';
}

function ratingLabel(org: SuperAdminOrganizationDetail): string {
  if (typeof org.averageRating !== 'number' || !org.ratingCount) return 'No ratings yet';
  return `${org.averageRating.toFixed(1)} ★ (${org.ratingCount})`;
}

function FieldValue({ children }: Readonly<{ children?: string }>) {
  return children?.trim() ? children : '—';
}

export default async function OrganizationDetailPage({
  params,
  searchParams,
}: Readonly<{
  params: Promise<{ id: string }>;
  searchParams: Promise<{ demo?: SearchParam; checks?: SearchParam; env?: SearchParam }>;
}>) {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const { id } = await params;
  const { demo: demoRaw, checks: checksRaw, env } = await searchParams;
  const environment = parseApiEnvironment(scalarSearchParam(env));
  const plan = orgDetailPlan(
    demoRaw,
    checksRaw,
    environment === DEFAULT_API_ENVIRONMENT ? '' : environment
  );
  const backHref = `/organizations${plan.environmentQuery}`;
  const cookie = (await headers()).get('cookie');

  let org: SuperAdminOrganizationDetail | null = null;
  if (plan.demo) {
    org = getDemoOrganization(id);
  } else {
    try {
      org = await getOrganization(id, businessLoadConfig(cookie, apiBaseUrl(environment)));
    } catch {
      /* backend not connected (or business missing) — render the unavailable state */
    }
  }

  if (!org) return orgProfilePage(createElement, Link, FieldValue, backHref, null);

  const state = verificationState(org);
  const meta = VERIFICATION_META[state];
  // Corroboration performs a live outbound fetch, so run it only on demand.
  const corroboration = plan.corroborate ? await corroborateBusiness(org) : null;

  const [notes, members] = await Promise.all([
    getOrgNotes(org.id),
    // A backend that does not serve this endpoint yet must leave the rest of
    // the page intact; null renders as "could not read", never as an empty
    // roster, because an empty roster reads as a diagnosis.
    listOrganizationMembers(org.id, businessLoadConfig(cookie, apiBaseUrl(environment))).catch(
      (): SuperAdminOrganizationMember[] | null => null
    ),
  ]);
  const activityHref = `/organizations/${encodeURIComponent(org.id)}/activity${plan.environmentQuery}`;
  const checksHref = `/organizations/${encodeURIComponent(org.id)}${plan.checksQuery}`;

  return orgProfilePage(createElement, Link, FieldValue, backHref, {
    activityHref,
    checksHref,
    avatar: <OrganizationAvatar type={org.type} size={46} />,
    name: org.name,
    badgeClass: meta.badgeClass,
    badge: meta.label,
    id: org.id,
    verification: corroboration
      ? {
          flag: <CorroborationFlag level={corroboration.level} />,
          panel: <CorroborationPanel result={corroboration} />,
        }
      : null,
    actions: (
      <OrganizationRowActions
        organizationId={org.id}
        name={org.name}
        state={state}
        environment={environment}
      />
    ),
    identity: [org.type, org.subType, org.taxId, org.DUNSNumber],
    contact: [org.phoneNo, org.website, composeAddress(org.address)],
    compliance: [
      org.healthAndSafetyCertNo,
      org.animalWelfareComplianceCertNo,
      org.fireAndEmergencyCertNo,
    ],
    activity: [
      String(org.memberCount),
      ratingLabel(org),
      formatOrganizationDate(org.createdAt),
      formatOrganizationDate(org.updatedAt),
    ],
    members: <OrgMembers members={members} memberCount={org.memberCount} />,
    notes: <OrgNotes orgId={org.id} notes={notes} />,
  });
}
