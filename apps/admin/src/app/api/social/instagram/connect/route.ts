import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { getInstagramConfig, missingInstagramEnv } from '@/app/features/social/config';
import { isSameOrigin, withSuperAdmin } from '@/app/features/social/guard';
import { buildAuthorizeUrl } from '@/app/features/social/instagram';
import { INSTAGRAM_OAUTH_COOKIE, OAUTH_COOKIE_MAX_AGE } from '@/app/features/social/oauthCookie';
import { createOAuthState } from '@/app/features/social/pkce';
import { seal } from '@/app/features/social/secrets';
import { connectionStart } from '@/app/lib/native';

/**
 * Starts the Instagram business-login flow. POST only, from the connect button,
 * so a link or prefetch cannot start it. It answers with the provider URL rather
 * than a redirect, because the page's form-action policy blocks a form that
 * redirects off-site.
 */
export function POST(request: NextRequest): Promise<Response> {
  const plan = connectionStart('instagram', isSameOrigin(request));
  if ('error' in plan) {
    return Promise.resolve(NextResponse.json({ error: plan.error }, { status: plan.status }));
  }

  return withSuperAdmin(request, async () => {
    const config = getInstagramConfig();
    if (!config || plan.pkce) {
      return NextResponse.json(
        { error: plan.unavailable, missing: missingInstagramEnv() },
        { status: plan.status }
      );
    }

    const state = createOAuthState();
    const response = NextResponse.json({
      authorizeUrl: buildAuthorizeUrl({
        appId: config.appId,
        redirectUri: config.redirectUri,
        state,
      }),
    });
    response.cookies.set(INSTAGRAM_OAUTH_COOKIE, seal(JSON.stringify({ state }), config.tokenKey), {
      ...plan.cookie,
      maxAge: OAUTH_COOKIE_MAX_AGE,
    });
    return response;
  });
}
