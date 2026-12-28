import { createHash } from 'node:crypto';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));

const getFilteredAuditEventsMock = jest.fn();
const getAuditEventPageMock = jest.fn();
const verifyAuditChainMock = jest.fn();
jest.mock('@/app/features/audit/store', () => ({
  getFilteredAuditEvents: (...args: unknown[]) => getFilteredAuditEventsMock(...args),
  getAuditEventPage: (...args: unknown[]) => getAuditEventPageMock(...args),
  verifyAuditChain: (...args: unknown[]) => verifyAuditChainMock(...args),
}));

import AuditLogPage from '@/app/(routes)/(dashboard)/audit/page';
import { AUDIT_META } from '@/app/features/audit/audit';
import { paginate } from '@/app/features/audit/filter';

const event = {
  id: 'older-than-250',
  action: 'user.delete',
  actorId: 'admin-1',
  actorEmail: 'admin@example.com',
  targetType: 'user',
  targetId: 'user-1',
  at: Date.parse('2026-01-02T00:00:00.000Z'),
};

async function renderHistory(total: number, page: number) {
  const events = Array.from({ length: total }, (_, index) => ({ ...event, id: String(index) }));
  getAuditEventPageMock.mockResolvedValueOnce({ ...paginate(events, page), hasEvents: true });
  render(
    await AuditLogPage({
      searchParams: Promise.resolve({ q: ' admin ', page: String(page) }),
    })
  );
}

