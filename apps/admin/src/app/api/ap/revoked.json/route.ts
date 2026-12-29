import { NextResponse } from 'next/server';
import { prisma } from '@superadmin/database';
import { apRevocations, apRevokedIds } from '@/app/lib/native';

/**
 * Returns a JSON array of revoked token IDs (jti values).
 * This endpoint is public — no auth required — so any federated instance can
 * validate inbound AP requests against the current revocation list.
 */
export async function GET(): Promise<NextResponse> {
  const { query, headers } = apRevocations();
  const rows = await prisma.aPLicenseToken.findMany(query);
  return NextResponse.json(apRevokedIds(rows), { headers });
}
