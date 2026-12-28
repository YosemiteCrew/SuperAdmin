import { render, screen, within } from '@testing-library/react';
import { axe, toHaveNoViolations } from 'jest-axe';

expect.extend(toHaveNoViolations);

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...a: unknown[]) => requireSuperAdminMock(...a),
}));

const getDataRequestMock = jest.fn();
jest.mock('@/app/features/dataRequests/store', () => ({
  getDataRequest: (...a: unknown[]) => getDataRequestMock(...a),
}));

const collectSubjectDataMock = jest.fn();
jest.mock('@/app/features/dataRequests/subjectData', () => ({
  collectSubjectData: (...a: unknown[]) => collectSubjectDataMock(...a),
}));

jest.mock('@/app/(routes)/(dashboard)/privacy/requests/[id]/actions', () => ({
  exportSubjectDataAction: jest.fn(),
  eraseSubjectDataAction: jest.fn(),
}));

jest.mock('next/navigation', () => ({
  notFound: jest.fn(() => {
    throw new Error('NEXT_NOT_FOUND');
  }),
}));

const REQUEST = {
  id: 'dr_1',
  subjectEmail: 'jordan.rivers@example.com',
  type: 'access',
  status: 'in_progress',
  notes: null,
  receivedAt: new Date('2026-08-10T00:00:00.000Z'),
  dueAt: new Date('2026-09-09T00:00:00.000Z'),
  fulfilledAt: null,
  handledBy: null,
  createdAt: new Date('2026-08-10T00:00:00.000Z'),
  updatedAt: new Date('2026-08-10T00:00:00.000Z'),
};

function dossier(over: Record<string, unknown> = {}) {
  return {
    exportedAt: '2026-09-05T00:00:00.000Z',
    subjectEmail: 'jordan.rivers@example.com',
    lead: {
      id: 'lead_1',
      email: 'jordan.rivers@example.com',
      name: 'Jordan Rivers',
      company: 'Rivers Veterinary Practice',
      phone: '+44 20 7946 0100',
      newsletterConsent: true,
      consentAt: '2026-06-14T09:12:00.000Z',
      consentSource: 'https://www.example.com/contact-us',
      createdAt: '2026-06-14T09:12:00.000Z',
      requests: [
        {
          id: 'cr_1',
          subject: 'Pricing for a three-vet practice',
          message: 'What does onboarding look like?',
          sourceUrl: 'https://www.example.com/contact-us',
          status: 'closed',
          createdAt: '2026-06-14T09:12:00.000Z',
        },
      ],
    },
    consent: [
      {
        id: 'cs_1',
        consentId: 'device-9f2a41',
        userId: 'st_user_4471',
        createdAt: '2026-05-02T10:00:00.000Z',
        events: [
          {
            category: 'marketing',
            granted: false,
            source: 'web',
            policyVersion: 'v3',
            userAgent: 'Mozilla/5.0',
            at: '2026-06-02T10:00:00.000Z',
          },
        ],
      },
    ],
    dataRequests: [
      {
        id: 'dr_1',
        type: 'access',
        status: 'in_progress',
        notes: 'Identity confirmed by reply from the address on file.',
        receivedAt: '2026-08-10T00:00:00.000Z',
        dueAt: '2026-09-09T00:00:00.000Z',
        fulfilledAt: null,
      },
    ],
    ...over,
  };
}

async function renderPage(id = 'dr_1') {
  const mod = await import('@/app/(routes)/(dashboard)/privacy/requests/[id]/page');
  const ui = await mod.default({ params: Promise.resolve({ id }) });
  return render(ui);
}

beforeEach(() => {
  jest.clearAllMocks();
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin_1' });
  getDataRequestMock.mockResolvedValue(REQUEST);
  collectSubjectDataMock.mockResolvedValue(dossier());
});

