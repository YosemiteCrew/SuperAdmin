import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoCheckmarkDoneOutline } from 'react-icons/io5';

import {
  API_ENVIRONMENTS,
  DEFAULT_API_ENVIRONMENT,
  type ApiEnvironment,
  apiBaseUrl,
} from '@/app/config/apiEnvironment';
import { requireSuperAdmin } from '@/app/config/backend';
import { approvalQueue } from '@/app/features/organizations/approvals';
import { buildLoadErrorMessage, loadOrganizations } from '@/app/features/organizations/load';
import type { SuperAdminOrganization } from '@/app/features/organizations/types';
import { approvalsCard, approvalsPage, approvalsQuery } from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

import { EnvironmentTabs } from '../organizations/EnvironmentTabs';
import { OrganizationAvatar } from '../organizations/OrganizationAvatar';
import { OrganizationRowActions } from '../organizations/OrganizationRowActions';

export const metadata: Metadata = { title: 'Approvals' };

type CardProps = Readonly<{
  org: SuperAdminOrganization;
  now: number;
  suffix: string;
  environment: ApiEnvironment;
}>;

function ApprovalCard(props: CardProps) {
  return approvalsCard(ui, props);
}

const ui = {
  create: createElement,
  approvalQueue,
  getServerTimestamp,
  Link,
  EnvironmentTabs,
  OrganizationAvatar,
  OrganizationRowActions,
  IoCheckmarkDoneOutline,
  ApprovalCard,
  join: (prefix: string, id: string, suffix: string) => `${prefix}${id}${suffix}`,
  lower: (org: SuperAdminOrganization) => org.type.toLowerCase(),
  parse: (iso: string) => Date.parse(iso),
  date: (ms: number) =>
    new Date(ms).toLocaleDateString('en-US', { year: 'numeric', month: 'short', day: 'numeric' }),
};

export default async function ApprovalsPage({
  searchParams,
}: Readonly<{ searchParams: Promise<{ demo?: string | string[]; env?: string | string[] }> }>) {
  await requireSuperAdmin('page');
  const { demo: demoRaw, env } = await searchParams;
  const { demo, environment, suffix, tabs } = approvalsQuery(
    demoRaw,
    env,
    API_ENVIRONMENTS,
    DEFAULT_API_ENVIRONMENT
  );
  const { organizations, loadError, loadErrorDetail } = await loadOrganizations(demo, environment);

  return approvalsPage(ui, {
    organizations,
    environment,
    suffix,
    hrefFor: (key) => tabs[key],
    loadError,
    errorMessage: () =>
      buildLoadErrorMessage(apiBaseUrl(environment), environment, loadErrorDetail),
  });
}
