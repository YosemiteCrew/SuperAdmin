import 'server-only';
import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import SuperTokens from 'supertokens-node';
import EmailPasswordNode from 'supertokens-node/recipe/emailpassword';
import EmailVerificationNode from 'supertokens-node/recipe/emailverification';
import SessionNode from 'supertokens-node/recipe/session';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';
import MultiFactorAuthNode from 'supertokens-node/recipe/multifactorauth';
import OpenIdNode from 'supertokens-node/recipe/openid';
import TOTPNode from 'supertokens-node/recipe/totp';
import { TypeInput } from 'supertokens-node/types';
import { getSSRSession } from 'supertokens-node/nextjs';

import { DEFAULT_TENANT_ID, SIGN_IN_AGAIN_PARAM, SUPERADMIN_ROLE } from '@/app/constants';
import {
  accountState,
  isMfaComplete,
  inviteReturnTo,
  panelAccess,
  panelRole,
  panelSession,
} from '@/app/lib/native';
import { hasVerifiedBootstrapEmail } from '@/app/features/users/bootstrap';

import { appInfo } from './appInfo';
import { serverEnv } from './env.server';

async function touchLastSignIn(userId: string): Promise<void> {
  try {
    await UserMetadataNode.updateUserMetadata(userId, {
      lastSignInAt: Date.now(),
    });
  } catch {
    /* non-blocking — auth must still succeed if metadata write fails */
  }
}

async function accountDisabled(
  userId: string,
  scope: 'signin' | 'page' | 'mutation'
): Promise<boolean> {
  const read = async (retried: boolean) => {
    try {
      const { metadata } = await UserMetadataNode.getUserMetadata(userId);
      return accountState(scope, metadata, retried);
    } catch {
      return accountState(scope, null, retried);
    }
  };
  const state = await read(false);
  return (state === 'retry' ? await read(true) : state) !== 'active';
}

export const backendConfig = (): TypeInput => {
  return {
    framework: 'custom',
    supertokens: {
      connectionURI: serverEnv.supertokensConnectionUri,
      apiKey: serverEnv.supertokensApiKey,
    },
    appInfo,
    recipeList: [
      EmailPasswordNode.init({
        override: {
          functions: (originalImplementation) => ({
            ...originalImplementation,
            // Block sign-in for disabled accounts. Returning before a session is
            // created (and only after the password check passes) avoids both a
            // lingering session and account enumeration.
            signIn: async (input) => {
              const response = await originalImplementation.signIn(input);
              if (response.status === 'OK' && (await accountDisabled(response.user.id, 'signin'))) {
                return { status: 'WRONG_CREDENTIALS_ERROR' };
              }
              return response;
            },
          }),
          apis: (originalImplementation) => ({
            ...originalImplementation,
            // Public self-registration is disabled. This is an internal
            // super-admin panel; accounts are provisioned out-of-band.
            signUpPOST: undefined,
            // Serves both the current and the legacy email-exists route.
            emailExistsGET: undefined,
            // Password reset is turned off for this panel.
            generatePasswordResetTokenPOST: undefined,
            passwordResetPOST: undefined,
            signInPOST: async (input) => {
              if (!originalImplementation.signInPOST) {
                throw new Error('signInPOST is disabled');
              }
              const response = await originalImplementation.signInPOST(input);
              if (response.status === 'OK') {
                await touchLastSignIn(response.user.id);
              }
              return response;
            },
          }),
        },
      }),
      // OPTIONAL mode: surfaces verification status for admin management without
      // gating sign-in (existing users aren't forced to verify retroactively).
      EmailVerificationNode.init({ mode: 'OPTIONAL' }),
      SessionNode.init(),
      UserMetadataNode.init(),
      UserRolesNode.init(),
      TOTPNode.init(),
      MultiFactorAuthNode.init({
        firstFactors: [MultiFactorAuthNode.FactorIds.EMAILPASSWORD],
        override: {
          functions: (originalImplementation) => ({
            ...originalImplementation,
            getMFARequirementsForAuth: async () => [MultiFactorAuthNode.FactorIds.TOTP],
          }),
        },
      }),
    ],
    isInServerlessEnv: true,
  };
};

let initialized = false;

export function ensureSuperTokensInit() {
  if (!initialized) {
    SuperTokens.init(backendConfig());
    initialized = true;
  }
}

async function grantSuperAdmin(userId: string): Promise<void> {
  await UserRolesNode.createNewRoleOrAddPermissions(SUPERADMIN_ROLE, []);
  await UserRolesNode.addRoleToUser(DEFAULT_TENANT_ID, userId, SUPERADMIN_ROLE);
}

