import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { getTikTokConfig, missingTikTokEnv } from '@/app/features/social/config';
import { isSameOrigin, withSuperAdmin } from '@/app/features/social/guard';
import { OAUTH_COOKIE, OAUTH_COOKIE_MAX_AGE } from '@/app/features/social/oauthCookie';
import { createOAuthState, createPkcePair } from '@/app/features/social/pkce';
import { seal } from '@/app/features/social/secrets';
import { buildAuthorizeUrl } from '@/app/features/social/tiktok';
import { connectionStart } from '@/app/lib/native';

/**
 * Starts the TikTok authorization flow. The PKCE verifier cannot live in process
 * memory — the panel runs in serverless mode, so the callback may be served by a
 * different instance — so it rides along in a sealed, httpOnly cookie instead.
 * POST only, from the connect button, so a link or prefetch cannot start it. It
 * answers with the provider URL rather than a redirect, because the page's
 * form-action policy blocks a form that redirects off-site.
 */
export function POST(request: NextRequest): Promise<Response> {
  const plan = connectionStart('tiktok', isSameOrigin(request));
  if ('error' in plan) {
    return Promise.resolve(NextResponse.json({ error: plan.error }, { status: plan.status }));
  }

  return withSuperAdmin(request, async () => {
    const config = getTikTokConfig();
    if (!config || !plan.pkce) {
      return NextResponse.json(
        { error: plan.unavailable, missing: missingTikTokEnv() },
        { status: plan.status }
      );
    }

    const { verifier, challenge } = createPkcePair();
    const state = createOAuthState();

    const response = NextResponse.json({
      authorizeUrl: buildAuthorizeUrl({
        clientKey: config.clientKey,
        redirectUri: config.redirectUri,
        state,
        codeChallenge: challenge,
      }),
    });
    response.cookies.set(OAUTH_COOKIE, seal(JSON.stringify({ state, verifier }), config.tokenKey), {
      ...plan.cookie,
      maxAge: OAUTH_COOKIE_MAX_AGE,
    });
    return response;
  });
}
