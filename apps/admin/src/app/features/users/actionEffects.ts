import 'server-only';

import { revalidatePath } from 'next/cache';
import SessionNode from 'supertokens-node/recipe/session';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { recordAuditEvent } from '@/app/features/audit/store';
import { canRevokeSuperAdminRole } from '@/app/features/users/adminRoleRevocation';
import { acceptsUserTarget, planUserAction } from '@/app/lib/native';

export async function complete(
  actorId: string,
  target: string | { userId: string },
  outcome: Parameters<typeof planUserAction>[0],
  data?: unknown
): Promise<string | null> {
  const plan = planUserAction(outcome);
  if (plan.kind !== 'complete') return null;

  for (const effect of plan.effects) {
    switch (effect.kind) {
      case 'enable':
        await UserMetadataNode.updateUserMetadata(userId(), { disabledAt: null });
        break;
      case 'audit':
        await recordAuditEvent({
          action: effect.action,
          actorId,
          targetType: 'user',
          targetId: userId(),
        });
        break;
      case 'revokeAll':
        await SessionNode.revokeAllSessionsForUser(userId());
        break;
      case 'detail':
        revalidatePath(effect.prefix + userId());
        break;
      case 'refresh':
        revalidatePath(effect.path);
        break;
      case 'download':
        return JSON.stringify(data, null, effect.indent);
    }
  }
  return null;

  function userId() {
    return typeof target === 'string' ? target : target.userId;
  }
}

export async function revokeAdminRole(
  actorId: string,
  userId: FormDataEntryValue | null,
  kind: 'removed' | 'adminRemoved'
): Promise<void> {
  if (!acceptsUserTarget('revoke', userId, actorId)) return;

  const allowed = await canRevokeSuperAdminRole(actorId, userId);
  if (planUserAction({ kind: 'permission', allowed }).kind !== 'removeRole') return;
  const result = await UserRolesNode.removeUserRole(DEFAULT_TENANT_ID, userId, SUPERADMIN_ROLE);
  const ok = result.status === 'OK';
  await complete(actorId, userId, {
    kind,
    ok,
    held: ok && Boolean(result.didUserHaveRole),
  });
}
