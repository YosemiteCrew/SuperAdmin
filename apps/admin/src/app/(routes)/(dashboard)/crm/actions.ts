'use server';

import { revalidatePath } from 'next/cache';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { isPlunkConfigured, syncContacts } from '@/app/features/crm/plunk';
import { fetchRecipientEmails } from '@/app/features/crm/recipients';
import { recipientsCheckContacts, recipientsComplete, recipientsStartSync } from '@/app/lib/native';

export interface SyncContactsResult {
  synced?: number;
  failed?: number;
  error?: string;
}

export async function syncContactsAction(): Promise<SyncContactsResult> {
  ensureSuperTokensInit();
  const { userId: actorId } = await requireSuperAdmin();

  const start = recipientsStartSync(isPlunkConfigured());
  if ('error' in start) return start;

  let emails: string[];
  try {
    emails = await fetchRecipientEmails(start.audience);
  } catch {
    return recipientsCheckContacts(null);
  }
  const error = recipientsCheckContacts(emails.length);
  if (error) return error;

  const { synced, failed } = await syncContacts(emails);
  const completion = recipientsComplete(actorId, synced, failed);
  await recordAuditEvent(completion.audit);
  revalidatePath(completion.path);
  return completion.result;
}
