'use server';

import { revalidatePath } from 'next/cache';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import {
  isRequestStatus,
  setRequestStatus,
  type RequestStatus,
} from '@/app/features/contact/store';
import { contactStatusPlan } from '@/app/lib/native';

export interface UpdateStatusResult {
  error?: string;
  status?: string;
  /** Set alongside a stale-write error so the UI can reset to the real value. */
  currentStatus?: RequestStatus;
}

/**
 * `expectedStatus` is the status the operator's page showed before they
 * picked a new one. `setRequestStatus` only writes when that still matches
 * the persisted row, so a page left open while another admin actions the same
 * request cannot silently overwrite that decision.
 */
export async function updateRequestStatusAction(formData: FormData): Promise<UpdateStatusResult> {
  ensureSuperTokensInit();
  const { userId: actorId } = await requireSuperAdmin();

  const plan = contactStatusPlan(
    formData.get('requestId'),
    formData.get('status'),
    formData.get('expectedStatus'),
    actorId,
    isRequestStatus
  );
  if ('error' in plan) return plan;

  const { status } = plan.input;
  const result = await setRequestStatus(plan.input);
  if (!result.ok) {
    revalidatePath(plan.path);
    return {
      error: plan.conflict,
      currentStatus: result.currentStatus ?? undefined,
    };
  }

  await recordAuditEvent(plan.audit);
  revalidatePath(plan.path);
  return { status };
}
