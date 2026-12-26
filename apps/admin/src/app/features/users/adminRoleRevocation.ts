import 'server-only';

import UserRolesNode from 'supertokens-node/recipe/userroles';

import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { canChangeAccount, checkRoleHolders, hasConfirmedHolder } from '@/app/lib/native';

import { isBootstrapAdmin, isConfirmedBootstrapAdmin } from './bootstrap';

/** Shared authorization boundary for every UI path that removes the superadmin role. */
export async function canRevokeSuperAdminRole(
  callerId: string,
  targetId: string
): Promise<boolean> {
  const self = targetId === callerId;
  if (!canChangeAccount(self, !self && (await isBootstrapAdmin(targetId)))) return false;

  const roleHolders = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
  const ok = roleHolders.status === 'OK';
  const check = checkRoleHolders(ok, ok ? Number(roleHolders.users.length) : 0);
  if (!ok || !check) return false;

  // A bootstrap role holder cannot be revoked through either UI action, so it
  // remains a stable survivor across opposing requests and server instances.
  const bootstrapChecks = await Promise.all(
    roleHolders.users.map((adminId) => isConfirmedBootstrapAdmin(adminId))
  );
  return hasConfirmedHolder(bootstrapChecks.map(Boolean));
}
