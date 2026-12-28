import { render, screen, within } from '@testing-library/react';

import { inboxCursor } from '@/app/lib/native';

jest.mock('server-only', () => ({}));

const ensureSuperTokensInitMock = jest.fn();
const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: () => ensureSuperTokensInitMock(),
  requireSuperAdmin: () => requireSuperAdminMock(),
}));

const normalizeCursorMock = jest.fn(inboxCursor);
jest.mock('@/app/features/contact/store', () => ({
  normalizeCursor: (value: unknown) => normalizeCursorMock(value),
}));

const listConsentSubjectsMock = jest.fn();
jest.mock('@/app/features/consent/store', () => ({
  listConsentSubjects: (...args: unknown[]) => listConsentSubjectsMock(...args),
}));

const record = {
  id: 'subject-1',
  consentId: 'choice-1',
  email: 'alex@example.test',
  state: { analytics: 'granted', marketing: 'unset' },
  updatedAt: new Date('2024-02-29T23:59:58Z'),
};

beforeEach(() => {
  jest.clearAllMocks();
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
  listConsentSubjectsMock.mockResolvedValue({ subjects: [], nextCursor: null });
});

describe('ConsentPage', () => {
  it('treats repeated search and cursor params as a first-page request', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');

    await mod.default({
      searchParams: Promise.resolve({ search: ['one', 'two'], cursor: ['a', 'b'] }),
    });

    expect(normalizeCursorMock).toHaveBeenCalledWith(['one', 'two']);
    expect(normalizeCursorMock).toHaveBeenCalledWith(['a', 'b']);
    expect(listConsentSubjectsMock).toHaveBeenCalledWith({
      search: undefined,
      cursor: undefined,
    });
  });

  it('trims a scalar search and keeps a scalar cursor', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');

    await mod.default({
      searchParams: Promise.resolve({ search: '  clinic  ', cursor: 'cursor-1' }),
    });

    expect(listConsentSubjectsMock).toHaveBeenCalledWith({
      search: 'clinic',
      cursor: 'cursor-1',
    });
  });

  it('does not request any subjects when access is denied', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('denied'));
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');

    await expect(mod.default({ searchParams: Promise.resolve({}) })).rejects.toThrow('denied');

    expect(listConsentSubjectsMock).not.toHaveBeenCalled();
  });

  it('distinguishes an empty register from a search with no results', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');
    const view = render(await mod.default({ searchParams: Promise.resolve({ search: '  ' }) }));
    expect(screen.getByText('No consent recorded yet.')).toBeInTheDocument();

    view.rerender(await mod.default({ searchParams: Promise.resolve({ search: '  missing  ' }) }));

    expect(screen.getByText('No consent records matched “missing”.')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Next →' })).not.toBeInTheDocument();
  });

  it('keeps the search encoded exactly once when moving to the next page', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');
    listConsentSubjectsMock.mockResolvedValueOnce({ subjects: [record], nextCursor: 'row-2' });
    const search = 'a+b/雪@example.test';

    render(await mod.default({ searchParams: Promise.resolve({ search: `  ${search}  ` }) }));

    expect(screen.getByRole('searchbox')).toHaveValue(search);
    expect(screen.getByRole('link', { name: 'Next →' })).toHaveAttribute(
      'href',
      '/consent?search=a%2Bb%2F%E9%9B%AA%40example.test&cursor=row-2'
    );
  });

  it('preserves both identifier limits and the full history links', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');
    listConsentSubjectsMock.mockResolvedValueOnce({
      subjects: [
        { ...record, id: 'a', consentId: '012345678901' },
        { ...record, id: 'b', consentId: '0123456789012' },
        { ...record, id: 'c', email: null, consentId: '01234567890123456789' },
        { ...record, id: 'd', email: null, consentId: '012345678901234567890' },
      ],
      nextCursor: 'row-5',
    });

    render(await mod.default({ searchParams: Promise.resolve({}) }));

    const [, first, second, third, fourth] = screen.getAllByRole('row');
    expect(within(first).getByText('012345678901')).toBeInTheDocument();
    expect(within(second).getByText('012345678901…')).toBeInTheDocument();
    expect(within(third).getByText('01234567890123456789')).toBeInTheDocument();
    expect(within(fourth).getByText('01234567890123456789…')).toBeInTheDocument();
    expect(within(fourth).getByText('anonymous')).toBeInTheDocument();
    expect(within(fourth).getByRole('link', { name: 'History' })).toHaveAttribute(
      'href',
      '/consent/d'
    );
    expect(screen.getByRole('link', { name: 'Next →' })).toHaveAttribute(
      'href',
      '/consent?cursor=row-5'
    );
  });

  it('keeps category order, decisions and update time together for each subject', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');
    listConsentSubjectsMock.mockResolvedValueOnce({
      subjects: [
        record,
        { ...record, id: 'other', state: { analytics: 'withdrawn', marketing: 'granted' } },
      ],
      nextCursor: null,
    });

    render(await mod.default({ searchParams: Promise.resolve({}) }));

    const headings = screen.getAllByRole('columnheader').map((header) => header.textContent);
    expect(headings).toEqual(['Subject', 'Analytics', 'Marketing', 'Updated', 'Audit trail']);
    const [, first, second] = screen.getAllByRole('row');
    expect(within(first).getByText('Granted')).toHaveClass('bg-[var(--avatar-green-bg)]');
    expect(within(first).getByText('Not set')).toHaveClass('bg-[var(--inset)]');
    expect(within(second).getByText('Withdrawn')).toHaveClass('bg-[var(--danger-bg)]');
    expect(within(first).getByText('Feb 29, 2024, 11:59 PM')).toHaveAttribute(
      'datetime',
      '2024-02-29T23:59:58.000Z'
    );
  });

  it('submits the current search and keeps empty and missing emails distinct', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/consent/page');
    listConsentSubjectsMock.mockResolvedValueOnce({
      subjects: [
        { ...record, id: 'zero', email: '', consentId: 'identifier-one' },
        { ...record, id: 'missing', email: null, consentId: 'identifier-two' },
      ],
      nextCursor: null,
    });

    render(await mod.default({ searchParams: Promise.resolve({ search: '  <literal>  ' }) }));

    const field = screen.getByRole('searchbox', { name: 'Search consent subjects' });
    expect(field).toHaveValue('<literal>');
    expect(field).toHaveAttribute('name', 'search');
    const form = field.closest('form');
    expect(form).toHaveAttribute('action', '/consent');
    expect(form).toHaveAttribute('method', 'get');
    const button = screen.getByRole('button', { name: 'Search' });
    expect(button.closest('form')).toBe(form);
    expect(button.getAttributeNames()).toEqual(['type', 'class']);
    const [, empty, missing] = screen.getAllByRole('row');
    expect(within(empty).getAllByRole('cell')[0]).toHaveTextContent(/^anonymous$/);
    expect(within(missing).getAllByRole('cell')[0]).toHaveTextContent(/^identifier-twoanonymous$/);
    expect(within(empty).getByRole('link')).toHaveAttribute('href', '/consent/zero');
    expect(within(missing).getByRole('link')).toHaveAttribute('href', '/consent/missing');
    const navigation = screen.getByRole('navigation', { name: 'Pagination' });
    expect(navigation).toBeEmptyDOMElement();
    expect(navigation.getAttributeNames()).toEqual(['class', 'aria-label']);
  });
});
