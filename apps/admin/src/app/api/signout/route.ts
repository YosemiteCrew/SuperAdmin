import { NextRequest, NextResponse } from 'next/server';

import { isSameOrigin } from '@/app/features/social/guard';
import { signoutResponse } from '@/app/lib/native';

export async function POST(request: NextRequest) {
  return signoutResponse<NextResponse>(
    isSameOrigin(request),
    process.env.NODE_ENV === 'production',
    (status, error) => NextResponse.json({ error }, { status }),
    () => NextResponse.redirect(new URL('/auth', request.url)),
    (response, name, value) => response.headers.append(name, value)
  );
}
