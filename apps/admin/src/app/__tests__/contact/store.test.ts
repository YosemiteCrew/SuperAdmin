jest.mock('server-only', () => ({}));
jest.mock('@superadmin/database', () => ({
  prisma: {
    contactRequest: {
      findMany: jest.fn(),
      findUnique: jest.fn(),
      groupBy: jest.fn(),
      updateMany: jest.fn(),
    },
  },
}));

import { prisma } from '@superadmin/database';
import {
  countRequestsByStatus,
  getContactRequestEmail,
  isRequestStatus,
  listContactRequests,
  normalizeCursor,
  setRequestStatus,
} from '@/app/features/contact/store';

const mockFind = prisma.contactRequest.findMany as jest.Mock;
const mockFindUnique = prisma.contactRequest.findUnique as jest.Mock;
const mockGroup = prisma.contactRequest.groupBy as jest.Mock;
const mockUpdateMany = prisma.contactRequest.updateMany as jest.Mock;

function row(id: string, over: Record<string, unknown> = {}) {
  return {
    id,
    subject: 'Demo',
    message: 'hello',
    sourceUrl: 'https://www.yosemitecrew.com/contact-us',
    status: 'new',
    createdAt: new Date('2026-07-01T00:00:00Z'),
    lead: {
      email: `${id}@clinic.com`,
      name: 'Dr Smith',
      company: 'Happy Paws',
      phone: '+49 152 277 63275',
      newsletterConsent: true,
      consentAt: new Date('2026-07-01T00:00:00Z'),
    },
    ...over,
  };
}

beforeEach(() => {
  jest.clearAllMocks();
  mockFind.mockResolvedValue([]);
  mockGroup.mockResolvedValue([]);
  mockUpdateMany.mockResolvedValue({ count: 1 });
});

describe('isRequestStatus', () => {
  it('accepts the known statuses and rejects others', () => {
    expect(isRequestStatus('new')).toBe(true);
    expect(isRequestStatus('in_progress')).toBe(true);
    expect(isRequestStatus('closed')).toBe(true);
    expect(isRequestStatus('spam')).toBe(true);
    expect(isRequestStatus('deleted')).toBe(false);
    expect(isRequestStatus(42)).toBe(false);
  });
});

