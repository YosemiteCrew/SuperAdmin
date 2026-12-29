jest.mock('server-only', () => ({}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { getUserMetadata: jest.fn(), updateUserMetadata: jest.fn() },
}));

const findManyMock = jest.fn();
const createMock = jest.fn();
jest.mock('@superadmin/database', () => ({
  prisma: {
    crmCampaign: {
      findMany: (...args: unknown[]) => findManyMock(...args),
      create: (...args: unknown[]) => createMock(...args),
    },
  },
}));

import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import {
  getCampaignHistory,
  getCampaigns,
  recordCampaign,
} from '@/app/features/crm/campaigns/store';

const mockGet = UserMetadataNode.getUserMetadata as jest.MockedFunction<
  typeof UserMetadataNode.getUserMetadata
>;
const mockUpdate = UserMetadataNode.updateUserMetadata as jest.MockedFunction<
  typeof UserMetadataNode.updateUserMetadata
>;

const delivery = {
  subject: 'Team news',
  preview: 'A short update',
  audience: 'admins',
  sentCount: 4,
  failedCount: 1,
  sentAt: -1,
  sentBy: 'operator',
  sentByEmail: 'operator@example.test',
} as const;

beforeEach(() => {
  jest.clearAllMocks();
  mockGet.mockResolvedValue({ status: 'OK', metadata: {} });
  mockUpdate.mockResolvedValue({ status: 'OK', metadata: {} });
  findManyMock.mockResolvedValue([]);
  createMock.mockImplementation(({ data }) => Promise.resolve(data));
});

