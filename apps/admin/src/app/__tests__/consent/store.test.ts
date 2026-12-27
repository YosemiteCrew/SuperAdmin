jest.mock('server-only', () => ({}));
jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return { ...native, inboxCursor: jest.fn(native.inboxCursor) };
});
jest.mock('@superadmin/database', () => ({
  prisma: {
    consentSubject: {
      upsert: jest.fn(),
      updateMany: jest.fn(),
      findMany: jest.fn(),
      findUnique: jest.fn(),
    },
    consentEvent: { createMany: jest.fn(), groupBy: jest.fn(), findMany: jest.fn() },
  },
}));

import { prisma } from '@superadmin/database';
import { parseConsentSubmission } from '@/app/features/consent/intake';
import { getSubjectDetail, listConsentSubjects, recordConsent } from '@/app/features/consent/store';
import {
  CONSENT_CATEGORIES,
  CONSENT_SOURCES,
  isConsentCategory,
  isConsentSource,
} from '@/app/features/consent/types';
import { consentLayout, inboxCursor } from '@/app/lib/native';

const mockUpsert = prisma.consentSubject.upsert as jest.Mock;
const mockSubjUpdateMany = prisma.consentSubject.updateMany as jest.Mock;
const mockSubjFind = prisma.consentSubject.findMany as jest.Mock;
const mockSubjUnique = prisma.consentSubject.findUnique as jest.Mock;
const mockCreateMany = prisma.consentEvent.createMany as jest.Mock;
const mockGroupBy = prisma.consentEvent.groupBy as jest.Mock;
const mockEventMany = prisma.consentEvent.findMany as jest.Mock;

beforeEach(() => {
  jest.clearAllMocks();
  mockUpsert.mockResolvedValue({ id: 'subj-1' });
  mockSubjUpdateMany.mockResolvedValue({ count: 1 });
  mockCreateMany.mockResolvedValue({ count: 1 });
  mockGroupBy.mockResolvedValue([]);
  mockEventMany.mockResolvedValue([]);
  mockSubjFind.mockReset().mockResolvedValue([]);
});

describe('consent names', () => {
  it('recognises each choice accepted by the submission form', () => {
    expect(CONSENT_SOURCES).toEqual(['web', 'mobile']);
    for (const source of CONSENT_SOURCES) {
      expect(isConsentSource(source)).toBe(true);
      for (const category of CONSENT_CATEGORIES) {
        expect(isConsentCategory(category)).toBe(true);
        const input = {
          consentId: 'ph_s1',
          source,
          decisions: [{ category, granted: false }],
        };
        expect(parseConsentSubmission(input)).toMatchObject(input);
      }
    }
  });

  it('rejects unknown categories, sources and non-string values', () => {
    for (const value of ['legacy', 'toString', '', null, undefined, ['analytics'], 1]) {
      expect(isConsentCategory(value)).toBe(false);
      expect(isConsentSource(value)).toBe(false);
    }
    expect(isConsentCategory('web')).toBe(false);
    expect(isConsentSource('marketing')).toBe(false);
  });
});

