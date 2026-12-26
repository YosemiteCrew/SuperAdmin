'use server';

import SuperTokens from 'supertokens-node';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { notifyCampaignSent } from '@/app/features/crm/discord/dispatcher';
import { broadcastCampaign } from '@/app/features/crm/plunk';
import { fetchRecipientEmails } from '@/app/features/crm/recipients';
import { recordCampaign } from '@/app/features/crm/campaigns/store';
import { logger } from '@/app/lib/logger';
import { campaignDelivery, campaignDraft, campaignReceipt } from '@/app/lib/native';

export interface SendCampaignResult {
  sent?: number;
  failed?: number;
  error?: string;
}

export async function sendCampaignAction(formData: FormData): Promise<SendCampaignResult> {
  ensureSuperTokensInit();
  const { userId: actorId } = await requireSuperAdmin();

  const draft = campaignDraft(
    formData.get('subject'),
    formData.get('body'),
    formData.get('audience')
  );
  if ('error' in draft) return draft;

  const actor = await SuperTokens.getUser(actorId);
  const email = actor?.emails[0];
  let emails: string[] | null;
  try {
    emails = await fetchRecipientEmails(draft.audience);
  } catch {
    emails = null;
  }
  const delivery = campaignDelivery(draft, emails);
  if ('error' in delivery) return delivery;

  const { sent, failed } = await broadcastCampaign(delivery);
  const { record, notice } = campaignReceipt(draft, actorId, email, sent, failed, Date.now());
  const campaign = await recordCampaign(record);

  // The campaign has already gone out by this point, so a failed Discord notice
  // must not fail the action - but it must not vanish either, or the channel
  // silently stops reflecting sends. Swallow it for the caller, surface it for
  // the log pipeline.
  //
  // Logged by campaign id rather than subject: the record above already stores
  // the subject, so the id is enough to find it, and operator-authored text
  // stays out of the logs entirely.
  await notifyCampaignSent(notice).catch((error: unknown) => {
    logger.error('Campaign sent but the Discord notification failed', {
      campaignId: campaign.id,
      sentCount: sent,
      actorId,
      error: error instanceof Error ? error.message : String(error),
    });
  });

  return { sent, failed };
}
