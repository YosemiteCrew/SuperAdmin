import { fireEvent, render, screen, waitFor } from '@testing-library/react';

import { DataRequestFlag } from '@/app/(routes)/(dashboard)/crm/requests/DataRequestFlag';
import { logDataRequestAction } from '@/app/(routes)/(dashboard)/privacy/requests/actions';
import PrivacyRequestsPage from '@/app/(routes)/(dashboard)/privacy/requests/page';
import { requireSuperAdmin } from '@/app/config/backend';
import { getContactRequestEmail } from '@/app/features/contact/store';
import { getDataRequestStats, listDataRequests } from '@/app/features/dataRequests/store';

jest.mock('@/app/config/backend', () => ({ requireSuperAdmin: jest.fn() }));
jest.mock('@/app/features/contact/store', () => ({ getContactRequestEmail: jest.fn() }));
jest.mock('@/app/features/dataRequests/store', () => ({
  getDataRequestStats: jest.fn(async () => ({ total: 0, open: 0, overdue: 0 })),
  listDataRequests: jest.fn(async () => []),
}));
jest.mock('@/app/(routes)/(dashboard)/privacy/requests/actions', () => ({
  logDataRequestAction: jest.fn(),
  updateDataRequestStatusAction: jest.fn(),
}));

const contactId = 'case_123';
const email = 'reader@example.test';
const showPage = (params: { fromContact?: string | string[]; type?: string | string[] }) =>
  PrivacyRequestsPage({ searchParams: Promise.resolve(params) });

beforeEach(() => {
  jest.clearAllMocks();
  jest.mocked(getContactRequestEmail).mockResolvedValue(email);
  jest.mocked(logDataRequestAction).mockResolvedValue({ ok: true });
});

it('carries a marker into the form but records it only on manual submission', async () => {
  const marker = render(
    <DataRequestFlag
      contactId={contactId}
      email={email}
      subject={null}
      message={'Please delete\u2003my\u00a0account.'}
    />
  );
  const href = screen.getByRole('link').getAttribute('href');
  expect(href).toBe('/privacy/requests?fromContact=case_123&type=erasure');
  marker.unmount();
  const url = new URL(String(href), 'https://example.test');
  render(await showPage(Object.fromEntries(url.searchParams)));
  expect(requireSuperAdmin).toHaveBeenCalledWith('page');
  expect(getContactRequestEmail).toHaveBeenCalledWith(contactId);
  expect(screen.getByLabelText(/Subject email/i)).toHaveValue(email);
  expect(screen.getByLabelText(/^Type$/i)).toHaveValue('erasure');
  const received = screen.getByLabelText(/Received on/i);
  expect(received).toHaveValue('');
  fireEvent.change(received, { target: { value: '2026-04-04' } });
  expect(logDataRequestAction).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: /Log request/i }));
  await waitFor(() => expect(logDataRequestAction).toHaveBeenCalledTimes(1));
  expect(await screen.findByText(/Request logged/i)).toBeInTheDocument();
});

it('uses the last complete phrase within the form text limit', () => {
  const clip = (padding: string) => (
    <DataRequestFlag contactId={contactId} email={email} subject="" message={padding + ' DSAR'} />
  );
  const prefix = '🐾'.repeat(2996);
  const marker = render(clip(prefix));
  expect(screen.getByRole('link')).toHaveAttribute(
    'href',
    '/privacy/requests?fromContact=case_123&type=access'
  );
  marker.rerender(clip(prefix + 'x'));
  expect(screen.queryByRole('link')).toBeNull();
});

it.each([
  { fromContact: [contactId, contactId], type: ['erasure', 'access'] },
  { fromContact: '../invalid', type: 'unknown' },
  {},
])('keeps the form empty for ambiguous or absent fields %j', async (params) => {
  render(await showPage(params));
  expect(getContactRequestEmail).not.toHaveBeenCalled();
  expect(screen.getByLabelText(/Subject email/i)).toHaveValue('');
  expect(screen.getByLabelText(/^Type$/i)).toHaveValue('access');
  expect(logDataRequestAction).not.toHaveBeenCalled();
});

it('keeps the register and the form on the same UTC day when the reads cross midnight', async () => {
  const end = new Date('2028-02-28T23:59:59.999Z');
  jest.useFakeTimers({ now: end });
  try {
    jest.mocked(getDataRequestStats).mockImplementationOnce(async (instant) => {
      expect(instant).toEqual(end);
      jest.setSystemTime(new Date('2028-02-29T00:00:00.001Z'));
      return { total: 1, open: 1, overdue: 0 };
    });
    jest.mocked(listDataRequests).mockResolvedValueOnce([
      {
        id: 'submitted',
        type: 'access',
        subjectEmail: 'queue@example.test',
        status: 'received',
        dueAt: new Date('2028-02-29T00:00:00Z'),
        receivedAt: new Date('2028-01-29T00:00:00Z'),
        notes: null,
        fulfilledAt: null,
        handledBy: null,
        createdAt: end,
        updatedAt: end,
      },
    ]);

    render(await showPage({ fromContact: contactId, type: 'access' }));
    expect(screen.getByText('Due in 1 day')).toBeInTheDocument();
    expect(screen.getByLabelText(/Received on/i)).toHaveAttribute('max', '2028-02-29');
    expect(screen.getByRole('link', { name: 'queue@example.test' })).toHaveAttribute(
      'href',
      '/privacy/requests/submitted'
    );
    expect(screen.getByLabelText('Subject email')).toHaveValue(email);
    expect(logDataRequestAction).not.toHaveBeenCalled();
  } finally {
    jest.useRealTimers();
  }
});

it('does not resolve a contact when the page is denied', async () => {
  jest.mocked(requireSuperAdmin).mockRejectedValueOnce(new Error('Denied'));
  await expect(showPage({ fromContact: contactId, type: 'erasure' })).rejects.toThrow('Denied');
  expect(getContactRequestEmail).not.toHaveBeenCalled();
  expect(logDataRequestAction).not.toHaveBeenCalled();
});

it.each([0, 3])(
  'keeps the overdue count visible above the form for %i overdue',
  async (overdue) => {
    jest.mocked(getDataRequestStats).mockResolvedValueOnce({ total: 12, open: 5, overdue });
    render(await showPage({}));
    const title = screen.getByRole('heading', { name: 'Data requests', level: 1 });
    const caption = screen.getByText('Overdue');
    const count = caption.nextElementSibling;
    expect(count).toHaveTextContent(String(overdue));
    expect(screen.getByText('Total').nextElementSibling).toHaveTextContent('12');
    expect(screen.getByText('Open').nextElementSibling).toHaveTextContent('5');
    expect(count).toHaveClass(
      overdue ? 'text-[color:var(--danger-text)]' : 'text-[color:var(--ink)]'
    );
    expect(title.compareDocumentPosition(caption) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const field = screen.getByLabelText(/Subject email/i);
    expect(caption.compareDocumentPosition(field) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(logDataRequestAction).not.toHaveBeenCalled();
  }
);
