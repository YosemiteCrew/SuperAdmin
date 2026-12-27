import type { Metadata } from 'next';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { campaignView } from '@/app/features/crm/campaignView';
import { composeScreen } from '@/app/lib/native';

import { ComposeForm } from './ComposeForm';

export const metadata: Metadata = { title: 'New campaign' };

export default async function ComposePage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  return campaignView(composeScreen, () => <ComposeForm />);
}
