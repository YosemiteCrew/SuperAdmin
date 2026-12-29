import 'server-only';

import { prisma } from '@superadmin/database';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { campaignQuery, isLegacyCampaign, mergeCampaigns } from '@/app/lib/native';

const STORE_ID = 'superadmin:crm-campaigns';
const KEY = 'campaigns';

export type CampaignAudience = 'all' | 'admins';

export interface CampaignRecord {
  id: string;
  subject: string;
  preview: string;
  audience: CampaignAudience;
  sentCount: number;
  failedCount: number;
  sentAt: number;
  sentBy: string;
  sentByEmail: string;
}

async function readLegacyCampaigns(): Promise<CampaignRecord[]> {
  const { metadata } = await UserMetadataNode.getUserMetadata(STORE_ID);
  const raw = metadata[KEY];
  return Array.isArray(raw) ? raw.filter(isLegacyCampaign) : [];
}

function toCampaignRecord(row: Omit<CampaignRecord, 'sentAt'> & { sentAt: Date }): CampaignRecord {
  return { ...row, sentAt: row.sentAt.getTime() };
}

export async function getCampaignHistory() {
  const query = campaignQuery();
  const [rows, legacy] = await Promise.all([
    prisma.crmCampaign.findMany(query),
    readLegacyCampaigns(),
  ]);
  return {
    campaigns: mergeCampaigns([...legacy, ...rows.map(toCampaignRecord)]),
    limit: query.take,
  };
}

export async function getCampaigns(): Promise<CampaignRecord[]> {
  return (await getCampaignHistory()).campaigns;
}

export async function recordCampaign(record: Omit<CampaignRecord, 'id'>): Promise<CampaignRecord> {
  const campaign = await prisma.crmCampaign.create({
    data: {
      ...record,
      id: globalThis.crypto.randomUUID(),
      sentAt: new Date(record.sentAt),
    },
  });
  return toCampaignRecord(campaign);
}
