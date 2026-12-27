const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));

const getFilteredAuditEventsMock = jest.fn();
jest.mock('@/app/features/audit/store', () => ({
  getFilteredAuditEvents: (...args: unknown[]) => getFilteredAuditEventsMock(...args),
}));

jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return { ...native, auditDownloadQuery: jest.fn(native.auditDownloadQuery) };
});

import { exportAuditAction } from '@/app/(routes)/(dashboard)/audit/actions';
import { auditDownloadQuery } from '@/app/lib/native';

describe('exportAuditAction', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
    getFilteredAuditEventsMock.mockResolvedValue([
      {
        id: 'older-than-250',
        action: 'user.delete',
        actorId: 'admin-1',
        actorEmail: 'admin@example.com',
        targetType: 'user',
        targetId: 'user-1',
        at: Date.parse('2026-01-02T00:00:00.000Z'),
      },
    ]);
  });

  it('guards and exports every event matching the parsed filters', async () => {
    const csv = await exportAuditAction({
      action: 'user.delete',
      search: ' admin ',
      from: '2026-01-01',
      to: '2026-01-02',
    });

    expect(requireSuperAdminMock).toHaveBeenCalledTimes(1);
    expect(getFilteredAuditEventsMock).toHaveBeenCalledWith({
      action: 'user.delete',
      search: 'admin',
      from: Date.parse('2026-01-01'),
      to: Date.parse('2026-01-02') + 24 * 60 * 60 * 1000 - 1,
    });
    expect(csv).toContain('admin@example.com,user,,user-1');
  });

  it('does not query when the authorization guard rejects', async () => {
    const redirected = Symbol('redirected');
    requireSuperAdminMock.mockRejectedValueOnce(redirected);

    await expect(exportAuditAction({})).rejects.toBe(redirected);
    expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
  });

  it('leaves every filter unread when access is denied', async () => {
    const denied = new Error('Access denied');
    requireSuperAdminMock.mockRejectedValueOnce(denied);
    const read = jest.fn(() => 'user.disable');
    const input = {
      get action() {
        return read();
      },
    };

    await expect(exportAuditAction(input)).rejects.toBe(denied);
    expect(read).not.toHaveBeenCalled();
    expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
  });

  it('reads each field once in order and stops before querying if a date cannot be read', async () => {
    const reads: string[] = [];
    const error = new Error('Date unavailable');
    const input = {
      get action() {
        reads.push('action');
        return 'user.disable';
      },
      get search() {
        reads.push('search');
        return 'records';
      },
      get from(): string {
        reads.push('from');
        throw error;
      },
      get to() {
        reads.push('to');
        return '2024-02-29';
      },
    };

    await expect(exportAuditAction(input)).rejects.toBe(error);
    expect(reads).toEqual(['action', 'search', 'from']);
    expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
  });

  it.each([{ search: 'records' }, { action: 'user.disable' }] as const)(
    'does not broaden the download if the parsed filters contain only %j',
    async (partial) => {
      jest.mocked(auditDownloadQuery).mockReturnValueOnce(partial);

      await expect(
        exportAuditAction({ action: 'user.disable', search: 'records' })
      ).rejects.toThrow('Incomplete audit filters');
      expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
    }
  );

  it('coerces missing or untrusted filters to the unfiltered query', async () => {
    getFilteredAuditEventsMock.mockResolvedValue([]);

    await exportAuditAction({ action: 'not-an-action' });

    expect(getFilteredAuditEventsMock).toHaveBeenCalledWith({
      action: 'all',
      search: '',
      from: undefined,
      to: undefined,
    });
  });
});
