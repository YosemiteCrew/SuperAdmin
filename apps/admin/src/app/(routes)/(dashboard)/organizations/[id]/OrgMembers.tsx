import Link from 'next/link';
import { createElement } from 'react';

import { formatOrganizationDate } from '@/app/features/organizations/date';
import type { SuperAdminOrganizationMember } from '@/app/features/organizations/types';
import { organizationRoster } from '@/app/lib/native';

export function OrgMembers({
  members,
  memberCount,
}: Readonly<{
  members: SuperAdminOrganizationMember[] | null;
  memberCount: number;
}>) {
  return organizationRoster(
    members,
    memberCount,
    createElement,
    Link,
    formatOrganizationDate,
    encodeURIComponent,
    String.prototype.concat
  );
}
