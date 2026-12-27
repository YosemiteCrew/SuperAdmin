'use server';

import { revalidatePath } from 'next/cache';
import { redirect } from 'next/navigation';
import supertokens from 'supertokens-node';

import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { isBootstrapAdmin } from '@/app/features/users/bootstrap';
import { usersToCsv, type UserCsvRow } from '@/app/features/users/usersCsv';
import { userExportPage, userExportRow } from '@/app/lib/native';

export async function deleteUserAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();

  const userId = formData.get('userId');
  if (typeof userId !== 'string' || userId.length === 0) return;
  if (userId === actorId || (await isBootstrapAdmin(userId))) return;

  let targetLabel: string | undefined;
  let targetMissing = false;
  try {
    const target = await supertokens.getUser(userId);
    targetMissing = target === undefined;
    targetLabel = target?.emails[0];
  } catch {
    /* labelling is best-effort */
  }
  if (targetMissing) {
    revalidatePath('/users');
    redirect('/users');
  }

  await supertokens.deleteUser(userId);
  await recordAuditEvent({
    action: 'user.delete',
    actorId,
    targetType: 'user',
    targetId: userId,
    targetLabel,
  });
  revalidatePath('/users');
  redirect('/users');
}

/** Paginates through every user and returns the full list as a CSV string. */
export async function exportUsersAction(): Promise<string> {
  await requireSuperAdmin();

  const rows: UserCsvRow[] = [];
  let cursor: string | undefined;
  let pages = 0;
  let page = userExportPage(pages, false);
  while (page) {
    const { users, nextPaginationToken } = await supertokens.getUsersNewestFirst({
      ...page,
      paginationToken: cursor,
    });
    for (const user of users) rows.push(userExportRow(user, Date));
    cursor = nextPaginationToken;
    pages += 1;
    page = userExportPage(pages, Boolean(cursor));
  }

  return usersToCsv(rows);
}
