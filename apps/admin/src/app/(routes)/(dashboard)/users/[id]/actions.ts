'use server';

import { revalidatePath } from 'next/cache';
import SessionNode from 'supertokens-node/recipe/session';
import TotpNode from 'supertokens-node/recipe/totp';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { recordAuditEvent } from '@/app/features/audit/store';
import { collectAccountData } from '@/app/features/users/dataExport';
import { setEmailVerified } from '@/app/features/users/emailVerification';
import { canRevokeSuperAdminRole } from '@/app/features/users/adminRoleRevocation';
import { isBootstrapAdmin } from '@/app/features/users/bootstrap';
import { disableAccount } from '@/app/features/users/disable';
import { acceptsUserTarget, planUserAction } from '@/app/lib/native';

async function complete(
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

export async function disableUserAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('disable', userId, actorId)) return;

  const plan = planUserAction({ kind: 'bootstrap', protected: await isBootstrapAdmin(userId) });
  if (plan.kind !== 'disable') return;
  await complete(actorId, userId, { kind: 'disabled', changed: await disableAccount(userId) });
}

export async function enableUserAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('enable', userId, actorId)) return;

  const { metadata } = await UserMetadataNode.getUserMetadata(userId);
  await complete(actorId, userId, {
    kind: 'metadata',
    numeric: typeof metadata.disabledAt === 'number',
  });
}

async function changeEmail(formData: FormData, verified: boolean) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget(verified ? 'verify' : 'unverify', userId, actorId)) return;

  const changed = await setEmailVerified(userId, verified);
  await complete(actorId, userId, { kind: 'email', verified, changed });
}

export async function verifyEmailAction(formData: FormData) {
  await changeEmail(formData, true);
}

export async function unverifyEmailAction(formData: FormData) {
  await changeEmail(formData, false);
}

export async function revokeSessionAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const sessionHandle = formData.get('sessionHandle');
  if (!acceptsUserTarget('revokeSession', sessionHandle, actorId)) return;

  const session = await SessionNode.getSessionInformation(sessionHandle);
  const plan = planUserAction({ kind: 'session', found: Boolean(session) });
  if (plan.kind !== 'revokeSession' || !session) return;
  const revoked = await SessionNode.revokeSession(sessionHandle);
  await complete(actorId, session, { kind: 'revoked', revoked });
}

export async function revokeAllSessionsAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('revokeAll', userId, actorId)) return;

  const sessions = await SessionNode.revokeAllSessionsForUser(userId);
  await complete(actorId, userId, { kind: 'sessions', count: sessions.length });
}

export async function resetMfaAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('resetMfa', userId, actorId)) return;

  const { devices } = await TotpNode.listDevices(userId);
  const [removedDevices, revokedSessions] = await Promise.all([
    Promise.all(devices.map((device) => TotpNode.removeDevice(userId, device.name))),
    SessionNode.revokeAllSessionsForUser(userId),
  ]);
  const removed = removedDevices.some(({ didDeviceExist }) => didDeviceExist);
  await complete(actorId, userId, {
    kind: 'mfa',
    removed,
    sessions: !removed && revokedSessions.length > 0,
  });
}

export async function grantSuperAdminAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('grant', userId, actorId)) return;

  await UserRolesNode.createNewRoleOrAddPermissions(SUPERADMIN_ROLE, []);
  const result = await UserRolesNode.addRoleToUser(DEFAULT_TENANT_ID, userId, SUPERADMIN_ROLE);
  const ok = result.status === 'OK';
  await complete(actorId, userId, {
    kind: 'granted',
    ok,
    alreadyHeld: ok && Boolean(result.didUserAlreadyHaveRole),
  });
}

export async function revokeSuperAdminAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('revoke', userId, actorId)) return;

  const allowed = await canRevokeSuperAdminRole(actorId, userId);
  if (planUserAction({ kind: 'permission', allowed }).kind !== 'removeRole') return;
  const result = await UserRolesNode.removeUserRole(DEFAULT_TENANT_ID, userId, SUPERADMIN_ROLE);
  const ok = result.status === 'OK';
  await complete(actorId, userId, {
    kind: 'removed',
    ok,
    held: ok && Boolean(result.didUserHaveRole),
  });
}

export async function exportAccountDataAction(formData: FormData): Promise<string | null> {
  const { userId: actorId } = await requireSuperAdmin();
  const userId = formData.get('userId');
  if (!acceptsUserTarget('export', userId, actorId)) return null;

  const data = await collectAccountData(userId);
  return complete(actorId, userId, { kind: 'bundle', found: Boolean(data) }, data);
}