describe('listContactRequests', () => {
  it('flattens lead fields onto each request view', async () => {
    mockFind.mockResolvedValue([row('r1')]);
    const { requests, nextCursor } = await listContactRequests({});
    expect(requests[0]).toMatchObject({
      id: 'r1',
      email: 'r1@clinic.com',
      name: 'Dr Smith',
      phone: '+49 152 277 63275',
      newsletterConsent: true,
      status: 'new',
    });
    expect(nextCursor).toBeNull();
  });

  it('returns a nextCursor when a full page plus one is fetched', async () => {
    mockFind.mockResolvedValue(Array.from({ length: 26 }, (_, i) => row(`r${i}`)));
    const { requests, nextCursor } = await listContactRequests({});
    expect(requests).toHaveLength(25);
    expect(nextCursor).toBe('r24');
  });

  it('filters by status and pages from the cursor by value, not by offset', async () => {
    const cursorAt = new Date('2026-07-01T09:00:00Z');
    mockFindUnique.mockResolvedValueOnce({ createdAt: cursorAt });

    await listContactRequests({ status: 'closed', cursor: 'r5' });

    const arg = mockFind.mock.calls[0][0];
    expect(arg.where).toEqual({
      AND: [
        { status: 'closed' },
        {
          OR: [{ createdAt: { lt: cursorAt } }, { createdAt: cursorAt, id: { lt: 'r5' } }],
        },
      ],
    });
    expect(arg.cursor).toBeUndefined();
    expect(arg.skip).toBeUndefined();
  });

  // The defect: Prisma resolves `cursor: { id }` inside the filtered result, so
  // a cursor row whose status moved out of the filter is not the first row of
  // the page any more and `skip: 1` drops a real request instead.
  it('resolves the cursor row without the status filter, so a moved row cannot cost a page its first request', async () => {
    const cursorAt = new Date('2026-07-01T09:00:00Z');
    mockFindUnique.mockResolvedValueOnce({ createdAt: cursorAt });

    await listContactRequests({ status: 'new', cursor: 'r6' });

    expect(mockFindUnique).toHaveBeenCalledWith({
      where: { id: 'r6' },
      select: { createdAt: true },
    });
    const lookup = mockFindUnique.mock.calls[0][0];
    expect(lookup.where.status).toBeUndefined();
    expect(mockFind.mock.calls[0][0].skip).toBeUndefined();
  });

  it('keeps the id tiebreak in the keyset bound so tied timestamps cannot straddle a page', async () => {
    const cursorAt = new Date('2026-07-01T09:00:00Z');
    mockFindUnique.mockResolvedValueOnce({ createdAt: cursorAt });

    await listContactRequests({ cursor: 'r5' });

    const [, cursorFilter] = mockFind.mock.calls[0][0].where.AND;
    expect(cursorFilter.OR).toContainEqual({ createdAt: cursorAt, id: { lt: 'r5' } });
  });

  // The cursor resolves to a `createdAt` value, not to the row, so the sort has
  // to be a total order or the page boundary between rows sharing a timestamp
  // is decided by whichever plan Postgres picks - and a request then falls
  // between two pages without a trace. Contact requests arrive in bursts, so
  // tied timestamps are ordinary.
  it('orders by createdAt with id as a tiebreaker, so pagination is total', async () => {
    await listContactRequests({});
    expect(mockFind.mock.calls[0][0].orderBy).toEqual([{ createdAt: 'desc' }, { id: 'desc' }]);
  });

  it('coerces an unknown stored status to new', async () => {
    mockFind.mockResolvedValue([row('r1', { status: 'weird' })]);
    const { requests } = await listContactRequests({});
    expect(requests[0].status).toBe('new');
  });

  // Prisma does not error on a cursor that matches no row, it just returns
  // nothing (verified against Postgres 16 with this schema), which would show
  // the empty state over a table that has rows in it.
  it('serves the first page in one query when a cursor matches no row', async () => {
    mockFindUnique.mockResolvedValueOnce(null);
    mockFind.mockResolvedValueOnce([row('r1')]);

    const { requests } = await listContactRequests({ cursor: 'deleted-or-stale' });

    expect(requests).toHaveLength(1);
    // An unresolved cursor contributes no bound, so the first query already IS
    // the first page - re-running it would only cost a second round trip.
    expect(mockFind).toHaveBeenCalledTimes(1);
    expect(mockFind.mock.calls[0][0].where).toEqual({
      AND: [{ status: { not: 'spam' } }, {}],
    });
  });

  it('falls back to the first page when a resolved cursor lands past the end', async () => {
    const cursorAt = new Date('2026-07-01T09:00:00Z');
    mockFindUnique.mockResolvedValueOnce({ createdAt: cursorAt });
    mockFind.mockResolvedValueOnce([]).mockResolvedValueOnce([row('r1')]);

    const { requests } = await listContactRequests({ status: 'new', cursor: 'r5' });

    expect(requests).toHaveLength(1);
    expect(mockFind).toHaveBeenCalledTimes(2);
    expect(mockFind.mock.calls[1][0].where).toEqual({ status: 'new' });
  });

  it('does not re-query when a cursor legitimately returns rows', async () => {
    mockFindUnique.mockResolvedValueOnce({ createdAt: new Date('2026-07-01T09:00:00Z') });
    mockFind.mockResolvedValue([row('r1')]);
    await listContactRequests({ cursor: 'r0' });
    expect(mockFind).toHaveBeenCalledTimes(1);
  });

  it('does not re-query when the table is genuinely empty and no cursor was given', async () => {
    mockFind.mockResolvedValue([]);
    const { requests } = await listContactRequests({});
    expect(requests).toEqual([]);
    expect(mockFind).toHaveBeenCalledTimes(1);
  });

  it('leaves spam out of the unfiltered view', async () => {
    await listContactRequests({});
    expect(mockFind.mock.calls[0][0].where.AND[0]).toEqual({ status: { not: 'spam' } });
  });

  it('lists spam under its own filter', async () => {
    mockFind.mockResolvedValue([row('r1', { status: 'spam' })]);
    const { requests } = await listContactRequests({ status: 'spam' });
    expect(mockFind.mock.calls[0][0].where.AND[0]).toEqual({ status: 'spam' });
    expect(requests[0].status).toBe('spam');
  });

  it('does not look a cursor up when none was given', async () => {
    await listContactRequests({ status: 'new' });
    expect(mockFindUnique).not.toHaveBeenCalled();
  });

  it('keeps the filtered window when a bookmark falls past the last match', async () => {
    mockFindUnique.mockResolvedValueOnce({ createdAt: new Date(0) });
    const matches = Array.from({ length: 26 }, (_, i) => row(`r${i}`, { status: 'closed' }));
    mockFind.mockResolvedValueOnce([]).mockResolvedValueOnce(matches);

    const page = await listContactRequests({ status: 'closed', cursor: 'old' });

    expect(mockFind).toHaveBeenCalledTimes(2);
    expect(mockFind).toHaveBeenLastCalledWith({
      where: { status: 'closed' },
      include: { lead: true },
      orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
      take: 26,
    });
    expect(page.requests).toHaveLength(25);
    expect(page.nextCursor).toBe('r24');
  });

  it('keeps the original timestamp and exact cursor for tied submissions', async () => {
    const createdAt = new Date('2026-07-01T10:20:30.123Z');
    const cursor = 'a+例/%?#';
    mockFindUnique.mockResolvedValueOnce({ createdAt });
    mockFind.mockResolvedValueOnce([row('a')]);

    await listContactRequests({ cursor });

    const [, bound] = mockFind.mock.calls[0][0].where.AND;
    expect(bound.OR[0].createdAt.lt).toBe(createdAt);
    expect(bound.OR[1].createdAt).toBe(createdAt);
    expect(bound.OR[1].id).toEqual({ lt: cursor });
  });

  it('propagates a failed bookmark lookup without reading an unrelated page', async () => {
    const error = new Error('lookup unavailable');
    mockFindUnique.mockRejectedValueOnce(error);
    await expect(listContactRequests({ cursor: 'old' })).rejects.toBe(error);
    expect(mockFind).not.toHaveBeenCalled();
  });
});

