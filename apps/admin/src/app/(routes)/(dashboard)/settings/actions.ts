'use server';

import { revalidatePath } from 'next/cache';
import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import SuperTokens from 'supertokens-node';
import EmailPasswordNode from 'supertokens-node/recipe/emailpassword';
import SessionNode from 'supertokens-node/recipe/session';

import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { isValidEmail } from '@/app/features/settings/email';
import {
  clearSettingsSession,
  settingsEmail,
  settingsOutcome,
  settingsUpdate,
} from '@/app/lib/native';

export async function signOutEverywhereAction() {
  const { userId } = await requireSuperAdmin();
  await SessionNode.revokeAllSessionsForUser(userId);
  const cookieStore = await cookies();
  const path = clearSettingsSession((name) => cookieStore.delete(name));
  redirect(path);
}

export interface ChangeEmailResult {
  ok: boolean;
  message: string;
}

/**
 * Changes the signed-in admin's OWN sign-in email. The target is always the
 * caller's own session user — never an id from input — so it cannot be used to
 * change anyone else's email. The new address is left unverified by SuperTokens.
 */
export async function changeEmailAction(rawEmail: string): Promise<ChangeEmailResult> {
  const { userId } = await requireSuperAdmin();

  const address = settingsEmail(rawEmail, (value) => value.trim().toLowerCase(), isValidEmail);
  if ('ok' in address) return address;

  const user = await SuperTokens.getUser(userId);
  const update = settingsUpdate(
    address.email,
    (recipe) => user?.loginMethods.find((method) => method.recipeId === recipe),
    (method) => method.email?.toLowerCase()
  );
  if ('ok' in update) return update;

  const result = await EmailPasswordNode.updateEmailOrPassword(update);
  const plan = settingsOutcome((status) => result.status === status, userId, address.email);
  if ('audit' in plan) {
    await recordAuditEvent(plan.audit);
    revalidatePath(plan.path);
  }
  return plan.result;
}