describe('recordConsent', () => {
  it('upserts the subject and appends one event per decision', async () => {
    await recordConsent({
      consentId: 'c1',
      source: 'web',
      decisions: [
        { category: 'analytics', granted: true },
        { category: 'marketing', granted: false },
      ],
      email: 'a@b.com',
      userId: 'u1',
      policyVersion: 'v3',
    });

    expect(mockUpsert).toHaveBeenCalledWith(
      expect.objectContaining({
        where: { consentId: 'c1' },
        create: expect.objectContaining({ consentId: 'c1', email: 'a@b.com', userId: 'u1' }),
        update: { updatedAt: expect.any(Date) },
      })
    );
    const rows = mockCreateMany.mock.calls[0][0].data;
    expect(rows).toHaveLength(2);
    expect(rows[0]).toMatchObject({
      subjectId: 'subj-1',
      category: 'analytics',
      granted: true,
      source: 'web',
    });
    expect(rows[1]).toMatchObject({ category: 'marketing', granted: false });
  });

  it('bumps the subject timestamp for an anonymous decision without writing identity', async () => {
    await recordConsent({
      consentId: 'anonymous-1',
      source: 'web',
      decisions: [{ category: 'analytics', granted: false }],
    });

    expect(mockUpsert).toHaveBeenCalledWith({
      where: { consentId: 'anonymous-1' },
      create: { consentId: 'anonymous-1', userId: null, email: null },
      update: { updatedAt: expect.any(Date) },
    });
    expect(mockSubjUpdateMany).not.toHaveBeenCalled();
  });

  it('fills an identity pair in one conditional write so concurrent submissions cannot split it', async () => {
    await recordConsent({
      consentId: 'c1',
      source: 'web',
      decisions: [{ category: 'analytics', granted: true }],
      email: 'a@b.com',
      userId: 'u1',
    });
    expect(mockSubjUpdateMany).toHaveBeenCalledTimes(1);
    expect(mockSubjUpdateMany).toHaveBeenCalledWith({
      where: {
        consentId: { equals: 'c1' },
        AND: [
          { OR: [{ userId: null }, { userId: { equals: 'u1' } }] },
          { OR: [{ email: null }, { email: { equals: 'a@b.com' } }] },
        ],
      },
      data: { userId: 'u1', email: 'a@b.com' },
    });
  });

  it('does not attach a partial identity to a subject already linked by the other field', async () => {
    await recordConsent({
      consentId: 'c1',
      source: 'web',
      decisions: [{ category: 'analytics', granted: true }],
      userId: 'u1',
    });

    expect(mockSubjUpdateMany).toHaveBeenCalledWith({
      where: {
        consentId: { equals: 'c1' },
        AND: [{ OR: [{ userId: null }, { userId: { equals: 'u1' } }] }, { email: null }],
      },
      data: { userId: 'u1' },
    });
  });

  it('keeps an email-only backfill away from a subject that already has a user id', async () => {
    await recordConsent({
      consentId: 'c1',
      source: 'web',
      decisions: [{ category: 'analytics', granted: true }],
      email: 'a@b.com',
    });

    expect(mockSubjUpdateMany).toHaveBeenCalledWith({
      where: {
        consentId: { equals: 'c1' },
        AND: [{ userId: null }, { OR: [{ email: null }, { email: { equals: 'a@b.com' } }] }],
      },
      data: { email: 'a@b.com' },
    });
  });

  it('refuses a non-string consent id before any database query', async () => {
    await expect(
      recordConsent({
        consentId: { not: 'c1' } as unknown as string,
        source: 'web',
        decisions: [{ category: 'analytics', granted: true }],
        userId: 'u1',
      })
    ).rejects.toThrow(TypeError);

    expect(mockUpsert).not.toHaveBeenCalled();
    expect(mockSubjUpdateMany).not.toHaveBeenCalled();
  });

  it.each(['userId', 'email'] as const)(
    'drops a non-string %s before persistence',
    async (field) => {
      await recordConsent({
        consentId: 'c1',
        source: 'web',
        decisions: [{ category: 'analytics', granted: true }],
        [field]: { not: 'x' } as unknown as string,
      });

      expect(mockUpsert).toHaveBeenCalledWith(
        expect.objectContaining({ create: expect.objectContaining({ [field]: null }) })
      );
      expect(mockSubjUpdateMany).not.toHaveBeenCalled();
    }
  );

  it('does not attempt an identity backfill when none is supplied', async () => {
    await recordConsent({
      consentId: 'c1',
      source: 'mobile',
      decisions: [{ category: 'analytics', granted: true }],
    });
    expect(mockSubjUpdateMany).not.toHaveBeenCalled();
  });
});

