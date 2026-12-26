'use server';

import { revalidatePath } from 'next/cache';
import SuperTokens from 'supertokens-node';

import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { MAX_NOTE_CHARS, addOrgNote } from '@/app/features/organizations/notes';
import { prepareOrganizationNote } from '@/app/lib/native';

export interface NoteActionResult {
  error?: string;
}

export async function addNoteAction(formData: FormData): Promise<NoteActionResult> {
  const { userId: actorId } = await requireSuperAdmin();

  const note = prepareOrganizationNote(
    formData.get('orgId'),
    formData.get('content'),
    MAX_NOTE_CHARS
  );
  if ('error' in note) return note;

  const { orgId, content, action, targetType, detail } = note;
  const user = await SuperTokens.getUser(actorId);
  const actorEmail = user?.emails[0] ?? actorId;

  await addOrgNote({ orgId, actorId, actorEmail, content });
  await recordAuditEvent({
    action,
    actorId,
    targetType,
    targetId: orgId,
  });
  revalidatePath(detail + orgId);
  return {};
}