describe('SubjectRecordPage', () => {
  it('gates on the super-admin check before reading the register', async () => {
    requireSuperAdminMock.mockRejectedValue(new Error('denied'));

    await expect(renderPage()).rejects.toThrow('denied');
    expect(getDataRequestMock).not.toHaveBeenCalled();
    expect(collectSubjectDataMock).not.toHaveBeenCalled();
  });

  it('is not found when the request id does not resolve', async () => {
    getDataRequestMock.mockResolvedValue(null);

    await expect(renderPage('gone')).rejects.toThrow('NEXT_NOT_FOUND');
  });

  it('collects the dossier for the address on the request row', async () => {
    await renderPage();

    expect(collectSubjectDataMock).toHaveBeenCalledWith('jordan.rivers@example.com');
  });

  it('keeps long addresses and submission text intact inside the wrapping record', async () => {
    const subjectEmail = 'w'.repeat(60) + '@example.test';
    const message = 'x'.repeat(512);
    const lead = dossier().lead;
    getDataRequestMock.mockResolvedValueOnce({ ...REQUEST, subjectEmail });
    collectSubjectDataMock.mockResolvedValueOnce(
      dossier({
        subjectEmail,
        lead: { ...lead, email: subjectEmail, requests: [{ ...lead.requests[0], message }] },
      })
    );

    const { container } = await renderPage();
    const record = container.firstElementChild;
    expect(record).toHaveClass('[overflow-wrap:anywhere]');
    const counters = container.querySelectorAll('section > header > span');
    expect(counters).toHaveLength(2);
    for (const counter of counters) expect(counter).toHaveClass('break-words');
    expect(record).toContainElement(screen.getByRole('heading', { level: 1, name: subjectEmail }));
    expect(record).toContainElement(screen.getByText(message));
    expect(collectSubjectDataMock).toHaveBeenCalledWith(subjectEmail);
  });

  it('shows the lead, its submissions, the consent history and prior requests', async () => {
    await renderPage();

    expect(
      screen.getByRole('heading', { level: 1, name: 'jordan.rivers@example.com' })
    ).toBeInTheDocument();
    expect(screen.getByText('Jordan Rivers')).toBeInTheDocument();
    expect(screen.getByText('Rivers Veterinary Practice')).toBeInTheDocument();
    expect(screen.getByText('Pricing for a three-vet practice')).toBeInTheDocument();
    expect(screen.getByText('What does onboarding look like?')).toBeInTheDocument();
    expect(screen.getByText(/device-9f2a41/)).toBeInTheDocument();
    expect(screen.getByText('withdrawn')).toBeInTheDocument();
    expect(
      screen.getByText('Identity confirmed by reply from the address on file.')
    ).toBeInTheDocument();
    expect(screen.getByText('(this request)')).toBeInTheDocument();
  });

  /**
   * The two summary lines on this page printed the enum values straight out of
   * the database, so a compliance record read `access · in_progress`. Both
   * enums have words elsewhere in the panel; these assert this page reaches for
   * the same ones, in both directions so the mapping cannot be quietly undone.
   */
  it('names the contact-submission status in words', async () => {
    await renderPage();

    expect(screen.getByText(/Closed/)).toBeInTheDocument();
    expect(screen.queryByText(/\bclosed\b/)).not.toBeInTheDocument();
  });

  it('names the data-request type and status in words', async () => {
    await renderPage();

    const related = screen.getByText(/Access ·/);
    expect(related).toHaveTextContent(/Access · In progress/);
    expect(screen.queryByText(/\baccess · in_progress\b/)).not.toBeInTheDocument();
  });

  it('shows a status this panel does not know as itself rather than blank', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        dataRequests: [
          {
            id: 'dr_1',
            type: 'portability',
            status: 'escalated',
            notes: null,
            receivedAt: '2026-08-10T00:00:00.000Z',
            dueAt: '2026-09-09T00:00:00.000Z',
            fulfilledAt: null,
          },
        ],
      })
    );
    await renderPage();

    expect(screen.getByText(/portability · escalated/)).toBeInTheDocument();
  });

  // Every other date on this page is formatted in UTC. A bare toLocaleDateString
  // here would render in whatever locale the server runs under, so a build box
  // and a laptop would disagree about the date on a statutory record.
  it('dates the request in UTC, like every other date on the page', async () => {
    await renderPage();

    expect(screen.getByText(/received Aug 10, 2026, 12:00 AM/)).toBeInTheDocument();
  });

  it('offers the export and a way back to the queue', async () => {
    const { container } = await renderPage();

    expect(screen.getByRole('button', { name: /Export subject data/i })).toHaveClass(
      'yc-primary-button'
    );
    expect(screen.getByRole('link', { name: /Back to data requests/i })).toHaveAttribute(
      'href',
      '/privacy/requests'
    );
    expect(screen.getByRole('heading', { level: 1 })).toHaveClass('text-[color:var(--ink)]');
    expect(container.innerHTML).not.toMatch(
      /(?:text|bg|border|hover:text|hover:bg)-(?:gray|red|emerald|white|blue|amber)/
    );
  });

  // The erasure control is destructive and irreversible, so it appears only on
  // a request that asked for one. The action refuses on any other type anyway;
  // this stops the button being there to mis-click in the first place.
  it('does not offer erasure on a request that did not ask for it', async () => {
    await renderPage();

    expect(screen.getByRole('button', { name: /Export subject data/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Erase subject data' })).not.toBeInTheDocument();
  });

  it('offers erasure on an erasure request', async () => {
    getDataRequestMock.mockResolvedValue({ ...REQUEST, type: 'erasure' });

    await renderPage();

    expect(screen.getByRole('button', { name: 'Erase subject data' })).toBeInTheDocument();
  });

  it('says plainly when the panel holds nothing, rather than showing a blank panel', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({ lead: null, consent: [], dataRequests: [] })
    );

    await renderPage();

    expect(screen.getByText(/this address is not a marketing lead/i)).toBeInTheDocument();
    expect(
      screen.getByText(/no consent decisions are linked to this address/i)
    ).toBeInTheDocument();
  });

  it('warns on a section that could not be read instead of implying nothing is held', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({ consent: { error: 'This section could not be read at export time.' } })
    );

    const { container } = await renderPage();

    const consentPanel = within(container).getByText('Consent ledger').closest('section');
    expect(consentPanel).not.toBeNull();
    expect(within(consentPanel as HTMLElement).getByText(/could not be read/i)).toBeInTheDocument();
    // The sections that did read must still be shown in full.
    expect(screen.getByText('Jordan Rivers')).toBeInTheDocument();
  });

  it('distinguishes an empty ledger from an unreadable request history', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        consent: [],
        dataRequests: { error: 'This section could not be read at export time.' },
      })
    );
    await renderPage();
    const [lead, ledger, requests] = screen.getAllByRole('heading', { level: 2 });
    expect(lead).toHaveTextContent('Marketing lead and contact submissions');
    expect(lead.parentElement).toHaveTextContent(/^Marketing lead and contact submissions$/);
    expect(ledger.parentElement).toHaveTextContent(/^Consent ledger0$/);
    expect(requests.parentElement).toHaveTextContent(/^Rights requests from this address$/);
    expect(screen.getByText(/no consent decisions are linked/i)).toBeInTheDocument();
    expect(screen.getByText(/This section could not be read/i)).toBeInTheDocument();
  });

  it('shows UTC dates on both sides of midnight and keeps the selected request marked', async () => {
    const row = dossier().dataRequests[0];
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        dataRequests: [
          { ...row, receivedAt: '2024-03-01T00:59:59+01:00', dueAt: '2024-03-01T00:00:00Z' },
          { ...row, id: 'other', receivedAt: 'invalid', notes: null },
        ],
      })
    );
    await renderPage();
    const title = screen.getByRole('heading', { name: 'Rights requests from this address' });
    expect(title.parentElement).toHaveTextContent(/^Rights requests from this address2$/);
    const marked = screen.getByText('(this request)').closest('li');
    expect(marked).toHaveTextContent('Feb 29, 2024, 11:59 PM');
    expect(marked).toHaveTextContent('due Mar 1, 2024, 12:00 AM');
    expect(screen.getByText(/Invalid Date/)).not.toHaveTextContent('(this request)');
  });

  it('keeps request types and statuses separate when showing older records', async () => {
    const row = dossier().dataRequests[0];
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        dataRequests: [
          { ...row, id: 'first', type: 'objection', status: 'in_progress' },
          { ...row, id: 'second', type: 'received', status: 'access' },
          { ...row, id: 'third', type: '__proto__', status: 'constructor' },
          { ...row, id: 'fourth', type: 'rectification', status: 'rejected' },
        ],
      })
    );
    await renderPage();
    const card = screen
      .getByRole('heading', { name: 'Rights requests from this address' })
      .closest('section');
    if (!card) throw new Error('Missing request history');
    const rows = within(card).getAllByRole('listitem');
    expect(rows).toHaveLength(4);
    expect(rows[0]).toHaveTextContent('Objection · In progress');
    expect(rows[1]).toHaveTextContent('received · access');
    expect(rows[2]).toHaveTextContent('__proto__ · constructor');
    expect(rows[3]).toHaveTextContent('Rectification · Rejected');
  });

  it('keeps the selection and literal notes with the matching history item', async () => {
    const row = dossier().dataRequests[0];
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        dataRequests: [
          { ...row, id: 'older', type: 'custom type', status: 'pending review', notes: '' },
          { ...row, notes: '<b>Selected</b> & reviewed' },
          { ...row, id: 'another', notes: 'Prior response' },
        ],
      })
    );
    await renderPage();
    const card = screen
      .getByRole('heading', { name: 'Rights requests from this address' })
      .closest('section');
    if (!card) throw new Error('Missing request history');
    const [first, selected, last] = within(card).getAllByRole('listitem');
    expect(first).toHaveTextContent('custom type · pending review');
    expect(first).not.toHaveTextContent('(this request)');
    expect(first.querySelector('p')).toBeNull();
    expect(selected).toHaveTextContent('(this request)');
    expect(within(selected).getByText('<b>Selected</b> & reviewed')).toBeInTheDocument();
    expect(selected.querySelector('b')).toBeNull();
    expect(last).not.toHaveTextContent('(this request)');
    expect(within(last).getByText('Prior response')).toBeInTheDocument();
  });

  it('retains the empty request list when the dossier has no matching rows', async () => {
    collectSubjectDataMock.mockResolvedValue(dossier({ dataRequests: [] }));
    await renderPage();
    const title = screen.getByRole('heading', { name: 'Rights requests from this address' });
    expect(title.parentElement).toHaveTextContent(/^Rights requests from this address0$/);
    const card = title.closest('section');
    if (!card) throw new Error('Missing request history');
    const list = within(card).getByRole('list');
    expect(list).toBeEmptyDOMElement();
    expect(screen.queryByText('(this request)')).not.toBeInTheDocument();
  });

  it('ties each change to its own account, timestamp and policy in the supplied order', async () => {
    const record = dossier().consent[0];
    const event = record.events[0];
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        consent: [
          {
            ...record,
            userId: 'account <one>',
            events: [
              { ...event, at: '2024-01-01T00:00:00Z', source: 'form', policyVersion: '<earlier>' },
              { ...event, granted: true, source: 'panel', policyVersion: null },
            ],
          },
          { ...record, id: 'cs_2', consentId: 'second', userId: null, events: [] },
        ],
      })
    );
    await renderPage();
    const first = screen.getByText(/linked account account <one>/).closest('li');
    if (!first) throw new Error('Missing consent entry');
    const [withdrawal, grant] = within(first).getAllByRole('listitem');
    expect(withdrawal).toHaveTextContent(
      'Jan 1, 2024, 12:00 AM · marketing · withdrawn · form · policy <earlier>'
    );
    expect(grant).toHaveTextContent('marketing · granted · panel');
    expect(grant).not.toHaveTextContent('policy');
    const second = screen.getByText(/Consent id second/).closest('li');
    if (!second) throw new Error('Missing second consent entry');
    expect(second).not.toHaveTextContent('linked account');
    expect(within(second).getByRole('list')).toBeEmptyDOMElement();
  });

  it('does not expose agent details or a policy label for a blank version', async () => {
    const record = dossier().consent[0];
    const event = { ...record.events[0], policyVersion: '', userAgent: 'not-for-display' };
    collectSubjectDataMock.mockResolvedValue(
      dossier({ consent: [{ ...record, events: [event] }] })
    );
    await renderPage();
    const row = screen.getByText('withdrawn').closest('li');
    expect(row).toHaveTextContent('withdrawn · web');
    expect(row).not.toHaveTextContent('policy');
    expect(screen.queryByText(/not-for-display/)).not.toBeInTheDocument();
  });

  it('keeps the original source and literal contact text with each submission', async () => {
    const lead = dossier().lead;
    const message = lead.requests[0];
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        lead: {
          ...lead,
          requests: [
            { ...message, sourceUrl: 'source <one>', message: 'First\nrow' },
            {
              ...message,
              id: 'second',
              status: 'custom',
              subject: '',
              sourceUrl: null,
              message: 'No <b>markup</b>',
            },
          ],
        },
      })
    );
    await renderPage();
    const group = screen.getByRole('heading', { name: 'Contact submissions (2)' }).parentElement;
    if (!group) throw new Error('Missing contact submissions');
    const [first, second] = within(group).getAllByRole('listitem');
    expect(first).toHaveTextContent('Closed · source <one>');
    expect(first).toHaveTextContent(message.subject);
    expect(first.lastElementChild?.textContent).toBe('First\nrow');
    expect(second).not.toHaveTextContent('source <one>');
    expect(second).toHaveTextContent('custom');
    expect(second.querySelectorAll('p')).toHaveLength(2);
    expect(second.lastElementChild?.textContent).toBe('No <b>markup</b>');
    expect(second.querySelector('b')).toBeNull();
  });

  it('keeps an empty company distinct from a missing phone and a lead without submissions', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({
        lead: {
          ...dossier().lead,
          company: '',
          phone: null,
          requests: [],
          newsletterConsent: false,
        },
      })
    );
    await renderPage();
    expect(screen.getByText('Company').nextElementSibling).toBeEmptyDOMElement();
    expect(screen.getByText('Phone').nextElementSibling).toHaveTextContent('—');
    expect(screen.getByText('Newsletter').nextElementSibling).toHaveTextContent('Not subscribed');
    expect(screen.getByRole('heading', { name: 'Contact submissions (0)' })).toBeVisible();
    expect(
      screen.getByText('Nothing held: no contact-form submissions from this address.')
    ).toBeVisible();
  });

  it('reports all unreadable sections without offering an empty answer', async () => {
    const failure = { error: 'This section could not be read at export time.' };
    collectSubjectDataMock.mockResolvedValue(
      dossier({ lead: failure, consent: failure, dataRequests: failure })
    );
    await renderPage();
    const warnings = screen.getAllByText(/This section could not be read/);
    expect(warnings).toHaveLength(3);
    for (const warning of warnings) {
      expect(warning).toHaveTextContent('re-run the export before answering');
      expect(warning).toHaveClass('text-[color:var(--danger-text)]');
    }
    expect(screen.queryByText(/Nothing held/)).not.toBeInTheDocument();
    expect(screen.queryByRole('list')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Export subject data' })).toBeVisible();
  });

  it('preserves readable requests while the other sections are unavailable or absent', async () => {
    collectSubjectDataMock.mockResolvedValue(
      dossier({ lead: null, consent: { error: 'This section could not be read at export time.' } })
    );
    await renderPage();
    expect(screen.getByText('Nothing held: this address is not a marketing lead.')).toHaveClass(
      'text-[color:var(--ink-muted)]'
    );
    expect(screen.getAllByText(/This section could not be read/)).toHaveLength(1);
    expect(screen.getByText('(this request)')).toBeVisible();
    expect(screen.queryByText(/no consent decisions/)).not.toBeInTheDocument();
  });

  it('has no detectable accessibility violations', async () => {
    const { container } = await renderPage();

    expect(await axe(container)).toHaveNoViolations();
  });
});
