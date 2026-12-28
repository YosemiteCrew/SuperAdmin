import { render, screen, within } from '@testing-library/react';

jest.mock('server-only', () => ({}));

jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: jest.fn(async () => ({ userId: 'admin-1' })),
}));
jest.mock('@/app/features/contact/link', () => ({
  linkEmailsToAccounts: jest.fn(async () => new Map()),
}));
jest.mock('@/app/(routes)/(dashboard)/crm/requests/StatusControl', () => ({
  StatusControl: () => null,
}));

const listMock = jest.fn();
const countMock = jest.fn();
jest.mock('@/app/features/contact/store', () => ({
  ...jest.requireActual('@/app/features/contact/store'),
  listContactRequests: (...args: unknown[]) => listMock(...args),
  countRequestsByStatus: () => countMock(),
}));

const PAGE = '@/app/(routes)/(dashboard)/crm/requests/page';

async function renderPage(status?: string) {
  const mod = await import(PAGE);
  render(await mod.default({ searchParams: Promise.resolve(status ? { status } : {}) }));
}

beforeEach(() => {
  jest.clearAllMocks();
  listMock.mockResolvedValue({ requests: [], nextCursor: null });
  countMock.mockResolvedValue({ new: 2, in_progress: 0, closed: 1, spam: 442 });
});

describe('Contact requests page', () => {
  it('puts Spam after All, with its own count', async () => {
    await renderPage();

    const tabs = screen.getAllByRole('link').map((link) => link.textContent);
    expect(tabs).toEqual(['New2', 'In progress', 'Closed1', 'All', 'Spam442']);
    expect(screen.getByRole('link', { name: 'Spam 442' })).toHaveAttribute(
      'href',
      '/crm/requests?status=spam'
    );
  });

  it('asks the store for everything but spam on All', async () => {
    await renderPage('all');
    expect(listMock).toHaveBeenCalledWith({ status: undefined, cursor: undefined });
  });

  it('lists spam only under the Spam filter', async () => {
    await renderPage('spam');
    expect(listMock).toHaveBeenCalledWith({ status: 'spam', cursor: undefined });
  });
});

const submitted = new Date('2026-04-04T18:30:00Z');
const lead = {
  id: 'item-1',
  name: 'Jo Team',
  email: 'Jo@Example.invalid',
  status: 'new',
  company: 'Example',
  phone: '000',
  subject: 'Help & support',
  message: 'Please delete my account.',
  newsletterConsent: false,
  createdAt: submitted,
  consentAt: submitted,
};

it('keeps linked accounts, phone numbers and request flags on the correct card', async () => {
  const { linkEmailsToAccounts } = await import('@/app/features/contact/link');
  jest
    .mocked(linkEmailsToAccounts)
    .mockResolvedValueOnce(
      new Map([['jo@example.invalid', { userId: 'member', signedUpAt: submitted.getTime() }]])
    );
  listMock.mockResolvedValueOnce({
    requests: [
      lead,
      {
        ...lead,
        id: 'item-2',
        name: null,
        email: 'a.b@example.invalid',
        company: null,
        phone: null,
        subject: null,
        message: 'A different question',
        newsletterConsent: true,
        consentAt: null,
        status: 'in_progress',
      },
    ],
    nextCursor: 'after_2',
  });
  await renderPage('all');
  expect(linkEmailsToAccounts).toHaveBeenCalledWith(['Jo@Example.invalid', 'a.b@example.invalid']);
  const [first, second] = screen.getAllByRole('article').map((element) => within(element));
  expect(first.getByText('JT')).toHaveAttribute('aria-hidden', 'true');
  expect(first.getByText('Jo@Example.invalid · Example · 000')).toBeVisible();
  expect(first.getByText('Help & support')).toBeVisible();
  expect(first.getByText('No newsletter consent')).toBeVisible();
  expect(first.getByRole('link', { name: /View account/ })).toHaveAttribute(
    'href',
    '/users/member'
  );
  expect(first.getByRole('link', { name: /Log it on the data-request form/ })).toHaveAttribute(
    'href',
    '/privacy/requests?fromContact=item-1&type=erasure'
  );
  expect(second.getByText('AB')).toBeVisible();
  expect(second.getByText('Newsletter opt-in')).toBeVisible();
  expect(second.getByText('Prospect (no account yet)')).toBeVisible();
  expect(second.queryByRole('link')).not.toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Next ->' })).toHaveAttribute(
    'href',
    '/crm/requests?cursor=after_2'
  );
});

it('preserves the reviewed filter, cursor and UTC timestamps on a subsequent page', async () => {
  listMock.mockResolvedValueOnce({
    requests: [{ ...lead, status: 'closed', newsletterConsent: true }],
    nextCursor: 'cursor_3',
  });
  const mod = await import(PAGE);
  render(
    await mod.default({ searchParams: Promise.resolve({ status: 'closed', cursor: 'cursor_2' }) })
  );
  expect(listMock).toHaveBeenCalledWith({ status: 'closed', cursor: 'cursor_2' });
  const card = screen.getByRole('article');
  expect(screen.getByRole('navigation', { name: 'Filter by status' })).toHaveClass('flex-wrap');
  for (const name of ['Filter by status', 'Pagination']) {
    const nav = screen.getByRole('navigation', { name });
    expect(nav.getAttributeNames()).toEqual(['class', 'aria-label']);
  }
  expect(card.querySelector('time')).toHaveAttribute('dateTime', submitted.toISOString());
  expect(card.querySelector('time')).toHaveTextContent('Apr 4, 2026, 6:30 PM');
  expect(within(card).getByText('Newsletter opt-in (Apr 4, 2026, 6:30 PM)')).toBeVisible();
  expect(screen.getByRole('link', { name: 'Next ->' })).toHaveAttribute(
    'href',
    '/crm/requests?status=closed&cursor=cursor_3'
  );
});

it('does not request account links when access is denied', async () => {
  const { requireSuperAdmin } = await import('@/app/config/backend');
  const { linkEmailsToAccounts } = await import('@/app/features/contact/link');
  const denied = new Error('no page');
  jest.mocked(requireSuperAdmin).mockRejectedValueOnce(denied);
  await expect(renderPage()).rejects.toBe(denied);
  expect(listMock).not.toHaveBeenCalled();
  expect(countMock).not.toHaveBeenCalled();
  expect(linkEmailsToAccounts).not.toHaveBeenCalled();
});
