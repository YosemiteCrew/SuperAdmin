import { NextResponse } from 'next/server';
import type { NextRequest } from 'next/server';
import { prisma } from '@superadmin/database';
import { authenticateLicenseToken } from '@/app/features/ap/authenticate';
import { rateLimitResponse } from '@/app/lib/rateLimit';
import { directoryLicenses, directoryListings, directoryResult } from '@/app/lib/native';

export async function GET(request: NextRequest): Promise<NextResponse> {
  const limited = rateLimitResponse(request, 'directory:read');
  if (limited) return limited;

  const auth = await authenticateLicenseToken(request.headers.get('authorization'));
  if (!auth.ok) {
    return NextResponse.json({ error: auth.error }, { status: auth.status });
  }

  const licenses = await prisma.aPLicenseToken.findMany(directoryLicenses(new Date()));
  const rows = await prisma.aPDirectoryListing.findMany(directoryListings(licenses));
  const result = directoryResult(rows);
  return NextResponse.json(result.body, result.init);
}
