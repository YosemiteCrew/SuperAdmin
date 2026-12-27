import 'server-only';

import { headers } from 'next/headers';

import { apiBaseUrl, parseApiEnvironment } from '@/app/config/apiEnvironment';
import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { businessLoadConfig } from '@/app/lib/native';

import { getOrganization } from './services/organizationsService';

export async function getOrganizationMetadataName(
  id: string,
  environment: string | undefined
): Promise<string | null> {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');
  const cookie = (await headers()).get('cookie');
  try {
    const organization = await getOrganization(
      id,
      businessLoadConfig(cookie, apiBaseUrl(parseApiEnvironment(environment)))
    );
    return organization.name;
  } catch {
    return null;
  }
}
