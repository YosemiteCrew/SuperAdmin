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

  // Each write must finish before the next step can use its result.
  const effects = plan.effects.values();
  let effect = effects.next().value;
  if (effect?.kind === 'enable') {
    await UserMetadataNode.updateUserMetadata(userId(), { disabledAt: null });
    effect = effects.next().value;
  }
  if (effect?.kind === 'audit') {
    await recordAuditEvent({
      action: effect.action,
      actorId,
      targetType: 'user',
      targetId: userId(),
    });
    effect = effects.next().value;
  }
  if (effect?.kind === 'revokeAll') {
    await SessionNode.revokeAllSessionsForUser(userId());
    effect = effects.next().value;
  }

  while (effect) {
    switch (effect.kind) {
      case 'detail':
        revalidatePath(effect.prefix + userId());
        break;
      case 'refresh':
        revalidatePath(effect.path);
        break;
      case 'download':
        return JSON.stringify(data, null, effect.indent);
      default:
        throw new Error('Unexpected account action order');
    }
    effect = effects.next().value;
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
