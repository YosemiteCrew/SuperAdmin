'use server';

import { revalidatePath } from 'next/cache';
import SuperTokens from 'supertokens-node';

import { requireSuperAdmin } from '@/app/config/backend';
import { publicEnv } from '@/app/config/env.public';
import { recordAuditEvent } from '@/app/features/audit/store';
import { createInvite, revokeInvite } from '@/app/features/invites/store';
import { inviteAudit, inviteCreation, inviteInput } from '@/app/lib/native';

export interface CreateInviteResult {
  inviteUrl?: string;
  error?: string;
}

export async function createInviteAction(formData: FormData): Promise<CreateInviteResult> {
  const { userId: actorId } = await requireSuperAdmin();
  const input = inviteInput('email', formData.get('email'), (value) => value.trim());
  if ('error' in input) return input;

  const user = await SuperTokens.getUser(actorId);
  const actorEmail = user?.emails[0];
  const invite = await createInvite(
    inviteCreation(input.email.trim().toLowerCase(), actorId, actorEmail)
  );
  const plan = inviteAudit('create', actorId, invite.id, invite.email);
  await recordAuditEvent(plan.event);
  revalidatePath(plan.path);
  const inviteUrl = `${publicEnv.appOrigin}/accept-invite?token=${invite.token}`;
  return { inviteUrl };
}

export async function revokeInviteAction(formData: FormData): Promise<void> {
  const { userId: actorId } = await requireSuperAdmin();
  const input = inviteInput('inviteId', formData.get('inviteId'), (value) => value.trim(), actorId);
  if (!input) return;
  const { inviteId } = input;
  if (!(await revokeInvite(input))) return;

  const plan = inviteAudit('revoke', actorId, inviteId);
  await recordAuditEvent(plan.event);
  revalidatePath(plan.path);
}
