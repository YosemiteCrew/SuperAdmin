'use server';

import { requireSuperAdmin } from '@/app/config/backend';
import { revokeAdminRole } from '@/app/features/users/actionEffects';

export async function revokeAdminAction(formData: FormData) {
  const { userId: actorId } = await requireSuperAdmin();
  await revokeAdminRole(actorId, formData.get('userId'), 'adminRemoved');
}
