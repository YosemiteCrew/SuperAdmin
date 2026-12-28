import { render, screen, within } from '@testing-library/react';

import { createElement } from 'react';
import {
  consentBadges,
  consentDate,
  consentDetail,
  consentLayout,
  ledgerHistoryEntry,
} from '@/app/lib/native';

const requireSuperAdminMock = jest.fn();
const getSubjectDetailMock = jest.fn();

jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (kind: string) => requireSuperAdminMock(kind),
}));

jest.mock('@/app/features/consent/store', () => ({
  getSubjectDetail: (id: string) => getSubjectDetailMock(id),
}));

jest.mock('next/navigation', () => ({
  notFound() {
    throw new Error('not found');
  },
}));

const subject = {
  id: 'subject-1',
  consentId: 'consent-1',
  email: 'alex.river@example.test',
  userId: 'account-1',
  state: { analytics: 'withdrawn', marketing: 'unset' },
};

function entry(category: string, granted: boolean, policyVersion: string | null) {
  return ledgerHistoryEntry({
    id: `${category}-${policyVersion}`,
    category,
    granted,
    source: 'web',
    policyVersion,
    createdAt: new Date('2025-12-31T23:59:58Z'),
  });
}

async function renderHistory() {
  const page = await import('@/app/(routes)/(dashboard)/consent/[id]/page');
  render(await page.default({ params: Promise.resolve({ id: subject.id }) }));
}

beforeEach(() => {
  jest.clearAllMocks();
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
});

describe('Consent history', () => {
  it('refuses to load the record when access is denied', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('denied'));

    await expect(renderHistory()).rejects.toThrow('denied');

    expect(requireSuperAdminMock).toHaveBeenCalledWith('page');
    expect(getSubjectDetailMock).not.toHaveBeenCalled();
  });

  it('shows the missing page when the requested subject is absent', async () => {
    getSubjectDetailMock.mockResolvedValueOnce(null);

    await expect(renderHistory()).rejects.toThrow('not found');

    expect(getSubjectDetailMock).toHaveBeenCalledWith(subject.id);
  });

  it('wraps a long email without changing the consent identifier or the account link', async () => {
    const email = 'a'.repeat(64) + '@example.test';
    getSubjectDetailMock.mockResolvedValueOnce({ subject: { ...subject, email }, history: [] });
    await renderHistory();

    const banner = within(screen.getByRole('banner'));
    expect(banner.getByRole('heading', { level: 1, name: email })).toHaveClass(
      '[overflow-wrap:anywhere]'
    );
    expect(banner.getByText(subject.consentId)).toBeVisible();
    expect(banner.getByRole('link', { name: 'Linked account' })).toHaveAttribute(
      'href',
      '/users/account-1'
    );
  });

  it('keeps an anonymous subject with no decisions unlinked', async () => {
    getSubjectDetailMock.mockResolvedValueOnce({
      subject: { ...subject, email: null, userId: null },
      history: [],
    });

    await renderHistory();

    expect(screen.getByRole('heading', { name: 'Anonymous subject' })).toBeInTheDocument();
    expect(screen.getByText('Not linked to an account')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Linked account' })).not.toBeInTheDocument();
    expect(screen.getByText('No consent events for this subject.')).toBeInTheDocument();
    expect(screen.queryByText('Last decision')).not.toBeInTheDocument();
  });

  it('uses the first event for the policy when decisions share a timestamp', async () => {
    getSubjectDetailMock.mockResolvedValueOnce({
      subject,
      history: [entry('analytics', false, 'version-b'), entry('analytics', true, 'version-a')],
    });

    await renderHistory();

    expect(screen.getByText('AR')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Linked account' })).toHaveAttribute(
      'href',
      '/users/account-1'
    );
    expect(screen.getByRole('heading', { name: 'Audit trail (2 events)' })).toBeInTheDocument();
    expect(screen.getAllByText('version-b')).toHaveLength(2);
    expect(screen.getByText('version-a')).toBeInTheDocument();
    const [, latest, earlier] = screen.getAllByRole('row');
    expect(within(latest).getByText('Withdrawn')).toBeInTheDocument();
    expect(within(latest).getByText('Analytics')).toBeInTheDocument();
    expect(within(earlier).getByText('Granted')).toBeInTheDocument();
  });

  it('keeps a single decision without a recorded version visible', async () => {
    getSubjectDetailMock.mockResolvedValueOnce({
      subject,
      history: [entry('marketing', true, null)],
    });

    await renderHistory();

    expect(screen.getByRole('heading', { name: 'Audit trail (1 event)' })).toBeInTheDocument();
    expect(screen.getAllByText('—')).toHaveLength(2);
    expect(within(screen.getByRole('table')).getByText('Marketing')).toBeInTheDocument();
  });

  it('displays unfamiliar category names exactly as recorded', async () => {
    const categories = ['future-option', '__proto__', 'constructor', 'toString'];
    getSubjectDetailMock.mockResolvedValueOnce({
      subject,
      history: categories.map((name) => entry(name, false, 'old')),
    });

    await renderHistory();

    const table = within(screen.getByRole('table'));
    for (const name of categories) expect(table.getByText(name)).toBeInTheDocument();
  });

  it('associates the five column headings with the original decision details', async () => {
    const recorded = entry('analytics', true, '');
    getSubjectDetailMock.mockResolvedValueOnce({
      subject,
      history: [{ ...recorded, source: 'mobile' }, entry('marketing', false, null)],
    });

    await renderHistory();

    const table = within(screen.getByRole('table'));
    expect(table.getAllByRole('columnheader').map((th) => th.textContent)).toEqual([
      'When',
      'Category',
      'Decision',
      'Source',
      'Policy',
    ]);
    const [, first, second] = table.getAllByRole('row');
    const cells = within(first).getAllByRole('cell');
    expect(cells).toHaveLength(5);
    expect(cells[0].querySelector('time')).toHaveAttribute('dateTime', '2025-12-31T23:59:58.000Z');
    expect(cells[0]).toHaveTextContent('Dec 31, 2025, 11:59:58 PM');
    expect(cells.slice(1).map((cell) => cell.textContent)).toEqual([
      'Analytics',
      'Granted',
      'mobile',
      '',
    ]);
    expect(
      within(second)
        .getAllByRole('cell')
        .slice(1)
        .map((cell) => cell.textContent)
    ).toEqual(['Marketing', 'Withdrawn', 'web', '—']);
  });
});

