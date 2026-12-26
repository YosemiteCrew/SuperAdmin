import { NextResponse } from 'next/server';
import { serverEnv } from '@/app/config/env.server';
import { buildSigningKeyJwks } from '@/app/features/ap/sign';
import { apSigningKey } from '@/app/lib/native';

/**
 * Returns the RSA public key(s) used to verify AP license JWTs, as a JWK Set.
 * Instances should fetch this once per day and pick the key by `kid`.
 *
 * GET /ap/signing-key.json
 */
export async function GET(): Promise<NextResponse> {
  const privateKey = serverEnv.apSigningKey ?? '';
  const plan = apSigningKey(Boolean(privateKey));
  if (plan.action === 'unavailable') {
    return NextResponse.json({ error: plan.error }, { status: plan.status });
  }

  const jwks = buildSigningKeyJwks(privateKey, serverEnv.apSigningKeyId);
  return NextResponse.json(jwks, { headers: plan.headers });
}
