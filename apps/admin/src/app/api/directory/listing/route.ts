import { NextResponse } from 'next/server';
import type { NextRequest } from 'next/server';
import { prisma } from '@superadmin/database';
import { authenticateLicenseToken } from '@/app/features/ap/authenticate';
import { rateLimitResponse } from '@/app/lib/rateLimit';
import {
  directoryConflict,
  directoryInvalidJson,
  directoryListing,
  directoryOwner,
} from '@/app/lib/native';

export async function PUT(request: NextRequest): Promise<NextResponse> {
  const limited = rateLimitResponse(request, 'directory:listing');
  if (limited) return limited;

  const auth = await authenticateLicenseToken(request.headers.get('authorization'));
  if (!auth.ok) {
    return NextResponse.json({ error: auth.error }, { status: auth.status });
  }

  const orgId = String(auth.claims.orgId);
  const domain = String(auth.claims.instanceDomain);
  let body: unknown;
  try {
    body = await request.json();
  } catch {
    const invalid = directoryInvalidJson();
    return NextResponse.json(invalid.body, invalid.init);
  }

  const plan = directoryListing(body, orgId, domain, (uri) => new URL(uri));
  if ('init' in plan) return NextResponse.json(plan.body, plan.init);
  if ('unlist' in plan) {
    await prisma.aPDirectoryListing.updateMany(plan.unlist);
    return NextResponse.json(plan.body);
  }

  const clash = await prisma.aPDirectoryListing.findUnique(plan.lookup);
  const denied = directoryOwner(clash, orgId);
  if (denied) return NextResponse.json(denied.body, denied.init);

  try {
    await prisma.aPDirectoryListing.upsert(plan.write);
  } catch (error) {
    const conflict = directoryConflict(error);
    if (!conflict) throw error;
    return NextResponse.json(conflict.body, conflict.init);
  }
  return NextResponse.json(plan.body);
}
