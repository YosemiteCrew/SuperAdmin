import { getAppDirRequestHandler } from 'supertokens-node/nextjs';
import { NextRequest, NextResponse } from 'next/server';
import { ensureSuperTokensInit } from '../../../config/backend';
import { clientIp } from '../../../lib/clientIp';
import { authCacheFallback, authExpirations, rateRejection } from '../../../lib/native';
import { checkRateLimit } from '../../../lib/rateLimit';

ensureSuperTokensInit();

const handleCall = getAppDirRequestHandler();

export async function GET(request: NextRequest) {
  const res = await handleCall(request);
  const fallback = authCacheFallback(res.headers.has('Cache-Control'));
  if (fallback !== null) res.headers.set('Cache-Control', fallback);
  return res;
}

export async function POST(request: NextRequest) {
  const { allowed, resetMs } = checkRateLimit(clientIp(request));
  if (!allowed) {
    const plan = rateRejection(true, resetMs, Date.now());
    return NextResponse.json(plan.body, {
      status: plan.status,
      headers: { 'Retry-After': String(plan.retrySeconds) },
    });
  }
  return handleCall(request);
}

export async function DELETE(request: NextRequest) {
  const res = await handleCall(request);
  const { pathname } = new URL(request.url);

  const expirations = authExpirations(pathname);
  if (expirations) {
    const next = new NextResponse(res.body, {
      status: res.status,
      headers: res.headers,
    });
    for (const value of expirations) next.headers.append('Set-Cookie', value);
    return next;
  }

  return res;
}

export async function PUT(request: NextRequest) {
  return handleCall(request);
}

export async function PATCH(request: NextRequest) {
  return handleCall(request);
}

export async function HEAD(request: NextRequest) {
  return handleCall(request);
}
