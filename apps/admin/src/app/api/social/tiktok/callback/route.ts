import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { publicEnv } from '@/app/config/env.public';
import { recordAuditEvent } from '@/app/features/audit/store';
import { getTikTokConfig } from '@/app/features/social/config';
import { withSuperAdmin } from '@/app/features/social/guard';
import { OAUTH_COOKIE, parseOAuthCookie } from '@/app/features/social/oauthCookie';
import { statesMatch } from '@/app/features/social/pkce';
import { unseal } from '@/app/features/social/secrets';
import { writeConnection } from '@/app/features/social/store';
import { exchangeCode, fetchDisplayName } from '@/app/features/social/tiktok';
import type { TikTokConnection } from '@/app/features/social/types';
import { logger } from '@/app/lib/logger';
import {
  connectionCompletion,
  connectionExpiry,
  connectionLifetime,
  connectionQuery,
} from '@/app/lib/native';

/** Every exit from this route is a browser navigation back to the Social page. */
function backToPanel(
  plan: ReturnType<typeof connectionCompletion>,
  params: Record<string, string>
): NextResponse {
  // NOT request.url: on the Amplify SSR runtime that is the internal origin
  // (http://localhost:3000), so redirecting against it sends the browser to a
  // dead local address. appOrigin is the public origin and is already validated
  // to be https in production.
  const url = new URL('/social', publicEnv.appOrigin);
  Object.entries(params).forEach(([key, value]) => url.searchParams.set(key, value));
  const response = NextResponse.redirect(url);
  // The one-shot PKCE cookie is spent either way — a failed attempt must not
  // leave a replayable verifier behind.
  response.cookies.delete({ name: OAUTH_COOKIE, path: plan.path });
  return response;
}

export function GET(request: NextRequest): Promise<Response> {
  return withSuperAdmin(request, async (actor) => {
    const config = getTikTokConfig();
    const plan = connectionCompletion('tiktok');
    if (!config) return backToPanel(plan, plan.unconfigured);

    const query = request.nextUrl.searchParams;
    const denied = query.get('error');
    if (denied) return backToPanel(plan, { error: denied });

    const code = query.get('code') ?? '';
    const state = query.get('state') ?? '';
    const queryError = connectionQuery(Boolean(code), Boolean(state));
    if (queryError) return backToPanel(plan, { error: queryError });

    const sealed = request.cookies.get(OAUTH_COOKIE)?.value;
    const payload = sealed ? parseOAuthCookie(unseal(sealed, config.tokenKey) ?? '') : null;
    if (!payload || !statesMatch(payload.state, state)) {
      // A mismatch is either a stale tab or a forged callback; both are refused
      // without exchanging the code.
      return backToPanel(plan, plan.mismatch);
    }

    try {
      const tokens = await exchangeCode({
        clientKey: config.clientKey,
        clientSecret: config.clientSecret,
        code,
        redirectUri: config.redirectUri,
        codeVerifier: payload.verifier,
      });

      // A silently re-approved session comes back with zero lifetimes. Storing
      // that yields a connection the panel renders as live while every post
      // fails with "TikTok is not connected", which is a miserable thing to
      // debug - so refuse it here and make the operator authorize properly.
      const lifetimeError =
        connectionLifetime(Number(tokens.expiresIn)) ??
        connectionLifetime(Number(tokens.refreshExpiresIn));
      if (lifetimeError) {
        logger.error('TikTok returned a token with no lifetime', {
          expiresIn: tokens.expiresIn,
          refreshExpiresIn: tokens.refreshExpiresIn,
        });
        return backToPanel(plan, { error: lifetimeError });
      }

      const now = Date.now();
      const displayName = await fetchDisplayName(tokens.accessToken).catch(() => '');
      const connection: TikTokConnection = {
        openId: tokens.openId,
        displayName,
        scope: tokens.scope,
        accessToken: tokens.accessToken,
        refreshToken: tokens.refreshToken,
        expiresAt: connectionExpiry(now, tokens.expiresIn * 1),
        refreshExpiresAt: connectionExpiry(now, tokens.refreshExpiresIn * 1),
        connectedAt: now,
        connectedByEmail: actor.email,
      };
      await writeConnection(config, connection);
      await recordAuditEvent({
        action: plan.action,
        actorId: actor.userId,
        targetType: plan.targetType,
        targetId: `${plan.prefix}${tokens.openId}`,
        targetLabel: displayName ? `${plan.label} @${displayName}` : plan.label,
      });
      return backToPanel(plan, plan.success);
    } catch (error) {
      logger.error(plan.failure, {
        error: error instanceof Error ? error.message : String(error),
      });
      return backToPanel(plan, plan.exchangeError);
    }
  });
}
