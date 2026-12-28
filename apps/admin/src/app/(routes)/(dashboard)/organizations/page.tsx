import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoBusinessOutline, IoHourglassOutline } from 'react-icons/io5';

import {
  API_ENVIRONMENTS,
  DEFAULT_API_ENVIRONMENT,
  type ApiEnvironment,
  apiBaseUrl,
} from '@/app/config/apiEnvironment';
import { requireSuperAdmin } from '@/app/config/backend';
import { formatOrganizationDate } from '@/app/features/organizations/date';
import { filterOrganizations, organizationCounts } from '@/app/features/organizations/filter';
import { buildLoadErrorMessage, loadOrganizations } from '@/app/features/organizations/load';
import type { SuperAdminOrganization } from '@/app/features/organizations/types';
import { VERIFICATION_META, verificationState } from '@/app/features/organizations/verification';
import { organizationPageQuery, organizationDirectory, organizationTable } from '@/app/lib/native';
import type { SearchParam } from '@/app/lib/searchParams';

import { EnvironmentTabs } from './EnvironmentTabs';
import { OrganizationAvatar } from './OrganizationAvatar';
import { OrganizationRowActions } from './OrganizationRowActions';

export const metadata: Metadata = {
  title: 'Organizations',
};

type SearchParams = {
  status?: SearchParam;
  search?: SearchParam;
  demo?: SearchParam;
  env?: SearchParam;
};

function VerificationBadge({ org }: Readonly<{ org: SuperAdminOrganization }>) {
  const meta = VERIFICATION_META[verificationState(org)];
  return (
    <span
      className={`inline-flex rounded-full px-[11px] py-1 text-[10px] font-bold uppercase tracking-[0.08em] ${meta.badgeClass}`}
    >
      {meta.label}
    </span>
  );
}

function OrganizationsTable({
  rows,
  suffix,
  environment,
}: Readonly<{
  rows: SuperAdminOrganization[];
  suffix: string;
  environment: ApiEnvironment;
}>) {
  return organizationTable(
    createElement,
    rows.map((org) => ({
      avatar: <OrganizationAvatar type={org.type} />,
      link: (
        <Link
          href={`/organizations/${org.id}${suffix}`}
          className="min-w-0 truncate font-bold text-[color:var(--ink)] hover:underline"
        >
          {org.name}
        </Link>
      ),
      kind: org.type.toLowerCase(),
      badge: <VerificationBadge org={org} />,
      members: org.memberCount,
      created: formatOrganizationDate(org.createdAt),
      actions: (
        <OrganizationRowActions
          organizationId={org.id}
          name={org.name}
          state={verificationState(org)}
          environment={environment}
        />
      ),
      key: org.id,
    }))
  );
}

export default async function OrganizationsPage({
  searchParams,
}: Readonly<{ searchParams: Promise<SearchParams> }>) {
  await requireSuperAdmin('page');
  const { status, search, demo: demoRaw, env } = await searchParams;
  const { navigation, searchTerm } = organizationPageQuery(
    status,
    search,
    demoRaw,
    env,
    API_ENVIRONMENTS,
    DEFAULT_API_ENVIRONMENT
  );
  const { activeFilter, demo, environment } = navigation;

  const { organizations, loadError, loadErrorDetail } = await loadOrganizations(demo, environment);

  const counts = organizationCounts(organizations);
  const filtered = filterOrganizations(organizations, { state: activeFilter, search: searchTerm });

  return organizationDirectory(createElement, Link, {
    navigation,
    counts,
    matches: filtered.length,
    error: loadError
      ? buildLoadErrorMessage(apiBaseUrl(environment), environment, loadErrorDetail)
      : null,
    environments: (
      <EnvironmentTabs
        active={environment}
        hrefFor={(key) => `/organizations${navigation.environments[key]}`}
      />
    ),
    business: <IoBusinessOutline size={23} aria-hidden />,
    hourglass: <IoHourglassOutline size={17} className="flex-none" aria-hidden />,
    search: (
      <input
        type="search"
        name="search"
        defaultValue={searchTerm}
        placeholder="Search by name"
        aria-label="Search organizations by name"
        className="h-[38px] w-full rounded-xl border border-[var(--hairline)] bg-[var(--field-bg)] px-4 text-[13px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[var(--blue)] sm:w-[260px]"
      />
    ),
    table: (
      <OrganizationsTable rows={filtered} suffix={navigation.rowSuffix} environment={environment} />
    ),
  });
}