describe('listConsentSubjects', () => {
  const subject = (id: string, over = {}) => ({
    id,
    consentId: `ph_${id}`,
    userId: null,
    email: `${id}@clinic.com`,
    updatedAt: new Date('2026-07-01T00:00:00Z'),
    ...over,
  });
  const cursorFor = (updatedAt: Date, id: string) =>
    Buffer.from(JSON.stringify({ updatedAt: updatedAt.getTime(), id })).toString('base64url');

  it('uses the register column order for decisions and subjects with no history', async () => {
    const { categories } = consentLayout();
    expect(categories).toEqual(['analytics', 'marketing']);
    expect(categories).toEqual(CONSENT_CATEGORIES);
    const decisions = [
      { category: 'marketing', granted: true },
      { category: 'analytics', granted: false },
    ];
    const submission = parseConsentSubmission({ consentId: 'ph_s1', source: 'mobile', decisions });
    expect(submission?.decisions).toEqual(decisions);

    mockSubjFind.mockResolvedValue([subject('s1'), subject('s2')]);
    mockGroupBy.mockResolvedValue(
      decisions.map(({ category }, i) => ({ subjectId: 's1', category, _max: { seq: BigInt(i) } }))
    );
    mockEventMany.mockResolvedValue(
      decisions.map((decision, i) => ({ ...decision, subjectId: 's1', seq: BigInt(i) }))
    );

    const { subjects } = await listConsentSubjects({});
    expect(subjects.map(({ state }) => Object.keys(state))).toEqual([categories, categories]);
    expect(subjects.map(({ state }) => Object.values(state))).toEqual([
      ['withdrawn', 'granted'],
      ['unset', 'unset'],
    ]);
  });

  it('derives current per-category state from the highest-seq event', async () => {
    mockSubjFind.mockResolvedValue([subject('s1')]);
    mockGroupBy.mockResolvedValue([
      { subjectId: 's1', category: 'analytics', _max: { seq: BigInt(10) } },
      { subjectId: 's1', category: 'marketing', _max: { seq: BigInt(12) } },
    ]);
    mockEventMany.mockResolvedValue([
      { seq: BigInt(10), subjectId: 's1', category: 'analytics', granted: true },
      { seq: BigInt(12), subjectId: 's1', category: 'marketing', granted: false },
    ]);

    const { subjects } = await listConsentSubjects({});
    expect(mockEventMany).toHaveBeenCalledWith({
      where: { seq: { in: [BigInt(10), BigInt(12)] } },
    });
    expect(subjects[0].state).toEqual({ analytics: 'granted', marketing: 'withdrawn' });
  });

  it('fetches only the exact sequences returned for the requested subjects', async () => {
    const high = BigInt('9223372036854775807');
    mockSubjFind.mockResolvedValue([subject('s2'), subject('s1')]);
    mockGroupBy.mockResolvedValue(
      [high, null, BigInt(0), undefined, high].map((seq) => ({ _max: { seq } }))
    );

    await listConsentSubjects({});

    expect(mockGroupBy).toHaveBeenCalledTimes(1);
    expect(mockGroupBy).toHaveBeenCalledWith({
      by: ['subjectId', 'category'],
      where: { subjectId: { in: ['s2', 's1'] } },
      _max: { seq: true },
    });
    expect(mockEventMany).toHaveBeenCalledTimes(1);
    expect(mockEventMany).toHaveBeenCalledWith({ where: { seq: { in: [high, BigInt(0), high] } } });
  });

  it('does not request decisions for groups without a sequence', async () => {
    mockSubjFind.mockResolvedValue([subject('missing')]);
    mockGroupBy.mockResolvedValue([{ _max: { seq: null } }, { _max: {} }]);
    const { subjects } = await listConsentSubjects({});
    expect(subjects[0].state.analytics).toBe('unset');
    expect(mockEventMany).not.toHaveBeenCalled();
  });

  it('marks categories with no events as unset', async () => {
    mockSubjFind.mockResolvedValue([subject('s1')]);
    const { subjects } = await listConsentSubjects({});
    expect(subjects[0].state).toEqual({ analytics: 'unset', marketing: 'unset' });
  });

  it('ignores an event whose category is not a known consent category', async () => {
    mockSubjFind.mockResolvedValue([subject('s1')]);
    mockGroupBy.mockResolvedValue([
      { subjectId: 's1', category: 'legacy', _max: { seq: BigInt(5) } },
    ]);
    mockEventMany.mockResolvedValue([
      { seq: BigInt(5), subjectId: 's1', category: 'legacy', granted: true },
    ]);
    const { subjects } = await listConsentSubjects({});
    expect(subjects[0].state).toEqual({ analytics: 'unset', marketing: 'unset' });
  });

  it('paginates with a nextCursor when a full page plus one is returned', async () => {
    mockSubjFind.mockResolvedValue(Array.from({ length: 26 }, (_, i) => subject(`s${i}`)));
    const { subjects, nextCursor } = await listConsentSubjects({});
    expect(subjects).toHaveLength(25);
    expect(nextCursor).toBe(cursorFor(subjects[24].updatedAt, 's24'));
  });

  it('returns a full final page without an extra link or a repeated read', async () => {
    const rows = Array.from({ length: 25 }, (_, i) => subject(`s${25 - i}`));
    mockSubjFind.mockResolvedValue(rows);

    const result = await listConsentSubjects({ cursor: cursorFor(rows[0].updatedAt, 'start') });

    expect(mockSubjFind).toHaveBeenCalledTimes(1);
    expect(mockSubjFind.mock.calls[0][0].take).toBe(26);
    expect(result.subjects.map((row) => row.id)).toEqual(rows.map((row) => row.id));
    expect(result.nextCursor).toBeNull();
  });

  it('resolves decisions for the displayed subjects only when timestamps tie', async () => {
    const rows = Array.from({ length: 26 }, (_, i) => subject(`s${99 - i}`));
    mockSubjFind.mockResolvedValue(rows);

    const result = await listConsentSubjects({});

    expect(mockGroupBy).toHaveBeenCalledTimes(1);
    expect(mockGroupBy.mock.calls[0][0].where.subjectId.in).toEqual(
      rows.slice(0, 25).map((row) => row.id)
    );
    expect(result.nextCursor).toBe(cursorFor(rows[24].updatedAt, 's75'));
  });

  it('preserves both search conditions when restarting an empty filtered page', async () => {
    mockSubjFind.mockResolvedValueOnce([]).mockResolvedValueOnce([subject('found')]);

    const result = await listConsentSubjects({
      search: '  résumé  ',
      cursor: cursorFor(new Date(0), 'stale'),
    });

    expect(mockSubjFind).toHaveBeenCalledTimes(2);
    expect(mockSubjFind.mock.calls[1][0]).toEqual({
      where: {
        OR: [
          { email: { contains: 'résumé', mode: 'insensitive' } },
          { consentId: { contains: 'résumé' } },
        ],
      },
      orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }],
      take: 26,
    });
    expect(result.subjects.map((row) => row.id)).toEqual(['found']);
    expect(result.nextCursor).toBeNull();
  });

  it('treats unusable cursor fields as a single first-page read', async () => {
    const invalid = [
      'null',
      '[]',
      '{"id":"s1"}',
      '{"updatedAt":1}',
      '{"updatedAt":"0","id":"s1"}',
      '{"updatedAt":1e400,"id":"s1"}',
      '{"updatedAt":0,"id":2}',
      '{"updatedAt":0,"id":""}',
      '{"updatedAt":8640000000000001,"id":"s1"}',
    ];

    for (const json of invalid) {
      const cursor = Buffer.from(json).toString('base64url');
      await listConsentSubjects({ cursor });
    }

    expect(mockSubjFind).toHaveBeenCalledTimes(invalid.length);
    for (const [query] of mockSubjFind.mock.calls) {
      expect(query.where).toEqual({ AND: [{}, {}] });
    }
    expect(mockGroupBy).not.toHaveBeenCalled();
  });

  it('applies an email/consentId search filter', async () => {
    await listConsentSubjects({ search: 'clinic' });
    const where = mockSubjFind.mock.calls[0][0].where;
    expect(where.AND[0].OR).toBeDefined();
  });

  it('keeps the search and reads only the first page when the cursor ID is rejected', async () => {
    jest.mocked(inboxCursor).mockReturnValueOnce(undefined);
    await listConsentSubjects({ search: ' clinic ', cursor: cursorFor(new Date(0), 'old') });

    expect(mockSubjFind).toHaveBeenCalledTimes(1);
    expect(mockSubjFind.mock.calls[0][0].where).toEqual({
      AND: [
        {
          OR: [
            { email: { contains: 'clinic', mode: 'insensitive' } },
            { consentId: { contains: 'clinic' } },
          ],
        },
        {},
      ],
    });
  });

  it.each([
    [-8640000000000000, '  '],
    [8640000000000000, 'e\u0301'],
    [0, '\uD800'],
    [-1, '\uDC00'],
  ] as const)('keeps the exact tie breaker at %i milliseconds', async (time, id) => {
    const updatedAt = new Date(time);
    mockSubjFind.mockResolvedValueOnce([subject('previous')]);

    await listConsentSubjects({ cursor: cursorFor(updatedAt, id) });

    expect(mockSubjFind.mock.calls[0][0].where.AND[1]).toEqual({
      OR: [{ updatedAt: { lt: updatedAt } }, { updatedAt, id: { lt: id } }],
    });
  });

  it('pages from encoded sort values without a row cursor or skip', async () => {
    const updatedAt = new Date('2026-07-04T12:00:00Z');
    await listConsentSubjects({ cursor: cursorFor(updatedAt, 's5') });
    const arg = mockSubjFind.mock.calls[0][0];
    expect(arg).not.toHaveProperty('skip');
    expect(arg).not.toHaveProperty('cursor');
    expect(arg.where).toEqual({
      AND: [
        {},
        {
          OR: [{ updatedAt: { lt: updatedAt } }, { updatedAt, id: { lt: 's5' } }],
        },
      ],
    });
  });

  it('treats an unparseable cursor as a first-page query', async () => {
    await listConsentSubjects({ cursor: 'not-a-cursor' });

    expect(mockSubjFind).toHaveBeenCalledTimes(1);
    expect(mockSubjFind.mock.calls[0][0].where).toEqual({ AND: [{}, {}] });
  });

  it('falls back to the first page once when a parsed cursor returns no rows', async () => {
    const firstPage = [subject('s1')];
    mockSubjFind.mockResolvedValueOnce([]).mockResolvedValueOnce(firstPage);

    const result = await listConsentSubjects({
      cursor: cursorFor(new Date('2026-07-04T12:00:00Z'), 'missing'),
    });

    expect(mockSubjFind).toHaveBeenCalledTimes(2);
    expect(mockSubjFind.mock.calls[1][0].where).toEqual({});
    expect(result.subjects).toHaveLength(1);
  });
});

