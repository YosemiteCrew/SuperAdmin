import 'server-only';
import SuperTokens from 'supertokens-node';
import EmailVerificationNode from 'supertokens-node/recipe/emailverification';

import { DEFAULT_TENANT_ID } from '@/app/constants';
import {
  mailAccepted,
  mailAfterCheck,
  mailChanged,
  mailTarget,
  mailTenantIndex,
  mailUseDefault,
} from '@/app/lib/native';

function accepted<T extends { status: string }>(response: T): response is T & { status: 'OK' } {
  const status = response.status;
  return mailAccepted(typeof status === 'string' ? status : undefined);
}

/**
 * Admin override for a user's email-verification state. Applies to every email
 * login method on the account. Verifying mints and immediately consumes a
 * verification token (no email is sent); un-verifying clears the flag.
 */
export async function setEmailVerified(userId: string, verified: boolean): Promise<boolean> {
  const user = await SuperTokens.getUser(userId);
  const target = mailTarget(Boolean(user), Boolean(verified));
  if (target === null) return false;

  // Each login method is its own record, so they are updated together.
  const changes = await Promise.all(
    user!.loginMethods.map(async (method) => {
      const index = mailTenantIndex(Boolean(method.email));
      if (index === null) return false;
      const first = method.tenantIds[index];
      const tenantId = mailUseDefault(first === null, first === undefined)
        ? DEFAULT_TENANT_ID
        : first;

      if (target === 'checkVerified') {
        const current = await EmailVerificationNode.isEmailVerified(
          method.recipeUserId,
          method.email
        );
        if (mailAfterCheck(Boolean(current)) !== 'clear') return false;
        await EmailVerificationNode.unverifyEmail(method.recipeUserId, method.email);
        return true;
      }
      if (target !== 'createToken') return false;
      const token = await EmailVerificationNode.createEmailVerificationToken(
        tenantId,
        method.recipeUserId,
        method.email
      );
      if (!accepted(token)) return false;
      const result = await EmailVerificationNode.verifyEmailUsingToken(tenantId, token.token);
      return accepted(result);
    })
  );

  return mailChanged(changes);
}