test('status labels remain distinct after an interrupted render', () => {
  const interruption = new Error('render interrupted');
  expect(() =>
    consentBadges(() => {
      throw interruption;
    })
  ).toThrow(interruption);
  const badges = consentBadges(createElement);
  const { states } = consentLayout();
  expect(Object.keys(badges)).toEqual(['granted', 'withdrawn', 'unset']);
  for (const key of ['granted', 'withdrawn', 'unset'] as const) {
    const { container, unmount } = render(badges[key]);
    expect(container.querySelector('span')).toHaveTextContent(states[key]);
    unmount();
  }
});

test('current state, latest decision and read-only note stay separate from the event rows', async () => {
  getSubjectDetailMock.mockResolvedValueOnce({
    subject,
    history: [entry('marketing', true, ''), entry('analytics', false, 'older')],
  });
  await renderHistory();
  expect(screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual([
    'Current state',
    'Subject',
    'Why read-only',
    'Audit trail (2 events)',
  ]);
  const current = screen.getByRole('heading', { name: 'Current state' }).parentElement;
  expect(current).toHaveTextContent('AnalyticsWithdrawnMarketingNot set');
  const facts = screen.getByRole('heading', { name: 'Subject' }).parentElement;
  expect(facts).toHaveTextContent('Last decisionDec 31, 2025, 11:59:58 PM');
  expect(facts?.textContent).toMatch(/Policy version$/);
  expect(screen.getByText(/Consent can only be changed/)).toHaveTextContent('it never edits it.');
  expect(screen.getByRole('link', { name: 'Back to consent' })).toHaveAttribute('href', '/consent');
});

test('the detail heading rejects invalid event counts and recovers after a failed element', () => {
  const item = createElement('span');
  const model = {
    back: item,
    header: item,
    analytics: item,
    marketing: item,
    latest: null,
    lock: item,
    count: 0,
    trail: item,
  };
  const draw = jest.fn();
  for (const count of [-1, 0.5, NaN, Infinity, 2 ** 32]) {
    expect(() => consentDetail({ ...model, count }, draw)).toThrow('Invalid history length');
  }
  expect(draw).not.toHaveBeenCalled();
  const interruption = new Error('read-only view interrupted');
  expect(() =>
    consentDetail(model, () => {
      throw interruption;
    })
  ).toThrow(interruption);
  const { container } = render(consentDetail(model, createElement));
  expect(container).toHaveTextContent('Audit trail (0 events)');
  expect(container).not.toHaveTextContent('Policy version');
});

test('an empty display name does not replace the identifier or create an account link', async () => {
  getSubjectDetailMock.mockResolvedValueOnce({
    subject: { ...subject, email: '', userId: '' },
    history: [],
  });
  await renderHistory();
  const banner = screen.getByRole('banner');
  expect(within(banner).getByRole('heading', { level: 1 })).toBeEmptyDOMElement();
  expect(within(banner).getByText('—')).toHaveAttribute('aria-hidden', 'true');
  expect(within(banner).getByText(subject.consentId)).toBeInTheDocument();
  expect(within(banner).getByText('Not linked to an account')).toBeInTheDocument();
  expect(within(banner).queryByRole('link')).not.toBeInTheDocument();
});

test('register and history keep UTC times around midnight, noon and leap days', () => {
  for (const ms of [
    -8.64e15,
    -1,
    0,
    43_200_000,
    Date.UTC(2024, 1, 29, 23, 59, 59),
    8.64e15,
    Number.NaN,
  ]) {
    for (const seconds of [false, true]) {
      const expected = new Date(ms).toLocaleString('en-US', {
        month: 'short',
        day: 'numeric',
        year: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
        second: seconds ? '2-digit' : undefined,
        timeZone: 'UTC',
      });
      expect(consentDate(ms, seconds)).toBe(expected);
    }
  }
});
