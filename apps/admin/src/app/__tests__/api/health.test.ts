/**
 * @jest-environment node
 */
jest.mock('server-only', () => ({}));

jest.mock('@superadmin/database', () => ({
  prisma: {
    $queryRaw: jest.fn(),
  },
}));

jest.mock('@/app/config/env.server', () => ({
  serverEnv: { contactIntakeKey: 'a-key', consentIntakeKey: 'a-key' },
}));

import { prisma } from '@superadmin/database';
import { GET } from '@/app/api/health/route';
import { healthResponse } from '@/app/lib/native';

const mockQueryRaw = prisma.$queryRaw as unknown as jest.Mock;

type HealthBody = {
  status: string;
  database: string;
  reason?: { name: string; code: string | null };
  intake: { contact: string; consent: string };
  uptime: number;
  timestamp: string;
  env: string;
  buildSha: string | null;
};

let errorSpy: jest.SpyInstance;

beforeEach(() => {
  jest.clearAllMocks();
  errorSpy = jest.spyOn(console, 'error').mockImplementation(() => {});
});

afterEach(() => errorSpy.mockRestore());

describe('GET /api/health', () => {
  describe('when the database is reachable', () => {
    beforeEach(() => mockQueryRaw.mockResolvedValue([{ '?column?': 1 }]));

    it('returns 200 with expected fields', async () => {
      const res = await GET();
      expect(res.status).toBe(200);
      const json = (await res.json()) as HealthBody;
      expect(json.status).toBe('ok');
      expect(json.database).toBe('up');
      expect(typeof json.uptime).toBe('number');
      expect(json.uptime).toBeGreaterThanOrEqual(0);
      expect(typeof json.timestamp).toBe('string');
      expect(typeof json.env).toBe('string');
    });

    it('uses the response instant independently of the uptime reading', async () => {
      jest.useFakeTimers({ now: -1 });
      const now = jest.spyOn(Date, 'now').mockReturnValue(0);
      try {
        const response = await GET();
        const body = (await response.json()) as HealthBody;
        expect(body.timestamp).toBe('1969-12-31T23:59:59.999Z');
      } finally {
        now.mockRestore();
        jest.useRealTimers();
      }
    });

    it('rejects invalid response dates and accepts the full calendar range', () => {
      const respond = (timestamp: Date) =>
        healthResponse({
          reason: null,
          contact: true,
          consent: false,
          start: 0,
          now: 1000,
          timestamp,
          env: undefined,
          buildSha: undefined,
        });
      expect(() => respond(new Date(Number.NaN))).toThrow('Invalid time value');
      for (const ms of [-8640000000000000, -1, 0, 951782400123, 8640000000000000]) {
        const date = new Date(ms);
        expect(respond(date).body.timestamp).toBe(date.toISOString());
      }
    });

    it('emits no-store cache header', async () => {
      const res = await GET();
      expect(res.headers.get('Cache-Control')).toMatch(/no-store/);
    });

    it('probes the database rather than assuming it is up', async () => {
      await GET();
      expect(mockQueryRaw).toHaveBeenCalledTimes(1);
    });

    it("falls back to 'development' when NODE_ENV is unset", async () => {
      const original = process.env.NODE_ENV;
      Object.defineProperty(process.env, 'NODE_ENV', {
        value: undefined,
        configurable: true,
      });
      try {
        const json = (await (await GET()).json()) as HealthBody;
        expect(json.env).toBe('development');
      } finally {
        Object.defineProperty(process.env, 'NODE_ENV', { value: original, configurable: true });
      }
    });
  });

  describe('when the database is unreachable', () => {
    beforeEach(() => mockQueryRaw.mockRejectedValue(new Error('connection refused')));

    it('reports 503 and degraded rather than ok', async () => {
      const res = await GET();
      expect(res.status).toBe(503);
      const json = (await res.json()) as HealthBody;
      expect(json.status).toBe('degraded');
      expect(json.database).toBe('down');
    });

    it('still emits no-store so a monitor never reads a cached pass', async () => {
      const res = await GET();
      expect(res.headers.get('Cache-Control')).toMatch(/no-store/);
    });

    it('does not let the query error escape the handler', async () => {
      await expect(GET()).resolves.toBeDefined();
    });

    it('logs the full error server-side so it is recoverable', async () => {
      await GET();
      expect(errorSpy).toHaveBeenCalledWith('[health] database probe failed', expect.any(Error));
    });

    it('omits reason entirely while healthy', async () => {
      mockQueryRaw.mockResolvedValue([{ '?column?': 1 }]);
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.reason).toBeUndefined();
    });
  });

  describe('the published reason', () => {
    it('names the error class when there is no code to publish', async () => {
      class PrismaClientInitializationError extends Error {}
      mockQueryRaw.mockRejectedValue(new PrismaClientInitializationError('client not ready'));
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.reason).toEqual({ name: 'PrismaClientInitializationError', code: null });
    });

    it("carries Prisma's error code when there is one", async () => {
      // P2010 rather than P1001: under @prisma/adapter-pg every connection
      // failure arrives as PrismaClientKnownRequestError/P2010, measured against
      // the built artifact for both an unreachable port and a wrong password.
      const err = Object.assign(new Error('cannot reach database'), { code: 'P2010' });
      mockQueryRaw.mockRejectedValue(err);
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.reason?.code).toBe('P2010');
    });

    // The endpoint is unauthenticated. Prisma embeds host, port and sometimes
    // the user in its connection error messages, so the message must never
    // reach the response body.
    it('never leaks the error message', async () => {
      mockQueryRaw.mockRejectedValue(
        new Error("Can't reach database server at aws-0-example.pooler.supabase.com:5432")
      );
      const body = await (await GET()).text();
      expect(body).not.toContain('pooler.supabase.com');
      expect(body).not.toContain('5432');
      expect(body).not.toContain('reach database server');
    });

    it('survives a non-object being thrown', async () => {
      mockQueryRaw.mockRejectedValue('a bare string');
      const res = await GET();
      expect(res.status).toBe(503);
      const json = (await res.json()) as HealthBody;
      expect(json.reason).toEqual({ name: 'UnknownError', code: null });
    });
  });

  /**
   * A reachable database was the whole of "healthy" until now, so the panel
   * reported ok while both public write paths refused every submission. These
   * assert the body distinguishes the two states; they deliberately do NOT
   * assert a non-200, because the keys are optional by design and a permanent
   * 503 is an alarm an operator learns to mute.
   */
  describe('intake configuration', () => {
    beforeEach(() => mockQueryRaw.mockResolvedValue([{ '?column?': 1 }]));

    it('reports both intakes as configured when both keys are present', async () => {
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.intake).toEqual({ contact: 'configured', consent: 'configured' });
    });

    it('reports an absent key as unconfigured, per intake', async () => {
      jest.resetModules();
      jest.doMock('@/app/config/env.server', () => ({
        serverEnv: { contactIntakeKey: null, consentIntakeKey: 'a-key' },
      }));
      const { GET: GetNoContact } = await import('@/app/api/health/route');
      const json = (await (await GetNoContact()).json()) as HealthBody;
      expect(json.intake).toEqual({ contact: 'unconfigured', consent: 'configured' });
    });

    it('treats an empty-string key as unconfigured, not as a usable secret', async () => {
      jest.resetModules();
      jest.doMock('@/app/config/env.server', () => ({
        serverEnv: { contactIntakeKey: '', consentIntakeKey: '' },
      }));
      const { GET: GetEmpty } = await import('@/app/api/health/route');
      const json = (await (await GetEmpty()).json()) as HealthBody;
      expect(json.intake).toEqual({ contact: 'unconfigured', consent: 'unconfigured' });
    });

    it('still reports intake state when the database is down', async () => {
      mockQueryRaw.mockRejectedValue(new Error('connection refused'));
      const res = await GET();
      expect(res.status).toBe(503);
      const json = (await res.json()) as HealthBody;
      expect(json.intake).toEqual({ contact: 'configured', consent: 'configured' });
    });
  });
  describe('the published build sha', () => {
    const ORIGINAL = process.env.NEXT_PUBLIC_BUILD_SHA;

    beforeEach(() => mockQueryRaw.mockResolvedValue([{ '?column?': 1 }]));
    afterEach(() => {
      if (ORIGINAL === undefined) delete process.env.NEXT_PUBLIC_BUILD_SHA;
      else process.env.NEXT_PUBLIC_BUILD_SHA = ORIGINAL;
    });

    it('publishes the sha the build supplied', async () => {
      process.env.NEXT_PUBLIC_BUILD_SHA = 'abc1234';
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.buildSha).toBe('abc1234');
    });

    it('keeps the exact response fields and cache policy on both probe outcomes', async () => {
      process.env.NEXT_PUBLIC_BUILD_SHA = '\uFEFF build-42 \t';
      const fields = ['status', 'database', 'intake', 'uptime', 'timestamp', 'env', 'buildSha'];
      const ok = await GET();
      const body = await ok.json();
      expect(Object.keys(body)).toEqual(fields);
      expect(body.buildSha).toBe('build-42');
      expect(ok.headers.get('Cache-Control')).toBe('no-store, max-age=0');

      mockQueryRaw.mockRejectedValueOnce(Object.assign(new Error('unavailable'), { code: 123 }));
      const down = await GET();
      const failed = await down.json();
      expect(Object.keys(failed)).toEqual([...fields.slice(0, 2), 'reason', ...fields.slice(2)]);
      expect(failed.reason).toEqual({ name: 'Error', code: null });
      expect(failed.buildSha).toBe(body.buildSha);
      expect(down.headers.get('Cache-Control')).toBe(ok.headers.get('Cache-Control'));
    });

    it('publishes null when the build supplied no sha at all', async () => {
      delete process.env.NEXT_PUBLIC_BUILD_SHA;
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.buildSha).toBeNull();
    });

    // The separating case. A build environment without a commit id writes the
    // variable with an empty value rather than omitting it, so `?? null` would
    // publish '' here and a reader comparing shas would match nothing while the
    // field looked present.
    it('treats an empty value as no sha rather than publishing an empty one', async () => {
      process.env.NEXT_PUBLIC_BUILD_SHA = '';
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.buildSha).toBeNull();
    });

    it('treats a whitespace-only value as no sha', async () => {
      process.env.NEXT_PUBLIC_BUILD_SHA = '   ';
      const json = (await (await GET()).json()) as HealthBody;
      expect(json.buildSha).toBeNull();
    });

    it('reports the sha even while the database is down, so a failed deploy is identifiable', async () => {
      process.env.NEXT_PUBLIC_BUILD_SHA = 'deadbee';
      mockQueryRaw.mockRejectedValue(new Error('connection refused'));
      const res = await GET();
      expect(res.status).toBe(503);
      expect(((await res.json()) as HealthBody).buildSha).toBe('deadbee');
    });
  });
});
