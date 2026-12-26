import { NextRequest, NextResponse } from 'next/server';

import { isSameOrigin } from '@/app/features/social/guard';
import { signoutResponse } from '@/app/lib/native';

const isProd = process.env.NODE_ENV === 'production';

export async function POST(request: NextRequest) {
  return signoutResponse<NextResponse>(
    isSameOrigin(request),
    isProd,
    (status, error) => NextResponse.json({ error }, { status }),
    () => NextResponse.redirect(new URL('/auth', request.url)),
    (response, name, value) => response.headers.append(name, value)
  );
}
