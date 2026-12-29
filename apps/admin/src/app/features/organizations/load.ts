import 'server-only';

import { headers } from 'next/headers';

import { type ApiEnvironment, apiBaseUrl } from '@/app/config/apiEnvironment';
import { businessLoadConfig, businessLoadMessage, businessLoadResult } from '@/app/lib/native';

import { DEMO_ORGANIZATIONS } from './demo';
import { listOrganizations } from './services/organizationsService';
import type { SuperAdminOrganization } from './types';

export function buildLoadErrorMessage(
  baseUrl: string,
  environment: ApiEnvironment,
  detail?: string
): string {
  return businessLoadMessage(baseUrl, environment, detail);
}

/**
 * Lists businesses from one platform backend with the admin's own session
 * cookie. A failure is returned, not thrown, so each page can say which
 * backend could not be reached and still render.
 */
export async function loadOrganizations(
  demo: boolean,
  environment: ApiEnvironment
): Promise<{
  organizations: SuperAdminOrganization[];
  loadError: boolean;
  loadErrorDetail?: string;
}> {
  if (demo) return businessLoadResult(false, DEMO_ORGANIZATIONS);
  try {
    const cookie = (await headers()).get('cookie');
    const config = businessLoadConfig(cookie, apiBaseUrl(environment));
    return businessLoadResult(false, await listOrganizations(config));
  } catch (error) {
    return businessLoadResult(true, error instanceof Error ? error.message : String(error));
  }
}