describe('getSubjectDetail', () => {
  it('returns null for an unknown subject', async () => {
    mockSubjUnique.mockResolvedValue(null);
    expect(await getSubjectDetail('nope')).toBeNull();
  });

  it('falls back to empty state for a subject with no events', async () => {
    mockSubjUnique.mockResolvedValue({
      id: 's1',
      consentId: 'ph_s1',
      userId: null,
      email: null,
      updatedAt: new Date('2026-07-01'),
    });
    const detail = await getSubjectDetail('s1');
    expect(detail?.subject.state).toEqual({ analytics: 'unset', marketing: 'unset' });
    expect(detail?.history).toEqual([]);
  });

  it('returns the subject state plus full event history in seq order', async () => {
    mockSubjUnique.mockResolvedValue({
      id: 's1',
      consentId: 'ph_s1',
      userId: 'u1',
      email: 'a@b.com',
      updatedAt: new Date('2026-07-01'),
    });
    mockGroupBy.mockResolvedValue([
      { subjectId: 's1', category: 'analytics', _max: { seq: BigInt(20) } },
    ]);
    const historyRows = [
      {
        id: 'e2',
        seq: BigInt(20),
        category: 'analytics',
        granted: true,
        source: 'web',
        policyVersion: 'v3',
        createdAt: new Date('2026-07-02'),
      },
      {
        id: 'e1',
        seq: BigInt(15),
        category: 'analytics',
        granted: false,
        source: 'mobile',
        policyVersion: null,
        createdAt: new Date('2026-07-01'),
      },
    ];
    // getSubjectDetail fires both findMany calls in a Promise.all; branch on the
    // query shape rather than relying on call order.
    mockEventMany.mockImplementation((arg: { where?: { seq?: unknown } }) =>
      Promise.resolve(
        arg?.where?.seq
          ? [{ seq: BigInt(20), subjectId: 's1', category: 'analytics', granted: true }]
          : historyRows
      )
    );

    const detail = await getSubjectDetail('s1');
    expect(detail?.subject.state.analytics).toBe('granted');
    expect(detail?.history).toHaveLength(2);
    expect(detail?.history[0]).toMatchObject({ id: 'e2', granted: true, source: 'web' });
    // history query orders by seq desc
    const historyCall = mockEventMany.mock.calls.find((c) => c[0]?.orderBy)?.[0];
    expect(historyCall.orderBy).toEqual({ seq: 'desc' });
  });
});

describe('listConsentSubjects ordering', () => {
  // `updatedAt` is not unique, and the cursor resolves to its value rather than
  // to the row, so without `id` the boundary between two subjects touched in the
  // same millisecond is plan-dependent and one can be skipped between pages.
  it('orders by updatedAt with id as a tiebreaker', async () => {
    mockSubjFind.mockResolvedValue([]);
    await listConsentSubjects({});
    expect(mockSubjFind.mock.calls[0][0].orderBy).toEqual([{ updatedAt: 'desc' }, { id: 'desc' }]);
  });
});
