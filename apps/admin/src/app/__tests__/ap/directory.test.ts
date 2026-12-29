/**
 * @jest-environment node
 */
jest.mock('@superadmin/database', () => ({
  prisma: {
    aPDirectoryListing: {
      findMany: jest.fn(),
      findUnique: jest.fn(),
      upsert: jest.fn(),
      updateMany: jest.fn(),
    },
    aPLicenseToken: {
      findMany: jest.fn(),
    },
  },
}));

jest.mock('@/app/features/ap/authenticate', () => ({
  authenticateLicenseToken: jest.fn(),
}));

import type { NextRequest } from 'next/server';
import { prisma } from '@superadmin/database';
import { authenticateLicenseToken } from '@/app/features/ap/authenticate';
import { GET } from '@/app/api/directory/route';
import { PUT } from '@/app/api/directory/listing/route';
import { __resetForTest } from '@/app/lib/rateLimit';

const auth = authenticateLicenseToken as jest.MockedFunction<typeof authenticateLicenseToken>;
const listing = prisma.aPDirectoryListing as unknown as {
  findMany: jest.Mock;
  findUnique: jest.Mock;
  upsert: jest.Mock;
  updateMany: jest.Mock;
};
const licenses = prisma.aPLicenseToken as unknown as { findMany: jest.Mock };

const CLAIMS = {
  iss: 'yosemitecrew.com',
  sub: 'org_test',
  aud: 'activitypub',
  jti: 'tok_abc',
  iat: 0,
  exp: 0,
  orgId: 'org_test',
  instanceDomain: 'pims.example.com',
  tier: 'pro',
  keyId: 'yc-ap-2026-01',
} as const;

function request(body?: unknown, authorization = 'Bearer t', ip = '203.0.113.10'): NextRequest {
  return {
    headers: {
      get: (name: string) => {
        if (name === 'authorization') return authorization;
        if (name === 'x-forwarded-for') return ip;
        return null;
      },
    },
    json: async () => {
      if (body === undefined) throw new SyntaxError('no body');
      return body;
    },
  } as unknown as NextRequest;
}

const allow = () => auth.mockResolvedValue({ ok: true, claims: { ...CLAIMS } } as never);

beforeEach(() => {
  jest.clearAllMocks();
  licenses.findMany.mockReset();
  listing.findMany.mockReset();
  __resetForTest();
  allow();
  licenses.findMany.mockResolvedValue([{ orgId: 'org_test' }]);
});