describe('AuditLogPage', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
    verifyAuditChainMock.mockResolvedValue({ ok: true, length: 51, total: 51 });
    getAuditEventPageMock.mockResolvedValue({
      items: [{ ...event }],
      page: 2,
      totalPages: 3,
      total: 51,
      hasEvents: true,
    });
  });

  it.each([1, 25])('omits navigation when all %i matches fit on one page', async (total) => {
    await renderHistory(total, 1);
    expect(screen.queryByRole('navigation', { name: 'Pagination' })).not.toBeInTheDocument();
    expect(screen.getAllByRole('row')).toHaveLength(total + 1);
  });

  it('only links forward from the first page and keeps the search', async () => {
    await renderHistory(26, 1);
    expect(screen.getByText('Page 1 of 2 · 26 events')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /Previous/ })).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Next/ })).toHaveAttribute(
      'href',
      '/audit?q=admin&page=2'
    );
  });

  it('only links back from the last page and drops the first page number', async () => {
    await renderHistory(26, 2);
    expect(screen.getByText('Page 2 of 2 · 26 events')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /Next/ })).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Previous/ })).toHaveAttribute(
      'href',
      '/audit?q=admin'
    );
  });

  it('offers a retry for the requested page when history fails but integrity succeeds', async () => {
    getAuditEventPageMock.mockResolvedValueOnce({
      items: [],
      page: 1,
      totalPages: 1,
      total: 0,
      hasEvents: false,
      unavailable: true,
    });
    render(await AuditLogPage({ searchParams: Promise.resolve({ q: 'a_b%', page: '3' }) }));

    expect(verifyAuditChainMock).toHaveBeenCalledTimes(1);
    expect(screen.getByRole('alert')).toHaveTextContent("Audit history couldn't be loaded");
    expect(screen.getByRole('link', { name: 'Retry' })).toHaveAttribute(
      'href',
      '/audit?q=a_b%25&page=3'
    );
    expect(screen.getByRole('button', { name: 'Export CSV' })).toBeDisabled();
    expect(screen.queryByText(/No super-admin actions/)).not.toBeInTheDocument();
  });

  it('passes parsed filters and renders the database total', async () => {
    render(
      await AuditLogPage({
        searchParams: Promise.resolve({
          action: 'user.delete',
          q: ' admin ',
          from: '2026-01-01',
          to: '2026-01-02',
          page: '2',
        }),
      })
    );

    expect(getAuditEventPageMock).toHaveBeenCalledWith(
      {
        action: 'user.delete',
        search: 'admin',
        from: Date.parse('2026-01-01'),
        to: Date.parse('2026-01-02') + 24 * 60 * 60 * 1000 - 1,
      },
      2
    );
    expect(screen.getByText('Page 2 of 3 · 51 events')).toBeInTheDocument();
    expect(screen.getByText('Every privileged action, newest first')).toBeInTheDocument();
  });

  it('keeps the original date text in links when only the end date is valid', async () => {
    render(
      await AuditLogPage({
        searchParams: Promise.resolve({
          action: 'user.delete',
          q: '  A+B & 東京  ',
          from: '  not-a-date ',
          to: ' 2024-02-29 ',
          page: '2',
        }),
      })
    );

    expect(getAuditEventPageMock).toHaveBeenCalledWith(
      {
        action: 'user.delete',
        search: 'A+B & 東京',
        from: undefined,
        to: Date.UTC(2024, 2, 1) - 1,
      },
      2
    );
    const next = screen.getByRole('link', { name: /Next/ });
    expect(next).toHaveAttribute(
      'href',
      '/audit?action=user.delete&q=A%2BB+%26+%E6%9D%B1%E4%BA%AC&from=not-a-date&to=2024-02-29&page=3'
    );
  });

  it.each([
    [500, 54937, '51fa0ef11bf77deec1795926b592b26634d6335179d6c1a649a8842af6c7038f'],
    [5000, 548801, '08c62c5dd99cfa2a9839e896840882b5eff6c3490b1d74a660a95b52072f5685'],
  ] as const)(
    'downloads all %i matches from a filtered second page',
    async (total, size, digest) => {
      const labels = [
        'plain',
        'north, west',
        'A "quoted" label',
        'line\nbreak',
        '東京 😀',
        '+preview',
        '\tsample',
        undefined,
      ];
      const items = Array.from({ length: total }, (_, offset) => {
        const index = total - offset - 1;
        const id = 'match-' + String(index).padStart(6, '0');
        return {
          id,
          action: 'user.disable',
          actorId: 'agent-001',
          actorEmail: 'history-fixture@example.invalid',
          targetType: 'user',
          targetId: 'member-' + id,
          targetLabel: labels[index % labels.length],
          at: Date.UTC(2024, 0, 15) + index * 1000,
        };
      });
      getAuditEventPageMock.mockResolvedValueOnce({
        items: items.slice(25, 50),
        page: 2,
        totalPages: total / 25,
        total,
        hasEvents: true,
      });
      getFilteredAuditEventsMock.mockResolvedValueOnce(items);
      const filters = {
        action: 'user.disable',
        search: 'history-fixture',
        from: Date.UTC(2024, 0, 15),
        to: Date.UTC(2024, 0, 16) - 1,
      };
      render(
        await AuditLogPage({
          searchParams: Promise.resolve({
            action: filters.action,
            q: ' history-fixture ',
            page: '2',
            from: '2024-01-15',
            to: '2024-01-15',
          }),
        })
      );

      expect(getAuditEventPageMock).toHaveBeenCalledWith(filters, 2);
      expect(screen.getAllByText('history-fixture@example.invalid')).toHaveLength(25);
      expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
      const create = jest.fn<string, [Blob]>().mockReturnValue('blob:history');
      const revoke = jest.fn();
      Object.defineProperty(URL, 'createObjectURL', { configurable: true, value: create });
      Object.defineProperty(URL, 'revokeObjectURL', { configurable: true, value: revoke });
      const click = jest.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
        this: HTMLAnchorElement
      ) {
        expect(this.isConnected).toBe(true);
      });
      try {
        fireEvent.click(screen.getByRole('button', { name: 'Export CSV' }));
        await waitFor(() => expect(click).toHaveBeenCalledTimes(1));
        expect(requireSuperAdminMock.mock.calls).toEqual([['page'], []]);
        expect(getFilteredAuditEventsMock.mock.calls).toEqual([[filters]]);
        const [link] = click.mock.contexts;
        expect(link).toBeInstanceOf(HTMLAnchorElement);
        if (!(link instanceof HTMLAnchorElement)) throw new Error('Missing download');
        expect(link.download).toMatch(/^audit-log-\d{4}-\d{2}-\d{2}\.csv$/);
        expect(link.href).toBe('blob:history');
        expect(link.isConnected).toBe(false);
        expect(revoke).toHaveBeenCalledWith('blob:history');
        const [[blob]] = create.mock.calls;
        expect(blob.type).toBe('text/csv;charset=utf-8');
        expect(blob.size).toBe(size);
        const bytes = await new Promise<ArrayBuffer>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => {
            if (reader.result === null || typeof reader.result === 'string')
              reject(new Error('Missing file bytes'));
            else resolve(reader.result);
          };
          reader.onerror = () => reject(reader.error);
          reader.readAsArrayBuffer(blob);
        });
        expect(createHash('sha256').update(new Uint8Array(bytes)).digest('hex')).toBe(digest);
      } finally {
        click.mockRestore();
        Reflect.deleteProperty(URL, 'createObjectURL');
        Reflect.deleteProperty(URL, 'revokeObjectURL');
      }
    }
  );

  it('refuses a download when access changes after the page opens', async () => {
    render(await AuditLogPage({ searchParams: Promise.resolve({}) }));
    requireSuperAdminMock.mockRejectedValueOnce(new Error('Access changed'));
    fireEvent.click(screen.getByRole('button', { name: 'Export CSV' }));
    expect(await screen.findByText(/export could not be produced/i)).toBeInTheDocument();
    expect(getFilteredAuditEventsMock).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Export CSV' })).toBeEnabled();
  });

  it.each([
    [false, 'No super-admin actions have been recorded yet.'],
    [true, 'No activity matches these filters.'],
  ] as const)('disables empty downloads when prior history is %s', async (hasEvents, message) => {
    getAuditEventPageMock.mockResolvedValueOnce({
      items: [],
      page: 1,
      totalPages: 1,
      total: 0,
      hasEvents,
    });
    render(await AuditLogPage({ searchParams: Promise.resolve({ q: 'absent' }) }));
    expect(screen.getByText(message)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Export CSV' })).toBeDisabled();
    expect(screen.queryByRole('link', { name: 'Retry' })).not.toBeInTheDocument();
  });

  it('treats repeated query parameters as invalid input', async () => {
    render(
      await AuditLogPage({
        searchParams: Promise.resolve({
          action: ['org.verify', 'all'],
          q: ['first', 'second'],
          from: ['2026-01-01', '2026-02-01'],
          to: ['2026-03-01', '2026-04-01'],
          page: ['2', '3'],
        }),
      })
    );

    expect(getAuditEventPageMock).toHaveBeenCalledWith(
      { action: 'all', search: '', from: undefined, to: undefined },
      1
    );
  });

  it('keeps all action choices, query values and visible severity names in the filter form', async () => {
    const { container } = render(
      await AuditLogPage({
        searchParams: Promise.resolve({
          action: 'user.delete',
          q: '  A+B & 東京  ',
          from: ' 2024-02-01 ',
          to: '2024-02-29',
        }),
      })
    );
    const form = container.querySelector('form');
    expect(form).toHaveAttribute('action', '/audit');
    expect(form).toHaveAttribute('method', 'get');
    const choices = screen.getByRole('combobox', { name: 'Filter by action' });
    expect(choices).toHaveValue('user.delete');
    expect(
      screen
        .getAllByRole('option')
        .map((option) => [option.getAttribute('value'), option.textContent])
    ).toEqual([
      ['all', 'All actions'],
      ...Object.entries(AUDIT_META).map(([key, { label }]) => [key, label]),
    ]);
    expect(screen.getByRole('searchbox', { name: 'Search by actor or target' })).toHaveValue(
      'A+B & 東京'
    );
    expect(screen.getByLabelText('From date')).toHaveValue('2024-02-01');
    expect(screen.getByLabelText('To date')).toHaveValue('2024-02-29');
    expect(screen.getByRole('button', { name: 'Filter' })).toHaveAttribute('type', 'submit');
    expect(screen.getByText(/^Severity:/)).toHaveTextContent(
      'Severity: Info · Warning · High risk. Warning and high-risk events are labelled in the Action column.'
    );
  });

  it('keeps the integrity result and retry visible together without reading unavailable rows', async () => {
    verifyAuditChainMock.mockResolvedValueOnce({
      ok: false,
      reason: 'read-failed',
      total: 0,
      length: 0,
    });
    getAuditEventPageMock.mockResolvedValueOnce({
      page: 1,
      totalPages: 1,
      total: 0,
      hasEvents: false,
      unavailable: true,
      get items() {
        throw new Error('Rows are unavailable');
      },
    });
    render(await AuditLogPage({ searchParams: Promise.resolve({ q: '  a+b ', page: '4' }) }));
    expect(screen.getByRole('status')).toHaveTextContent('Integrity check unavailable');
    expect(screen.getByRole('alert')).toHaveTextContent("Audit history couldn't be loaded");
    expect(screen.getByRole('link', { name: 'Retry' })).toHaveAttribute(
      'href',
      '/audit?q=a%2Bb&page=4'
    );
    expect(screen.getByRole('button', { name: 'Export CSV' })).toBeDisabled();
    expect(screen.queryByRole('navigation')).not.toBeInTheDocument();
  });

  it('does not read data when the page guard rejects', async () => {
    const redirected = Symbol('redirected');
    requireSuperAdminMock.mockRejectedValueOnce(redirected);

    await expect(AuditLogPage({ searchParams: Promise.resolve({}) })).rejects.toBe(redirected);
    expect(getAuditEventPageMock).not.toHaveBeenCalled();
    expect(verifyAuditChainMock).not.toHaveBeenCalled();
  });
});