/**
 * Whether a user holds the super-admin role, granting it on a first sign-in by an
 * account with a confirmed email on the bootstrap allowlist. Exported for callers
 * that must answer with a status code instead of a redirect (API route handlers) —
 * page code should use {@link assertSuperAdmin} or {@link requireSuperAdmin}.
 */
export async function isSuperAdminUser(userId: string): Promise<boolean> {
  const { roles } = await UserRolesNode.getRolesForUser(DEFAULT_TENANT_ID, userId);
  const role = panelRole({ stage: 'assigned', held: roles.includes(SUPERADMIN_ROLE) });
  if (role === 'confirmed') return true;
  if (role !== 'lookup') return false;

  const verified = hasVerifiedBootstrapEmail(await SuperTokens.getUser(userId));
  if (panelRole({ stage: 'bootstrap', verified }) !== 'grant') return false;
  await grantSuperAdmin(userId);
  return true;
}

/** Whether the session was started on this panel. */
export async function isPanelSession(payload: Record<string, unknown>): Promise<boolean> {
  const { issuer } = await OpenIdNode.getOpenIdDiscoveryConfiguration();
  return payload.iss === issuer;
}

function redirectToSignIn(retry: boolean, returnTo?: string): never {
  const query = new URLSearchParams();
  if (retry) query.set(SIGN_IN_AGAIN_PARAM, '1');
  const safeReturnTo = inviteReturnTo(returnTo);
  if (safeReturnTo) query.set('returnTo', safeReturnTo);
  redirect(query.size > 0 ? `/auth?${query.toString()}` : '/auth');
}

export async function getAuthenticatedSession(
  returnTo?: string
): Promise<{ userId: string; mfaComplete: boolean }> {
  ensureSuperTokensInit();
  const cookieStore = await cookies();
  const cookieArray = cookieStore.getAll().map(({ name, value }) => ({ name, value }));
  const { accessTokenPayload, hasToken, error } = await getSSRSession(cookieArray);
  const session = panelSession({
    stage: 'session',
    present: Boolean(hasToken),
    failed: Boolean(error),
    payload: Boolean(accessTokenPayload),
  });
  if (session !== 'readSubject' || !accessTokenPayload) {
    redirectToSignIn(session !== 'signIn', returnTo);
  }

  const valid = typeof accessTokenPayload.sub === 'string';
  const subject = panelSession({ stage: 'subject', valid });
  if (subject !== 'checkOrigin') redirectToSignIn(true, returnTo);

  const matched = await isPanelSession(accessTokenPayload);
  if (panelSession({ stage: 'origin', matched }) !== 'readFactors') {
    redirectToSignIn(true, returnTo);
  }
  const userId = accessTokenPayload.sub;
  if (typeof userId !== 'string') redirectToSignIn(true, returnTo);
  return { userId, mfaComplete: isMfaComplete(accessTokenPayload) };
}

export async function assertSuperAdmin(userId: string): Promise<void> {
  ensureSuperTokensInit();
  const step = panelAccess({ stage: 'role', confirmed: await isSuperAdminUser(userId) });
  if (step.kind === 'redirect' && step.path === '/forbidden') redirect('/forbidden');
  if (step.kind !== 'checkAccount') throw new Error('Unexpected role decision');
}

export function isDisabledOrUnknown(userId: string): Promise<boolean> {
  return accountDisabled(userId, 'mutation');
}

export async function requireSuperAdmin(
  access: 'mutation' | 'page' = 'mutation'
): Promise<{ userId: string }> {
  const { userId, mfaComplete } = await getAuthenticatedSession();
  const factors = panelAccess({ stage: 'factors', complete: mfaComplete });
  if (factors.kind === 'redirect' && factors.path === '/auth/mfa/totp') redirect('/auth/mfa/totp');
  if (factors.kind !== 'checkRole') throw new Error('Unexpected factor decision');

  await assertSuperAdmin(userId);
  const blocked = await accountDisabled(userId, access);
  const account = panelAccess({ stage: 'account', blocked });
  if (account.kind === 'allow') return { userId };
  if (account.kind !== 'revokeAndRetry') throw new Error('Unexpected account decision');
  try {
    await SessionNode.revokeAllSessionsForUser(userId);
  } catch {
    /* best-effort; the redirect below still denies access */
  }
  redirect(`/auth?${SIGN_IN_AGAIN_PARAM}=1`);
}