describe('GET /api/directory', () => {
  it('returns only listed clinics', async () => {
    listing.findMany.mockResolvedValue([
      {
        actorUri: 'https://a.example/ap',
        orgName: 'A Vets',
        instanceHost: 'a.example',
        handle: '@a@a.example',
      },
    ]);
    const res = await GET(request());
    expect(res.status).toBe(200);
    await expect(res.json()).resolves.toEqual({
      clinics: [
        {
          actorUri: 'https://a.example/ap',
          orgName: 'A Vets',
          instanceHost: 'a.example',
          handle: '@a@a.example',
        },
      ],
    });
    expect(listing.findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { listed: true, orgId: { in: ['org_test'] } } })
    );
  });

  it('only returns clinics with an unrevoked, unexpired license', async () => {
    listing.findMany.mockResolvedValue([]);
    licenses.findMany.mockResolvedValue([{ orgId: 'org_valid' }]);

    await GET(request());

    expect(licenses.findMany).toHaveBeenCalledWith({
      where: { revokedAt: null, expiresAt: { gt: expect.any(Date) } },
      select: { orgId: true },
      distinct: ['orgId'],
    });
    expect(listing.findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { listed: true, orgId: { in: ['org_valid'] } } })
    );
  });

  it('uses the exact observation time and selects only the ordered display fields', async () => {
    const now = new Date('2026-03-29T01:00:00.001Z');
    const ids = ['one', '二/+?&', 'third'];
    licenses.findMany.mockResolvedValueOnce(ids.map((orgId) => ({ orgId })));
    listing.findMany.mockResolvedValueOnce([]);
    jest.useFakeTimers({ now });
    try {
      await GET(request());
    } finally {
      jest.useRealTimers();
    }
    expect(licenses.findMany).toHaveBeenCalledWith({
      where: { revokedAt: null, expiresAt: { gt: now } },
      select: { orgId: true },
      distinct: ['orgId'],
    });
    expect(listing.findMany).toHaveBeenCalledWith({
      where: { listed: true, orgId: { in: ids } },
      select: { actorUri: true, orgName: true, instanceHost: true, handle: true },
      orderBy: { orgName: 'asc' },
    });
  });

  it('keeps an empty eligible set as an explicit listing filter', async () => {
    licenses.findMany.mockResolvedValueOnce([]);
    listing.findMany.mockResolvedValueOnce([]);
    const response = await GET(request());
    expect(listing.findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { listed: true, orgId: { in: [] } } })
    );
    expect(await response.text()).toBe('{"clinics":[]}');
  });

  it('keeps the original order of clinics with matching names and the private response lifetime', async () => {
    licenses.findMany.mockResolvedValueOnce([{ orgId: 'z' }, { orgId: 'a' }]);
    const rows = ['z', 'a'].map((name) => ({
      actorUri: 'https://' + name + '.example.test/ap',
      orgName: 'Café "North" 🐾',
      instanceHost: name + '.example.test',
      handle: '@clinic@' + name + '.example.test',
    }));
    listing.findMany.mockResolvedValueOnce(rows);
    const response = await GET(request());
    expect(await response.text()).toBe(JSON.stringify({ clinics: rows }));
    expect(response.headers.get('Cache-Control')).toBe('private, max-age=60');
  });

  it('keeps overlapping reads independent when the first list arrives last', async () => {
    const first = Promise.withResolvers<{ orgId: string }[]>();
    const started = Promise.withResolvers<void>();
    licenses.findMany
      .mockImplementationOnce(() => {
        started.resolve();
        return first.promise;
      })
      .mockResolvedValueOnce([{ orgId: 'second' }]);
    listing.findMany.mockResolvedValue([]);
    const pending = GET(request());
    try {
      await started.promise;
      expect(listing.findMany).not.toHaveBeenCalled();
      await GET(request());
    } finally {
      first.resolve([{ orgId: 'first' }]);
      await pending;
    }
    expect(listing.findMany.mock.calls.map(([query]) => query.where.orgId.in)).toEqual([
      ['second'],
      ['first'],
    ]);
  });

  it('propagates unavailable license data before reading listings', async () => {
    const failure = new Error('Eligibility read unavailable');
    licenses.findMany.mockRejectedValueOnce(failure);
    await expect(GET(request())).rejects.toBe(failure);
    expect(listing.findMany).not.toHaveBeenCalled();
  });

  it('does not present a failed listing read as an empty directory', async () => {
    const failure = new Error('Listings unavailable');
    listing.findMany.mockRejectedValueOnce(failure);
    await expect(GET(request())).rejects.toBe(failure);
    expect(licenses.findMany).toHaveBeenCalledTimes(1);
    expect(listing.findMany).toHaveBeenCalledTimes(1);
  });

  it('returns an empty list rather than erroring when nobody is listed', async () => {
    listing.findMany.mockResolvedValue([]);
    await expect((await GET(request())).json()).resolves.toEqual({ clinics: [] });
  });

  it('marks the response private so it cannot land in a shared cache', async () => {
    listing.findMany.mockResolvedValue([]);
    const res = await GET(request());
    expect(res.headers.get('Cache-Control')).toContain('private');
  });

  it('refuses an unauthenticated caller and reads nothing', async () => {
    auth.mockResolvedValue({ ok: false, status: 401, error: 'Unauthorized' } as never);
    const res = await GET(request(undefined, ''));
    expect(res.status).toBe(401);
    expect(listing.findMany).not.toHaveBeenCalled();
  });

  it('propagates a 503 when signing is unconfigured', async () => {
    auth.mockResolvedValue({ ok: false, status: 503, error: 'AP signing not configured' } as never);
    expect((await GET(request())).status).toBe(503);
  });

  it('rate-limits reads per caller before authenticating again', async () => {
    listing.findMany.mockResolvedValue([]);
    for (let i = 0; i < 20; i++) expect((await GET(request())).status).toBe(200);

    const res = await GET(request());

    expect(res.status).toBe(429);
    expect(res.headers.get('Retry-After')).toBeTruthy();
    expect((await GET(request(undefined, 'Bearer t', '203.0.113.11'))).status).toBe(200);
    expect(auth).toHaveBeenCalledTimes(21);
  });
});

