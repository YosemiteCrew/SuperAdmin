'use server';

import { redirect } from 'next/navigation';
import SuperTokens from 'supertokens-node';
import TotpNode from 'supertokens-node/recipe/totp';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import {
  ensureSuperTokensInit,
  getAuthenticatedSession,
  isDisabledOrUnknown,
} from '@/app/config/backend';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { recordAuditEvent } from '@/app/features/audit/store';
import { getInviteByToken, markInviteUsed, releaseInvite } from '@/app/features/invites/store';
import { inviteStatus } from '@/app/features/invites/types';
import {
  inviteAccess,
  inviteAudit,
  inviteGrantError,
  inviteInput,
  inviteRecipient,
  inviteStatusError,
} from '@/app/lib/native';

export interface AcceptInviteResult {
  error?: string;
}

async function claimForAccount(
  token: string,
  usedBy: string,
  usedByEmail: string
): Promise<AcceptInviteResult | null> {
  if (await markInviteUsed({ token, usedBy, usedByEmail })) return null;
  const latest = await getInviteByToken(token);
  return inviteStatusError(latest ? inviteStatus(latest) : null, true);
}

export async function acceptInviteAction(formData: FormData): Promise<AcceptInviteResult> {
  ensureSuperTokensInit();
  const input = inviteInput(
    'token',
    formData.get('token'),
    (value) => value.trim(),
    encodeURIComponent
  );
  if ('error' in input) return input;
  const { token, returnTo } = input;
  const { userId, mfaComplete } = await getAuthenticatedSession(returnTo);

  const invite = await getInviteByToken(token);
  if (!invite) return inviteStatusError(null, false);
  const unavailable = inviteStatusError(inviteStatus(invite), false);
  if (unavailable) return unavailable;

  const user = await SuperTokens.getUser(userId);
  const recipient = inviteRecipient(
    user?.emails[0] || '',
    (value) => value.trim().toLowerCase(),
    () => invite.email
  );
  if ('error' in recipient) return recipient;

  const disabled = await isDisabledOrUnknown(userId);
  const access = inviteAccess(Boolean(disabled), Boolean(mfaComplete));
  if (access === 'devices') {
    const enrolled = await hasEnrolledSecondFactor(userId);
    const decision = inviteAccess(Boolean(disabled), Boolean(mfaComplete), enrolled);
    if (decision !== 'claim') return decision;
  } else if (access !== 'claim') {
    return access;
  }

  const failureToClaim = await claimForAccount(token, userId, recipient.usedByEmail);
  if (failureToClaim) return failureToClaim;

  const grant = await UserRolesNode.addRoleToUser(DEFAULT_TENANT_ID, userId, SUPERADMIN_ROLE);
  const failure = inviteGrantError(grant.status);
  if (failure) {
    await releaseInvite({ token, usedBy: userId });
    throw new Error(failure);
  }
  const plan = inviteAudit('use', userId, invite.id);
  await recordAuditEvent(plan.event);
  redirect(plan.path);
}

async function hasEnrolledSecondFactor(userId: string): Promise<boolean> {
  try {
    const { devices } = await TotpNode.listDevices(userId);
    return devices.some((device) => device.verified);
  } catch {
    return true;
  }
}