describe('getCampaigns', () => {
  it('returns empty array when nothing stored', async () => {
    expect(await getCampaigns()).toEqual([]);
  });

  it('returns stored campaigns', async () => {
    const stored = [
      {
        id: 'c1',
        subject: 'Hello',
        preview: 'Hi',
        audience: 'all',
        sentCount: 10,
        failedCount: 0,
        sentAt: 1000,
        sentBy: 'u1',
        sentByEmail: 'a@b.com',
      },
    ];
    mockGet.mockResolvedValue({ status: 'OK', metadata: { campaigns: stored } });
    const result = await getCampaigns();
    expect(result).toHaveLength(1);
    expect(result[0].subject).toBe('Hello');
  });

  it('keeps legacy history visible beside durable campaign rows', async () => {
    mockGet.mockResolvedValue({
      status: 'OK',
      metadata: {
        campaigns: [
          {
            id: 'legacy-1',
            subject: 'Earlier send',
            preview: 'Earlier',
            audience: 'all',
            sentCount: 4,
            failedCount: 0,
            sentAt: 1_000,
            sentBy: 'u1',
            sentByEmail: 'a@b.com',
          },
        ],
      },
    });
    findManyMock.mockResolvedValue([
      {
        id: 'db-1',
        subject: 'Later send',
        preview: 'Later',
        audience: 'admins',
        sentCount: 2,
        failedCount: 0,
        sentAt: new Date(2_000),
        sentBy: 'u2',
        sentByEmail: 'c@d.com',
      },
    ]);

    await expect(getCampaigns()).resolves.toEqual([
      expect.objectContaining({ id: 'db-1', sentAt: 2_000 }),
      expect.objectContaining({ id: 'legacy-1', sentAt: 1_000 }),
    ]);
    expect(findManyMock).toHaveBeenCalledWith({
      orderBy: [{ sentAt: 'desc' }, { id: 'desc' }],
      take: 50,
    });
  });

  it('uses the id as a stable tie-breaker across stores', async () => {
    mockGet.mockResolvedValue({
      status: 'OK',
      metadata: {
        campaigns: [
          {
            id: 'campaign-a',
            subject: 'Legacy',
            preview: 'Legacy',
            audience: 'all',
            sentCount: 1,
            failedCount: 0,
            sentAt: 1_000,
            sentBy: 'u1',
            sentByEmail: 'a@b.com',
          },
        ],
      },
    });
    findManyMock.mockResolvedValue([
      {
        id: 'campaign-z',
        subject: 'Durable',
        preview: 'Durable',
        audience: 'all',
        sentCount: 1,
        failedCount: 0,
        sentAt: new Date(1_000),
        sentBy: 'u2',
        sentByEmail: 'c@d.com',
      },
    ]);

    expect((await getCampaigns()).map(({ id }) => id)).toEqual(['campaign-z', 'campaign-a']);
  });

  it('filters malformed entries', async () => {
    mockGet.mockResolvedValue({ status: 'OK', metadata: { campaigns: [{ broken: true }, null] } });
    expect(await getCampaigns()).toHaveLength(0);
  });

  it('uses the saved row even when the previous copy has a newer timestamp', async () => {
    const saved = { ...delivery, id: 'same' };
    const stale = { ...saved, subject: 'Superseded', sentAt: 12 };
    mockGet.mockResolvedValueOnce({ status: 'OK', metadata: { campaigns: [stale] } });
    findManyMock.mockResolvedValueOnce([{ ...saved, sentAt: new Date(-1) }]);

    await expect(getCampaigns()).resolves.toEqual([saved]);
  });

  it('applies the display limit after combining both sources', async () => {
    const campaigns = Array.from({ length: 50 }, (_, sentAt) => ({
      ...delivery,
      id: String(sentAt),
      sentAt,
    }));
    mockGet.mockResolvedValueOnce({ status: 'OK', metadata: { campaigns } });
    findManyMock.mockResolvedValueOnce([{ ...delivery, id: 'latest', sentAt: new Date(50) }]);

    const history = await getCampaignHistory();

    expect(history.limit).toBe(50);
    expect(history.campaigns.map((row) => row.id)).toEqual([
      'latest',
      ...campaigns
        .slice(1)
        .reverse()
        .map((row) => row.id),
    ]);
  });

  it('starts both reads together and propagates a failed lookup', async () => {
    const rows = Promise.withResolvers<never[]>();
    findManyMock.mockReturnValueOnce(rows.promise);
    const failure = new Error('history unavailable');
    mockGet.mockRejectedValueOnce(failure);

    const history = getCampaignHistory();
    const lookups = mockGet.mock.calls.slice();
    rows.resolve([]);

    await expect(history).rejects.toBe(failure);
    expect(lookups).toEqual([['superadmin:crm-campaigns']]);
  });

  it('rejects a partial history when the saved rows cannot be loaded', async () => {
    const failure = new Error('read unavailable');
    findManyMock.mockRejectedValueOnce(failure);
    mockGet.mockResolvedValueOnce({
      status: 'OK',
      metadata: { campaigns: [{ ...delivery, id: 'earlier' }] },
    });

    await expect(getCampaigns()).rejects.toBe(failure);
  });
});

describe('recordCampaign', () => {
  it('returns the saved fields and converts the confirmed timestamp to milliseconds', async () => {
    const saved = { ...delivery, id: 'saved', sentAt: 1_234, preview: 'Confirmed' };
    createMock.mockResolvedValueOnce({ ...saved, sentAt: new Date(saved.sentAt) });

    await expect(recordCampaign(delivery)).resolves.toEqual(saved);
  });

  it('does not repeat an append when confirmation is lost', async () => {
    const failure = new Error('confirmation unavailable');
    createMock.mockRejectedValueOnce(failure);

    await expect(recordCampaign(delivery)).rejects.toBe(failure);
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(mockUpdate).not.toHaveBeenCalled();
  });

  it('appends each concurrent send without rewriting shared history', async () => {
    const first = {
      subject: 'News',
      preview: 'Hi',
      audience: 'all',
      sentCount: 5,
      failedCount: 0,
      sentAt: 1000,
      sentBy: 'u1',
      sentByEmail: 'a@b.com',
    } as const;

    await Promise.all([
      recordCampaign(first),
      recordCampaign({ ...first, subject: 'Another send', sentAt: 1001 }),
    ]);

    expect(createMock).toHaveBeenCalledTimes(2);
    expect(createMock).toHaveBeenNthCalledWith(1, {
      data: { ...first, id: expect.any(String), sentAt: new Date(1_000) },
    });
    expect(mockUpdate).not.toHaveBeenCalled();
  });
});