describe('PUT /api/directory/listing', () => {
  const body = {
    listed: true,
    actorUri: 'https://pims.example.com/ap/actor',
    orgName: 'Example Vets',
    handle: '@example@pims.example.com',
  };

  it('creates or updates the listing, binding instanceHost from the token', async () => {
    listing.findUnique.mockResolvedValue(null);
    const res = await PUT(request(body));
    expect(res.status).toBe(200);
    await expect(res.json()).resolves.toEqual({ listed: true });
    expect(listing.upsert).toHaveBeenCalledWith(
      expect.objectContaining({
        where: { orgId: 'org_test' },
        create: expect.objectContaining({ instanceHost: 'pims.example.com', listed: true }),
      })
    );
  });

  it('ignores any instanceHost the caller tries to supply', async () => {
    listing.findUnique.mockResolvedValue(null);
    await PUT(request({ ...body, instanceHost: 'attacker.example' }));
    const arg = listing.upsert.mock.calls[0][0];
    expect(arg.create.instanceHost).toBe('pims.example.com');
    expect(arg.update.instanceHost).toBe('pims.example.com');
  });

  it('looks up the exact cleaned address and keeps the same fields on create and update', async () => {
    const actorUri = 'https://PIMS.example.com:8443/ap/Caf%C3%A9?x=1&x=2';
    const fields = {
      instanceHost: CLAIMS.instanceDomain,
      actorUri,
      orgName: 'North 🐾',
      handle: '@North@PIMS.example.com',
      listed: true,
    };
    listing.findUnique.mockResolvedValueOnce(null);
    const response = await PUT(
      request({
        ...fields,
        orgId: 'other',
        actorUri: `  ${actorUri}\n`,
        orgName: ' North \u0000🐾 ',
        handle: ` \t${fields.handle} `,
      })
    );

    expect(await response.text()).toBe('{"listed":true}');
    expect(listing.findUnique).toHaveBeenCalledWith({
      where: { actorUri },
      select: { orgId: true },
    });
    expect(listing.upsert).toHaveBeenCalledWith({
      where: { orgId: CLAIMS.orgId },
      create: { orgId: CLAIMS.orgId, ...fields },
      update: fields,
    });
  });

  it('stops before writing if the owner lookup fails', async () => {
    const failure = new Error('Listing unavailable');
    listing.findUnique.mockRejectedValueOnce(failure);
    await expect(PUT(request(body))).rejects.toBe(failure);
    expect(listing.upsert).not.toHaveBeenCalled();
    expect(listing.updateMany).not.toHaveBeenCalled();
  });

  it('keeps competing updates separate when the first owner lookup finishes last', async () => {
    const first = Promise.withResolvers<null>();
    const started = Promise.withResolvers<void>();
    listing.findUnique
      .mockImplementationOnce(() => {
        started.resolve();
        return first.promise;
      })
      .mockResolvedValueOnce(null);
    listing.upsert
      .mockResolvedValueOnce({})
      .mockRejectedValueOnce({ code: 'P2002', meta: { target: ['actorUri'] } });
    auth
      .mockResolvedValueOnce({ ok: true, claims: { ...CLAIMS } } as never)
      .mockResolvedValueOnce({ ok: true, claims: { ...CLAIMS, orgId: 'second' } } as never);

    const pending = PUT(request(body));
    try {
      await started.promise;
      expect(listing.upsert).not.toHaveBeenCalled();
      const saved = await PUT(request({ ...body, orgName: 'Second' }));
      expect(saved.status).toBe(200);
      expect(await saved.json()).toEqual({ listed: true });
    } finally {
      first.resolve(null);
    }
    const conflict = await pending;
    expect(conflict.status).toBe(409);
    expect(await conflict.json()).toEqual({
      error: '`actorUri` is already registered to another organisation',
    });
    expect(
      listing.upsert.mock.calls.map(([plan]) => [plan.where.orgId, plan.update.orgName])
    ).toEqual([
      ['second', 'Second'],
      [CLAIMS.orgId, body.orgName],
    ]);
  });

  it('rejects an actorUri hosted somewhere other than the token domain', async () => {
    const res = await PUT(request({ ...body, actorUri: 'https://attacker.example/ap/actor' }));
    expect(res.status).toBe(403);
    expect(listing.upsert).not.toHaveBeenCalled();
  });

  it('rejects a handle hosted somewhere other than the token domain', async () => {
    const res = await PUT(request({ ...body, handle: '@example@attacker.example' }));
    expect(res.status).toBe(403);
    expect(listing.upsert).not.toHaveBeenCalled();
  });

  it('rejects a malformed handle without a host', async () => {
    const res = await PUT(request({ ...body, handle: '@example' }));
    expect(res.status).toBe(403);
  });

  it('rejects an actorUri that only looks like the domain as a subdomain suffix', async () => {
    const res = await PUT(request({ ...body, actorUri: 'https://pims.example.com.evil.test/ap' }));
    expect(res.status).toBe(403);
  });

  it('ignores a port when comparing the actorUri host to the claim', async () => {
    listing.findUnique.mockResolvedValue(null);
    const res = await PUT(request({ ...body, actorUri: 'https://pims.example.com:8443/ap' }));
    expect(res.status).toBe(200);
  });

  it('rejects a non-https actorUri', async () => {
    const res = await PUT(request({ ...body, actorUri: 'http://pims.example.com/ap' }));
    expect(res.status).toBe(400);
  });

  it('rejects an unparseable actorUri', async () => {
    const res = await PUT(request({ ...body, actorUri: 'not a url' }));
    expect(res.status).toBe(400);
  });

  it('rejects a non-boolean listed', async () => {
    expect((await PUT(request({ ...body, listed: 'yes' }))).status).toBe(400);
  });

  it('rejects an unparseable JSON body', async () => {
    expect((await PUT(request(undefined))).status).toBe(400);
  });

  it.each(['orgName', 'handle', 'actorUri'])('requires %s in order to list', async (field) => {
    const res = await PUT(request({ ...body, [field]: '' }));
    expect(res.status).toBe(400);
    expect(listing.upsert).not.toHaveBeenCalled();
  });

  it('strips control characters from display fields', async () => {
    listing.findUnique.mockResolvedValue(null);
    await PUT(request({ ...body, orgName: 'Example\u0000\u001BVets\u007F' }));
    expect(listing.upsert.mock.calls[0][0].create.orgName).toBe('ExampleVets');
  });

  it('rejects an over-long orgName', async () => {
    const res = await PUT(request({ ...body, orgName: 'x'.repeat(121) }));
    expect(res.status).toBe(400);
  });

  it('refuses to steal an actorUri already registered to another org', async () => {
    listing.findUnique.mockResolvedValue({ orgId: 'org_other' });
    const res = await PUT(request(body));
    expect(res.status).toBe(409);
    expect(listing.upsert).not.toHaveBeenCalled();
  });

  it('returns the same conflict when another org claims the actorUri during the write', async () => {
    listing.findUnique.mockResolvedValue(null);
    listing.upsert.mockRejectedValueOnce({ code: 'P2002', meta: { target: ['actorUri'] } });

    const res = await PUT(request(body));

    expect(res.status).toBe(409);
    await expect(res.json()).resolves.toEqual({
      error: '`actorUri` is already registered to another organisation',
    });
  });

  it('does not hide unrelated database failures', async () => {
    listing.findUnique.mockResolvedValue(null);
    const failure = new Error('database unavailable');
    listing.upsert.mockRejectedValueOnce(failure);

    await expect(PUT(request(body))).rejects.toBe(failure);
  });

  it('does not misreport a different unique-constraint failure as an actorUri conflict', async () => {
    listing.findUnique.mockResolvedValue(null);
    const failure = { code: 'P2002', meta: { target: ['orgId'] } };
    listing.upsert.mockRejectedValueOnce(failure);

    await expect(PUT(request(body))).rejects.toBe(failure);
  });

  it('allows an org to re-save its own actorUri', async () => {
    listing.findUnique.mockResolvedValue({ orgId: 'org_test' });
    expect((await PUT(request(body))).status).toBe(200);
    expect(listing.upsert).toHaveBeenCalled();
  });

  it('unlists without requiring the display fields', async () => {
    const res = await PUT(request({ listed: false }));
    expect(res.status).toBe(200);
    await expect(res.json()).resolves.toEqual({ listed: false });
    expect(listing.updateMany).toHaveBeenCalledWith({
      where: { orgId: 'org_test' },
      data: { listed: false },
    });
  });

  it('unlisting is a no-op rather than an error when there is no row', async () => {
    listing.updateMany.mockResolvedValue({ count: 0 });
    expect((await PUT(request({ listed: false }))).status).toBe(200);
  });

  it('leaves other listing fields untouched and propagates an unlisting failure', async () => {
    const failure = new Error('Could not unlist');
    listing.updateMany.mockRejectedValueOnce(failure);
    await expect(PUT(request({ ...body, listed: false, orgId: 'other' }))).rejects.toBe(failure);
    expect(listing.updateMany.mock.calls).toEqual([
      [{ where: { orgId: CLAIMS.orgId }, data: { listed: false } }],
    ]);
    expect(listing.findUnique).not.toHaveBeenCalled();
    expect(listing.upsert).not.toHaveBeenCalled();
  });

  it('does not read a listing body while the service is unavailable', async () => {
    auth.mockResolvedValueOnce({ ok: false, status: 503, error: 'Unavailable' } as never);
    const req = request(body);
    const read = jest.spyOn(req, 'json');
    const response = await PUT(req);
    expect(response.status).toBe(503);
    expect(await response.json()).toEqual({ error: 'Unavailable' });
    expect(read).not.toHaveBeenCalled();
    expect(listing.findUnique).not.toHaveBeenCalled();
    expect(listing.upsert).not.toHaveBeenCalled();
    expect(listing.updateMany).not.toHaveBeenCalled();
  });

  it('refuses an unauthenticated caller and writes nothing', async () => {
    auth.mockResolvedValue({ ok: false, status: 401, error: 'Unauthorized' } as never);
    const res = await PUT(request(body, ''));
    expect(res.status).toBe(401);
    expect(listing.upsert).not.toHaveBeenCalled();
    expect(listing.updateMany).not.toHaveBeenCalled();
  });

  it('rate-limits listing writes per caller before authenticating again', async () => {
    listing.findUnique.mockResolvedValue(null);
    for (let i = 0; i < 20; i++) expect((await PUT(request(body))).status).toBe(200);

    const res = await PUT(request(body));

    expect(res.status).toBe(429);
    expect(res.headers.get('Retry-After')).toBeTruthy();
    expect((await PUT(request(body, 'Bearer t', '203.0.113.11'))).status).toBe(200);
    expect(auth).toHaveBeenCalledTimes(21);
  });
});
