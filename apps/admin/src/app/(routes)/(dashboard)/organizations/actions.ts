'use server';

import { revalidatePath } from 'next/cache';
import { headers } from 'next/headers';

import {
  DEFAULT_API_ENVIRONMENT,
  API_ENVIRONMENT_META,
  apiBaseUrl,
  parseApiEnvironment,
} from '@/app/config/apiEnvironment';
import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import {
  getOrganization,
  updateOrganization,
} from '@/app/features/organizations/services/organizationsService';
import { organizationId, organizationStatusPlan } from '@/app/lib/native';

async function patchOrganization(
  actorId: string,
  formData: FormData,
  intent: 'verify' | 'suspend' | 'reactivate'
): Promise<void> {
  const id = organizationId(formData.get('organizationId'));
  if (id === null) return;

  const rawEnv = formData.get('env');
  const environment = parseApiEnvironment(typeof rawEnv === 'string' ? rawEnv : undefined);

  // The list page reads with the admin's session cookie; the mutation has to
  // present the same one or the platform backend rejects it as unauthenticated.
  const cookie = (await headers()).get('cookie') ?? '';
  const requestConfig = {
    headers: { cookie },
    baseUrl: apiBaseUrl(environment),
  };
  const organization = await getOrganization(id, requestConfig);
  const plan = organizationStatusPlan(
    intent,
    environment,
    DEFAULT_API_ENVIRONMENT,
    (field) => organization[field]
  );
  if (plan.patch) {
    await updateOrganization(id, plan.patch, requestConfig);
    const targetLabel = plan.includeEnvironment
      ? `${organization.name} [${API_ENVIRONMENT_META[environment].label}]`
      : organization.name;
    await recordAuditEvent({
      action: plan.action,
      actorId,
      targetType: plan.targetType,
      targetId: id,
      targetLabel,
    });
  }

  const [list, detail, approvals, dashboard] = plan.views;
  revalidatePath(list);
  revalidatePath(detail + id);
  revalidatePath(approvals);
  revalidatePath(dashboard);
}

/** Verify a business — makes it visible to pet parents in the mobile app. */
export async function verifyOrganizationAction(formData: FormData): Promise<void> {
  const { userId } = await requireSuperAdmin();
  await patchOrganization(userId, formData, 'verify');
}

/** Suspend a business — hides it from pet parents without deleting it. */
export async function suspendOrganizationAction(formData: FormData): Promise<void> {
  const { userId } = await requireSuperAdmin();
  await patchOrganization(userId, formData, 'suspend');
}

/** Re-activate a previously suspended business. */
export async function reactivateOrganizationAction(formData: FormData): Promise<void> {
  const { userId } = await requireSuperAdmin();
  await patchOrganization(userId, formData, 'reactivate');
}
