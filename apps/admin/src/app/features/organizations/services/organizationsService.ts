import 'server-only';

import { businessRequest } from '@/app/lib/native';
import { httpClient } from '@/app/services/http/client';

import type {
  OrganizationStatusPatch,
  SuperAdminOrganization,
  SuperAdminOrganizationDetail,
  SuperAdminOrganizationMember,
} from '../types';

type OrganizationRequestConfig = {
  headers?: Record<string, string>;
  signal?: AbortSignal;
  /** Targets a specific platform backend; omit for the default one. */
  baseUrl?: string;
};

type BusinessResults = {
  list: SuperAdminOrganization[];
  detail: SuperAdminOrganizationDetail;
  members: SuperAdminOrganizationMember[];
  update: void;
};

function request<K extends keyof BusinessResults>(
  operation: K,
  requestConfig?: OrganizationRequestConfig,
  id?: string,
  patch?: OrganizationStatusPatch
): Promise<BusinessResults[K]>;
async function request(
  operation: keyof BusinessResults,
  requestConfig?: OrganizationRequestConfig,
  id?: string,
  patch?: OrganizationStatusPatch
): Promise<unknown> {
  const plan = businessRequest(operation, id);
  if (plan.method === 'patch') {
    await httpClient.patch(plan.path, patch, requestConfig);
    return;
  }

  const { data } = await httpClient.get<Record<typeof plan.field, unknown>>(
    plan.path,
    plan.copyConfig ? { ...requestConfig } : requestConfig
  );
  const value = data[plan.field];
  return plan.emptyList ? (value ?? []) : value;
}

export function listOrganizations(
  requestConfig?: OrganizationRequestConfig
): Promise<SuperAdminOrganization[]> {
  return request('list', requestConfig);
}

export function getOrganization(
  id: string,
  requestConfig?: OrganizationRequestConfig
): Promise<SuperAdminOrganizationDetail> {
  return request('detail', requestConfig, id);
}

export function updateOrganization(
  id: string,
  patch: OrganizationStatusPatch,
  requestConfig?: OrganizationRequestConfig
): Promise<void> {
  return request('update', requestConfig, id, patch);
}

export function listOrganizationMembers(
  id: string,
  requestConfig?: OrganizationRequestConfig
): Promise<SuperAdminOrganizationMember[]> {
  return request('members', requestConfig, id);
}
