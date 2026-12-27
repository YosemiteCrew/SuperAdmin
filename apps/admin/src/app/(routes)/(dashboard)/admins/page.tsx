import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoPersonAddOutline } from 'react-icons/io5';
import supertokens from 'supertokens-node';
import TotpNode from 'supertokens-node/recipe/totp';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { hasVerifiedBootstrapEmail } from '@/app/features/users/bootstrap';
import { adminAvatar, adminHolderIds, adminPage, adminRow } from '@/app/lib/native';

import { AdminsTable, type AdminRow } from './AdminsTable';

export const metadata: Metadata = {
  title: 'Admins',
};

async function loadAdminRow(
  userId: string,
  callerId: string,
  totalCount: number
): Promise<AdminRow | null> {
  const results = await Promise.allSettled([
    supertokens.getUser(userId),
    UserMetadataNode.getUserMetadata(userId),
    TotpNode.listDevices(userId),
  ]);

  const row = adminRow(userId, callerId, totalCount, results, hasVerifiedBootstrapEmail);
  return row && { ...row, avatar: adminAvatar(row.displayName, row.email) };
}

export default async function AdminsPage() {
  ensureSuperTokensInit();
  const { userId: callerId } = await requireSuperAdmin('page');

  const roleHolders = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
  const adminIds = adminHolderIds(roleHolders);
  const rows = await Promise.all(adminIds.map((id) => loadAdminRow(id, callerId, adminIds.length)));

  return adminPage(
    rows,
    (a, b) => a.email.localeCompare(b.email),
    createElement,
    Link,
    IoPersonAddOutline,
    AdminsTable
  );
}