describe('normalizeCursor', () => {
  it('passes a non-empty string through', () => {
    expect(normalizeCursor('cmsu4x30p00018o3wei9cqv45')).toBe('cmsu4x30p00018o3wei9cqv45');
  });

  // ?cursor=a&cursor=b - Prisma throws PrismaClientValidationError on a
  // non-string cursor, which nothing on the read path catches.
  it('drops a repeated query param that arrives as an array', () => {
    expect(normalizeCursor(['a', 'b'])).toBeUndefined();
  });

  it.each([
    ['undefined', undefined],
    ['empty string', ''],
    ['null', null],
    ['a number', 42],
    ['an object', { id: 'r1' }],
  ])('treats %s as no cursor', (_label, value) => {
    expect(normalizeCursor(value)).toBeUndefined();
  });
});

describe('getContactRequestEmail', () => {
  it('skips the lookup when no contact is selected', async () => {
    expect(await getContactRequestEmail('')).toBeNull();
    expect(mockFindUnique).not.toHaveBeenCalled();
  });

  it('selects only the email for the requested contact', async () => {
    const email = 'reader+case@example.invalid';
    mockFindUnique.mockResolvedValueOnce({ lead: { email } });
    expect(await getContactRequestEmail('r7')).toBe(email);
    expect(mockFindUnique).toHaveBeenCalledWith({
      where: { id: 'r7' },
      select: { lead: { select: { email: true } } },
    });
  });

  it('returns null if the linked request no longer exists', async () => {
    mockFindUnique.mockResolvedValueOnce(null);
    expect(await getContactRequestEmail('missing')).toBeNull();
  });
});

describe('countRequestsByStatus', () => {
  it('groups the complete inbox by status even when it is empty', async () => {
    expect(await countRequestsByStatus()).toEqual({ new: 0, in_progress: 0, closed: 0, spam: 0 });
    expect(mockGroup).toHaveBeenCalledWith({ by: ['status'], _count: { _all: true } });
  });

  it('maps grouped counts and zero-fills the rest', async () => {
    mockGroup.mockResolvedValue([
      { status: 'new', _count: { _all: 3 } },
      { status: 'closed', _count: { _all: 5 } },
      { status: 'bogus', _count: { _all: 9 } },
    ]);
    expect(await countRequestsByStatus()).toEqual({
      new: 3,
      in_progress: 0,
      closed: 5,
      spam: 0,
    });
  });

  it('counts spam under its own key', async () => {
    mockGroup.mockResolvedValue([
      { status: 'new', _count: { _all: 1 } },
      { status: 'spam', _count: { _all: 442 } },
    ]);
    expect(await countRequestsByStatus()).toMatchObject({ new: 1, spam: 442 });
  });
});

describe('setRequestStatus', () => {
  it('writes the status and the acting admin only when the expected status still matches', async () => {
    const result = await setRequestStatus({
      requestId: 'r1',
      status: 'closed',
      expectedStatus: 'new',
      actorId: 'admin-1',
    });
    expect(mockUpdateMany).toHaveBeenCalledWith({
      where: { id: { equals: 'r1' }, status: { equals: 'new' } },
      data: { status: 'closed', handledBy: 'admin-1' },
    });
    expect(result).toEqual({ ok: true });
    expect(mockFindUnique).not.toHaveBeenCalled();
  });

  // Another admin closed the request between page-load and this submit, so the
  // WHERE clause matches zero rows: the write must not happen, and the caller
  // needs the real current status to show the operator instead of trusting
  // the stale one their page still holds.
  it('makes no write and reports the current status when the row already moved on', async () => {
    mockUpdateMany.mockResolvedValue({ count: 0 });
    mockFindUnique.mockResolvedValue({ id: 'r1', status: 'closed' });

    const result = await setRequestStatus({
      requestId: 'r1',
      status: 'in_progress',
      expectedStatus: 'new',
      actorId: 'admin-1',
    });

    expect(result).toEqual({ ok: false, currentStatus: 'closed' });
    expect(mockFindUnique).toHaveBeenCalledWith({ where: { id: 'r1' } });
  });

  it('reports a null current status when the row no longer exists', async () => {
    mockUpdateMany.mockResolvedValue({ count: 0 });
    mockFindUnique.mockResolvedValue(null);

    const result = await setRequestStatus({
      requestId: 'gone',
      status: 'closed',
      expectedStatus: 'new',
      actorId: 'admin-1',
    });

    expect(result).toEqual({ ok: false, currentStatus: null });
  });
});
