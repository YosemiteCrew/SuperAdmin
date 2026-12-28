'use server';

import { revalidatePath } from 'next/cache';

import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { createDataRequest, updateDataRequestStatus } from '@/app/features/dataRequests/store';
import { isValidEmail } from '@/app/features/settings/email';
import { finishRequestWrite, prepareRequestCreation, prepareRequestUpdate } from '@/app/lib/native';

export type ActionResult = { ok: true } | { ok: false; error: string };

export async function logDataRequestAction(formData: FormData): Promise<ActionResult> {
  const { userId } = await requireSuperAdmin();
  const plan = prepareRequestCreation(formData, Date, isValidEmail);
  if (!plan.ok) return plan;

  const { type } = plan.input;
  const request = await createDataRequest(plan.input);
  const next = finishRequestWrite('create', true, userId, request.id, type);
  if (next.audit) await recordAuditEvent(next.audit);
  revalidatePath(next.path);
  return next.result;
}

export async function updateDataRequestStatusAction(formData: FormData): Promise<ActionResult> {
  const { userId } = await requireSuperAdmin();
  const plan = prepareRequestUpdate(formData, userId);
  if (!plan.ok) return plan;

  const { id, status } = plan.input;
  const result = await updateDataRequestStatus(plan.input);
  const next = finishRequestWrite('update', Boolean(result.ok), userId, id, status);
  if (next.audit) await recordAuditEvent(next.audit);
  revalidatePath(next.path);
  return next.result;
}
