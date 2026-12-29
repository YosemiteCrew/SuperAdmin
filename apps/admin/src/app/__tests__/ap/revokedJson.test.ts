/**
 * @jest-environment node
 */
jest.mock('@superadmin/database', () => ({
  prisma: {
    aPLicenseToken: {
      findMany: jest.fn(),
    },
  },
}));

import { prisma } from '@superadmin/database';
import { GET } from '@/app/api/ap/revoked.json/route';

const mockFindMany = prisma.aPLicenseToken.findMany as jest.MockedFunction<
  typeof prisma.aPLicenseToken.findMany
>;

beforeEach(() => jest.clearAllMocks());

describe('GET /api/ap/revoked.json', () => {
  it('returns an empty array when no tokens are revoked', async () => {
    mockFindMany.mockResolvedValue([]);
    const res = await GET();
    const body = await res.json();
    expect(body).toEqual([]);
  });

  it('returns ids of revoked tokens', async () => {
    mockFindMany.mockResolvedValue([{ id: 'tok_a' }, { id: 'tok_b' }] as never);
    const res = await GET();
    const body = await res.json();
    expect(body).toEqual(['tok_a', 'tok_b']);
  });

  it('sets Cache-Control with max-age 86400', async () => {
    mockFindMany.mockResolvedValue([]);
    const res = await GET();
    const cacheControl = res.headers.get('Cache-Control');
    expect(cacheControl).toContain('public');
    expect(cacheControl).toContain('max-age=86400');
  });

  it('queries only revoked (revokedAt not null) records', async () => {
    mockFindMany.mockResolvedValue([]);
    await GET();
    expect(mockFindMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: { revokedAt: { not: null } },
        select: { id: true },
      })
    );
  });
});

it('preserves database order and duplicates and reads only the selected ID', async () => {
  const rows = ['z', 'a', 'z', '🌲'].map((id) => ({
    id,
    get unrelated() {
      throw new Error('unexpected field read');
    },
  }));
  mockFindMany.mockResolvedValue(rows as never);
  const res = await GET();
  expect(mockFindMany).toHaveBeenCalledTimes(1);
  expect(mockFindMany).toHaveBeenCalledWith({
    where: { revokedAt: { not: null } },
    select: { id: true },
    orderBy: { revokedAt: 'desc' },
  });
  expect(res.status).toBe(200);
  expect(res.headers.get('Cache-Control')).toBe(
    'public, max-age=86400, stale-while-revalidate=3600'
  );
  expect(await res.json()).toEqual(['z', 'a', 'z', '🌲']);
});

it('propagates database failures without retrying or serving an empty list', async () => {
  const error = new Error('unavailable');
  mockFindMany.mockRejectedValue(error);
  await expect(GET()).rejects.toBe(error);
  expect(mockFindMany).toHaveBeenCalledTimes(1);
});
