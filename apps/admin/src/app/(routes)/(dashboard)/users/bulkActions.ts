'use server';

import { revalidatePath } from 'next/cache';
import SuperTokens from 'supertokens-node';
import SessionNode from 'supertokens-node/recipe/session';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_PAGE_SIZE } from '@/app/constants';
import { recordAuditEvent } from '@/app/features/audit/store';
import type { AuditAction } from '@/app/features/audit/types';
import { isBootstrapAdmin } from '@/app/features/users/bootstrap';
import { disableAccount } from '@/app/features/users/disable';
import {
  bulkUserCounts,
  bulkUserNext,
  bulkUserTargets,
  type BulkUserAction,
  type BulkUserTarget,
} from '@/app/lib/native';

/**
 * What a sweep did, so the table can report it. `skipped` is a deliberate
 * refusal (self, a break-glass admin, an account already in the target state);
 * `failed` is an id whose own work threw. They are counted apart because the
 * operator's next move differs: a skip is expected, a failure is a retry.
 */
export interface BulkUserResult {
  done: number;
  skipped: number;
  failed: number;
}

async function auditEach(action: AuditAction, actorId: string, userId: string, label?: string) {
  await recordAuditEvent({
    action,
    actorId,
    targetType: 'user',
    targetId: userId,
    targetLabel: label,
  });
}

async function runTarget(actorId: string, target: BulkUserTarget): Promise<'done' | 'skipped'> {
  const { id } = target;
  let { step } = target;
  let label: string | undefined;
  while (step !== 'done' && step !== 'skipped') {
    let observation: unknown;
    switch (step) {
      case 'checkDisable':
      case 'checkDelete':
        observation = await isBootstrapAdmin(id);
        break;
      case 'readMetadata': {
        const { metadata } = await UserMetadataNode.getUserMetadata(id);
        observation = metadata.disabledAt;
        break;
      }
      case 'enable':
        await UserMetadataNode.updateUserMetadata(id, { disabledAt: null });
        break;
      case 'disable':
        observation = await disableAccount(id);
        break;
      case 'lookup':
        try {
          const user = await SuperTokens.getUser(id);
          observation = Boolean(user);
          if (user) label = user.emails[0];
        } catch {
          // A failed label lookup is distinct from an absent account.
          observation = undefined;
        }
        break;
      case 'delete':
        await SuperTokens.deleteUser(id);
        break;
      case 'user.disable':
      case 'user.enable':
      case 'user.delete':
        await auditEach(step, actorId, id, label);
        break;
      case 'revoke':
        await SessionNode.revokeAllSessionsForUser(id);
        break;
    }
    step = bulkUserNext(step, observation);
  }
  return step;
}

async function sweep(
  action: BulkUserAction,
  actorId: string,
  userIds: string[]
): Promise<BulkUserResult> {
  const targets = bulkUserTargets(action, DEFAULT_PAGE_SIZE, actorId, userIds);
  const outcomes = await Promise.all(
    targets.map((target) =>
      runTarget(actorId, target).catch((err: unknown): 'failed' => {
        console.error('[users] bulk action failed for one account', { err });
        return 'failed';
      })
    )
  );
  const result = bulkUserCounts(outcomes);
  revalidatePath('/users');
  return result;
}

export async function bulkDisableUsersAction(userIds: string[]): Promise<BulkUserResult> {
  const { userId: actorId } = await requireSuperAdmin();
  return sweep('disable', actorId, userIds);
}

export async function bulkEnableUsersAction(userIds: string[]): Promise<BulkUserResult> {
  const { userId: actorId } = await requireSuperAdmin();
  return sweep('enable', actorId, userIds);
}

export async function bulkDeleteUsersAction(userIds: string[]): Promise<BulkUserResult> {
  const { userId: actorId } = await requireSuperAdmin();
  return sweep('delete', actorId, userIds);
}
