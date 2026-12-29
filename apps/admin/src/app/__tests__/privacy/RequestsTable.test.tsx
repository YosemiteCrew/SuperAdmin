import React from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { DataRequest } from '@superadmin/database';

jest.mock('@superadmin/database', () => ({
  prisma: {},
}));

jest.mock('@/app/(routes)/(dashboard)/privacy/requests/actions', () => ({
  logDataRequestAction: jest.fn(),
  updateDataRequestStatusAction: jest.fn(),
}));

import {
  RequestList,
  type RequestRow,
} from '@/app/(routes)/(dashboard)/privacy/requests/RequestList';
import { RequestsTable } from '@/app/(routes)/(dashboard)/privacy/requests/RequestsTable';
import {
  logDataRequestAction,
  updateDataRequestStatusAction,
} from '@/app/(routes)/(dashboard)/privacy/requests/actions';

const mockLog = logDataRequestAction as jest.MockedFunction<typeof logDataRequestAction>;
const mockUpdate = updateDataRequestStatusAction as jest.MockedFunction<
  typeof updateDataRequestStatusAction
>;

// Fixed reference instant used for every deadline computation in these tests.
const NOW = new Date('2026-07-04T12:00:00.000Z');
const NOW_MS = NOW.getTime();

function makeRequest(overrides: Partial<DataRequest> = {}): DataRequest {
  return {
    id: 'dr_1',
    subjectEmail: 'person@example.com',
    type: 'access',
    status: 'received',
    notes: null,
    receivedAt: new Date('2026-07-01T00:00:00.000Z'),
    dueAt: new Date('2026-07-31T00:00:00.000Z'),
    fulfilledAt: null,
    handledBy: null,
    createdAt: new Date('2026-07-01T00:00:00.000Z'),
    updatedAt: new Date('2026-07-01T00:00:00.000Z'),
    ...overrides,
  };
}

beforeEach(() => {
  jest.clearAllMocks();
});

describe('RequestsTable', () => {
  it('passes just the display fields and update identity to the interactive list', () => {
    const request = makeRequest({ notes: 'Follow up', handledBy: 'reviewer' });
    const list = RequestsTable({ requests: [request], nowMs: NOW_MS });
    expect(list.props.requests).toStrictEqual([
      {
        id: request.id,
        subjectEmail: request.subjectEmail,
        type: 'Access',
        status: 'received',
        received: '7/1/2026',
        deadline: { days: 27, tone: 'later' },
      },
    ]);
  });

  it('only replaces exact known request types and preserves the original text otherwise', () => {
    const types = [
      'erasure',
      'objection',
      'rectification',
      'constructor',
      '__proto__',
      'toString',
      'access ',
      'Access',
      'x\ud800y',
      'review\u0000me',
    ];
    const requests = types.map((type, index) => makeRequest({ id: String(index), type }));
    const list = RequestsTable({ requests, nowMs: NOW_MS });
    expect(list.props.requests.map((row: { type: string }) => row.type)).toEqual([
      'Erasure',
      'Objection',
      'Rectification',
      ...types.slice(3),
    ]);
  });

  it('reads only the display fields in order and leaves a closed deadline untouched', () => {
    const seen: string[] = [];
    const dueAt = new Date(NOW_MS);
    const readTime = jest.spyOn(dueAt, 'getTime');
    const request = new Proxy(makeRequest({ status: 'rejected', dueAt }), {
      get(row, field, receiver) {
        seen.push(String(field));
        return Reflect.get(row, field, receiver);
      },
    });

    const list = RequestsTable({ requests: [request], nowMs: NOW_MS });
    expect(seen).toEqual(['status', 'id', 'subjectEmail', 'type', 'receivedAt', 'dueAt']);
    expect(readTime).not.toHaveBeenCalled();
    expect(list.props.requests[0]).toMatchObject({ status: 'rejected', deadline: null });
  });

  it('finishes reading the queue before calculating badges and recovers after an error', () => {
    const row: RequestRow = RequestsTable({ requests: [makeRequest()], nowMs: NOW_MS }).props
      .requests[0];
    const readDays = jest.fn(() => 3);
    const first: RequestRow = {
      ...row,
      deadline: {
        get days() {
          return readDays();
        },
        tone: 'soon',
      },
    };
    const failure = new Error('Second request unavailable');
    const second = {
      ...row,
      get id(): string {
        throw failure;
      },
    };
    const maxReceivedOn = '2026-07-05';
    expect(() => RequestList({ requests: [first, second], maxReceivedOn })).toThrow(failure);
    expect(readDays).not.toHaveBeenCalled();

    render(RequestList({ requests: [first], maxReceivedOn }));
    expect(readDays).toHaveBeenCalledTimes(1);
    expect(screen.getByText('Due in 3 days')).toBeInTheDocument();
  });

  it('stops at a failed calendar display and recovers for the next subject', () => {
    const problem = new Error('Unavailable calendar');
    const receivedAt = new Date(NOW_MS);
    jest.spyOn(receivedAt, 'toLocaleDateString').mockImplementationOnce(() => {
      throw problem;
    });
    const first = makeRequest({ receivedAt });
    const second = makeRequest({ id: 'later' });
    const due = jest.spyOn(first.dueAt, 'getTime');
    const format = jest.spyOn(second.receivedAt, 'toLocaleDateString');
    expect(() => RequestsTable({ requests: [first, second], nowMs: NOW_MS })).toThrow(problem);
    expect(due).not.toHaveBeenCalled();
    expect(format).not.toHaveBeenCalled();
    const list = RequestsTable({ requests: [second], nowMs: NOW_MS });
    expect(list.props.requests).toHaveLength(1);
    expect(list.props.requests[0].id).toBe('later');
    expect(format).toHaveBeenCalledTimes(1);
  });

  it('uses the same whole millisecond for each row and keeps the original order', () => {
    const dueAt = new Date(0);
    const requests = [makeRequest({ id: 'later', dueAt }), makeRequest({ id: 'earlier', dueAt })];
    for (const nowMs of [-0.75, 0.75]) {
      const list = RequestsTable({ requests, nowMs });
      expect(list.type).toBe(RequestList);
      expect(list.props.requests.map((row) => row.id)).toEqual(['later', 'earlier']);
      expect(list.props.requests.map((row) => row.deadline)).toEqual([
        { days: 0, tone: 'soon' },
        { days: 0, tone: 'soon' },
      ]);
    }
  });

  it('keeps gaps in the source list and still rejects an explicit missing record', () => {
    const requests = new Array<DataRequest>(3);
    requests[1] = makeRequest();
    const rows = RequestsTable({ requests, nowMs: NOW_MS }).props.requests;
    expect(rows).toHaveLength(3);
    expect(Object.hasOwn(rows, 0)).toBe(false);
    expect(rows[1].id).toBe('dr_1');
    expect(Object.hasOwn(rows, 2)).toBe(false);

    Object.defineProperty(requests, 0, { value: undefined });
    expect(() => RequestsTable({ requests, nowMs: NOW_MS })).toThrow();
  });

  it('sets the input ceiling to the next UTC day without altering the prefill', () => {
    const prefill = { subjectEmail: 'form@example.test', type: 'access' } as const;
    for (const [nowMs, expected] of [
      [Date.UTC(2024, 1, 28, 23, 59, 59, 999), '2024-02-29'],
      [Date.UTC(2024, 1, 29), '2024-03-01'],
      [Date.UTC(2026, 11, 31), '2027-01-01'],
      [-86_400_000.9, '1970-01-01'],
    ] as const) {
      const list = RequestsTable({ requests: [], nowMs, prefill });
      expect(list.props.maxReceivedOn).toBe(expected);
      expect(list.props.prefill).toBe(prefill);
    }
  });

  it('reports an invalid next day only after projecting the request rows', () => {
    const request = makeRequest();
    const format = jest.spyOn(request.receivedAt, 'toLocaleDateString');
    expect(() => RequestsTable({ requests: [request], nowMs: 8.64e15 })).toThrow(
      'Invalid time value'
    );
    expect(format).toHaveBeenCalledTimes(1);
  });

  it('keeps screen-reader status labels inside the scrolling table on narrow screens', () => {
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);

    const frame = screen.getByRole('table').parentElement;
    const label = screen.getByText('Status for person@example.com');
    expect(frame).toHaveClass('relative', 'overflow-x-auto');
    expect(frame).toContainElement(label);
    expect(screen.getByRole('combobox', { name: 'Status for person@example.com' })).toHaveValue(
      'received'
    );
  });

  it('shows empty state when there are no requests', () => {
    render(<RequestsTable requests={[]} nowMs={NOW_MS} />);
    expect(screen.getByText(/No data-subject requests logged yet/)).toBeInTheDocument();
  });

  it('renders subject email and type label', () => {
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);
    expect(screen.getByText('person@example.com')).toBeInTheDocument();
    // "Access" also appears as an <option> in the log form's type select, so
    // scope the assertion to the row cell.
    const typeCells = screen.getAllByText('Access').filter((el) => el.tagName === 'TD');
    expect(typeCells).toHaveLength(1);
  });

  it('renders the received calendar day in UTC', () => {
    const formatDate = jest
      .spyOn(Date.prototype, 'toLocaleDateString')
      .mockImplementation((_locales, options) =>
        options?.timeZone === 'UTC' ? '3/1/2026' : '2/28/2026'
      );

    try {
      render(
        <RequestsTable
          requests={[makeRequest({ receivedAt: new Date('2026-03-01T00:00:00.000Z') })]}
          nowMs={NOW_MS}
        />
      );
      expect(screen.getByText('3/1/2026')).toBeInTheDocument();
      expect(screen.queryByText('2/28/2026')).not.toBeInTheDocument();
      expect(formatDate).toHaveBeenCalledWith('en-US', { timeZone: 'UTC' });
    } finally {
      formatDate.mockRestore();
    }
  });

  it('links the subject to that request\u2019s record, so the panel record is one click away', () => {
    render(<RequestsTable requests={[makeRequest({ id: 'dr_42' })]} nowMs={NOW_MS} />);
    const link = screen.getByRole('link', { name: 'person@example.com' });
    expect(link).toHaveAttribute('href', '/privacy/requests/dr_42');
  });

  it('shows a "Due in N days" badge for an open request before its deadline', () => {
    // dueAt is 2026-07-31, now is 2026-07-04 -> 27 days.
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);
    expect(screen.getByText(/Due in 27 days/)).toBeInTheDocument();
  });

  it('shows an "Overdue by N days" badge for an open request past its deadline', () => {
    const req = makeRequest({ dueAt: new Date('2026-07-01T12:00:00.000Z') });
    render(<RequestsTable requests={[req]} nowMs={NOW_MS} />);
    expect(screen.getByText(/Overdue by 3 days/)).toBeInTheDocument();
  });

  it('uses the same instant for both sides of the deadline and the seven-day warning', () => {
    const week = 7 * 86_400_000;
    const requests = [-1, 0, week, week + 1].map((offset) =>
      makeRequest({
        id: String(offset),
        status: 'in_progress',
        dueAt: new Date(NOW_MS + offset),
      })
    );
    render(<RequestsTable requests={requests} nowMs={NOW_MS} />);

    expect(screen.getByText('Overdue by 1 day')).toHaveClass('bg-[var(--danger-bg)]');
    expect(screen.getByText('Due in 0 days')).toHaveClass('bg-[var(--warn-bg)]');
    expect(screen.getByText('Due in 7 days')).toHaveClass('bg-[var(--warn-bg)]');
    expect(screen.getByText('Due in 8 days')).toHaveClass('bg-[var(--inset)]');
  });

  it('uses singular "day" when exactly one day remains', () => {
    const req = makeRequest({ dueAt: new Date('2026-07-05T00:00:00.000Z') });
    render(<RequestsTable requests={[req]} nowMs={NOW_MS} />);
    expect(screen.getByText(/Due in 1 day$/)).toBeInTheDocument();
  });

  it('uses singular "day" when overdue by exactly one day', () => {
    const req = makeRequest({ dueAt: new Date('2026-07-03T12:00:00.000Z') });
    render(<RequestsTable requests={[req]} nowMs={NOW_MS} />);
    expect(screen.getByText(/Overdue by 1 day$/)).toBeInTheDocument();
  });

  it('falls back to the raw type string for an unknown type', () => {
    const req = makeRequest({ type: 'portability' });
    render(<RequestsTable requests={[req]} nowMs={NOW_MS} />);
    expect(screen.getByText('portability')).toBeInTheDocument();
  });

  it('shows "Closed" instead of a countdown for a fulfilled request', () => {
    const req = makeRequest({ status: 'fulfilled', dueAt: new Date('2026-07-01T00:00:00.000Z') });
    render(<RequestsTable requests={[req]} nowMs={NOW_MS} />);
    expect(screen.getByText('Closed')).toBeInTheDocument();
    expect(screen.queryByText(/Overdue/)).not.toBeInTheDocument();
  });

  it('keeps form choices in order and includes only the selected update fields', () => {
    const id = 'id:μ/42';
    const subjectEmail = 'forms+one@example.test';
    const request = makeRequest({ id, subjectEmail, status: 'rejected' });
    render(
      <RequestsTable
        requests={[request]}
        nowMs={NOW_MS}
        prefill={{ subjectEmail, type: 'rectification' }}
      />
    );
    const type = screen.getByLabelText<HTMLSelectElement>('Type');
    const status = screen.getByLabelText<HTMLSelectElement>(`Status for ${subjectEmail}`);
    expect(Array.from(type.options, (option) => [option.value, option.text])).toEqual([
      ['access', 'Access'],
      ['erasure', 'Erasure'],
      ['rectification', 'Rectification'],
      ['objection', 'Objection'],
    ]);
    expect(Array.from(status.options, (option) => [option.value, option.text])).toEqual([
      ['received', 'Received'],
      ['in_progress', 'In progress'],
      ['fulfilled', 'Fulfilled'],
      ['rejected', 'Rejected'],
    ]);
    expect(screen.getByLabelText('Subject email')).toBeRequired();
    expect(status).toHaveValue('rejected');
    expect(type).toHaveValue('rectification');
    fireEvent.change(status, { target: { value: 'received' } });
    expect(status.form).not.toBe(type.form);
    expect(Array.from(new FormData(status.form ?? undefined).entries())).toEqual([
      ['id', id],
      ['expectedStatus', 'rejected'],
      ['status', 'received'],
    ]);
    expect(Array.from(new FormData(type.form ?? undefined).entries())).toEqual([
      ['subjectEmail', subjectEmail],
      ['type', 'rectification'],
      ['receivedOn', ''],
      ['notes', ''],
    ]);
  });

  it('keeps an update pending on its own row while a second request stays editable', async () => {
    const saved = Promise.withResolvers<{ ok: true }>();
    mockUpdate.mockReturnValueOnce(saved.promise);
    const second = makeRequest({ id: 'r-2', subjectEmail: 'other@example.test' });
    render(<RequestsTable requests={[makeRequest(), second]} nowMs={NOW_MS} />);
    const [first, other] = screen.getAllByRole('button', { name: 'Update' });
    fireEvent.click(first);
    await waitFor(() => expect(first).toHaveTextContent('Saving...'));
    expect(first).toBeDisabled();
    expect(other).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Log request' })).toBeEnabled();
    fireEvent.change(screen.getByLabelText('Status for other@example.test'), {
      target: { value: 'in_progress' },
    });
    saved.resolve({ ok: true });
    await waitFor(() => expect(first).toHaveTextContent('Update'));
    expect(first).toBeEnabled();
    expect(screen.getByLabelText('Status for other@example.test')).toHaveValue('in_progress');
    expect(mockUpdate).toHaveBeenCalledTimes(1);
  });

  it('renders the log form fields', () => {
    render(<RequestsTable requests={[]} nowMs={NOW_MS} />);
    expect(screen.getByLabelText(/Subject email/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Received on/i)).toHaveAttribute('type', 'date');
    expect(screen.getByLabelText(/Received on/i)).toHaveAttribute('max', '2026-07-05');
    expect(screen.getByLabelText(/Received on/i)).toBeRequired();
    expect(screen.getByLabelText(/^Type$/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Notes/i)).toBeInTheDocument();
  });

  it('submits the log form and shows the success message', async () => {
    mockLog.mockResolvedValue({ ok: true });
    render(<RequestsTable requests={[]} nowMs={NOW_MS} />);

    fireEvent.change(screen.getByLabelText(/Subject email/i), {
      target: { value: 'new@example.com' },
    });
    fireEvent.change(screen.getByLabelText(/Received on/i), {
      target: { value: '2026-06-20' },
    });
    fireEvent.change(screen.getByLabelText(/^Type$/i), { target: { value: 'erasure' } });
    fireEvent.change(screen.getByLabelText(/Notes/i), { target: { value: 'Verified by support' } });
    fireEvent.click(screen.getByRole('button', { name: /Log request/i }));

    await waitFor(() => expect(mockLog).toHaveBeenCalled());
    expect(mockLog.mock.calls[0][0].get('receivedOn')).toBe('2026-06-20');
    const success = await screen.findByText(/one-month response clock/i);
    expect(screen.getByLabelText(/Subject email/i)).toHaveValue('');
    expect(screen.getByLabelText(/Received on/i)).toHaveValue('');
    expect(screen.getByLabelText(/^Type$/i)).toHaveValue('access');
    expect(screen.getByLabelText(/Notes/i)).toHaveValue('');
    expect(success.tagName).toBe('OUTPUT');
  });

  it('shows the error message when the action reports a failure', async () => {
    mockLog.mockResolvedValue({ ok: false, error: 'A valid subject email is required' });
    render(<RequestsTable requests={[]} nowMs={NOW_MS} />);

    // Fill the field so the form actually submits; the error is what the mocked
    // server action returns, not native constraint validation.
    fireEvent.change(screen.getByLabelText(/Subject email/i), {
      target: { value: 'someone@example.com' },
    });
    fireEvent.change(screen.getByLabelText(/Received on/i), {
      target: { value: '2026-06-20' },
    });
    fireEvent.change(screen.getByLabelText(/^Type$/i), { target: { value: 'erasure' } });
    fireEvent.change(screen.getByLabelText(/Notes/i), {
      target: { value: 'Needs identity check' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Log request/i }));

    const error = await screen.findByText('A valid subject email is required');
    expect(screen.getByLabelText(/Subject email/i)).toHaveValue('someone@example.com');
    expect(screen.getByLabelText(/^Type$/i)).toHaveValue('erasure');
    expect(screen.getByLabelText(/Notes/i)).toHaveValue('Needs identity check');
    expect(error).toHaveAttribute('role', 'alert');
  });

  it('submits a status update for a row', async () => {
    mockUpdate.mockResolvedValue({ ok: true });
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);

    fireEvent.change(screen.getByLabelText(/Status for person@example.com/i), {
      target: { value: 'fulfilled' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Update/i }));

    await waitFor(() => expect(mockUpdate).toHaveBeenCalled());
  });

  // The store's stale-write guard reads this field, not the value the operator
  // just picked - it has to carry the status the row was rendered with, so the
  // write only lands if nobody else changed it since this page loaded.
  it('submits the row’s loaded status as expectedStatus, not the newly chosen one', async () => {
    mockUpdate.mockResolvedValue({ ok: true });
    render(<RequestsTable requests={[makeRequest({ status: 'in_progress' })]} nowMs={NOW_MS} />);

    fireEvent.change(screen.getByLabelText(/Status for person@example.com/i), {
      target: { value: 'fulfilled' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Update/i }));

    await waitFor(() => expect(mockUpdate).toHaveBeenCalled());
    const formData = mockUpdate.mock.calls[0][0];
    expect(formData.get('status')).toBe('fulfilled');
    expect(formData.get('expectedStatus')).toBe('in_progress');
  });

  // A stale write from this row must not clear a real fulfilledAt or overwrite
  // a decision another admin already made; the operator gets the message
  // instead of a silent success.
  it('shows a clear message and keeps the row retryable when the write is stale', async () => {
    mockUpdate.mockResolvedValue({
      ok: false,
      error:
        'Someone else already updated this request. Its current status is shown below - review it and try again.',
    });
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);

    fireEvent.change(screen.getByLabelText(/Status for person@example.com/i), {
      target: { value: 'fulfilled' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Update/i }));

    expect(await screen.findByText(/already updated/i)).toBeInTheDocument();
    // The transition's pending flag can clear in a commit after the one that
    // rendered the message (#503) - wait for it rather than asserting same-commit.
    await waitFor(() => expect(screen.getByRole('button', { name: /Update/i })).toBeEnabled());
  });

  it('shows an inline error when a status update fails', async () => {
    mockUpdate.mockResolvedValue({ ok: false, error: 'Unknown status' });
    render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);

    const status = screen.getByLabelText(/Status for person@example.com/i);
    fireEvent.change(status, { target: { value: 'fulfilled' } });
    fireEvent.click(screen.getByRole('button', { name: /Update/i }));

    expect(await screen.findByText('Unknown status')).toBeInTheDocument();
    expect(status).toHaveValue('fulfilled');
  });

  it('keeps unsaved selections on their own requests when the queue reorders', async () => {
    const first = makeRequest();
    const second = makeRequest({ id: 'dr_2', subjectEmail: 'other@example.test' });
    const { rerender } = render(<RequestsTable requests={[first, second]} nowMs={NOW_MS} />);
    const selected = screen.getByLabelText('Status for person@example.com');
    fireEvent.change(selected, { target: { value: 'in_progress' } });

    rerender(<RequestsTable requests={[second, first]} nowMs={NOW_MS} />);
    expect(screen.getByLabelText('Status for person@example.com')).toBe(selected);
    expect(selected).toHaveValue('in_progress');
    expect(screen.getByLabelText('Status for other@example.test')).toHaveValue('received');
    expect(screen.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
      '/privacy/requests/dr_2',
      '/privacy/requests/dr_1',
    ]);
    mockUpdate.mockResolvedValueOnce({ ok: true });
    fireEvent.click(screen.getAllByRole('button', { name: 'Update' })[1]);
    await waitFor(() => expect(mockUpdate).toHaveBeenCalledTimes(1));
    expect(Object.fromEntries(mockUpdate.mock.calls[0][0])).toEqual({
      id: first.id,
      status: 'in_progress',
      expectedStatus: 'received',
    });
  });

  it('resets the rejected selection when the same row returns with a new status', async () => {
    mockUpdate.mockResolvedValueOnce({ ok: false, error: 'Row changed' });
    const { rerender } = render(<RequestsTable requests={[makeRequest()]} nowMs={NOW_MS} />);
    const select = () => screen.getByLabelText('Status for person@example.com');
    fireEvent.change(select(), { target: { value: 'fulfilled' } });
    fireEvent.click(screen.getByRole('button', { name: 'Update' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Row changed');

    const changed = makeRequest({ status: 'in_progress' });
    rerender(<RequestsTable requests={[changed]} nowMs={NOW_MS} />);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(select()).toHaveValue('in_progress');
    mockUpdate.mockResolvedValueOnce({ ok: true });
    fireEvent.change(select(), { target: { value: 'rejected' } });
    fireEvent.click(screen.getByRole('button', { name: 'Update' }));

    await waitFor(() => expect(mockUpdate).toHaveBeenCalledTimes(2));
    const [submission] = mockUpdate.mock.calls[1];
    expect(Object.fromEntries(submission)).toEqual({
      id: changed.id,
      expectedStatus: 'in_progress',
      status: 'rejected',
    });
  });

  it('keeps links, badges and unsaved controls distinct for requests from the same address', () => {
    const subjectEmail = 'same@example.test';
    const first = makeRequest({ id: 'row:α', subjectEmail, status: 'received' });
    const second = makeRequest({ id: 'row:β', subjectEmail, status: 'in_progress' });
    const list = (requests: DataRequest[]) => <RequestsTable requests={requests} nowMs={NOW_MS} />;
    const { rerender } = render(list([first, second]));
    const links = () => screen.getAllByRole('link', { name: subjectEmail });
    const selects = () => screen.getAllByLabelText<HTMLSelectElement>(`Status for ${subjectEmail}`);
    expect(links().map((link) => link.getAttribute('href'))).toEqual([
      '/privacy/requests/row:α',
      '/privacy/requests/row:β',
    ]);
    const [left, right] = selects();
    fireEvent.change(left, { target: { value: 'fulfilled' } });
    fireEvent.change(right, { target: { value: 'rejected' } });
    rerender(list([{ ...second, status: 'fulfilled' }, first]));
    const [changed, pending] = selects();
    expect(changed).not.toBe(right);
    expect(changed).toHaveValue('fulfilled');
    expect(pending).toBe(left);
    expect(pending).toHaveValue('fulfilled');
    const [renewedLink, originalLink] = links();
    expect(renewedLink).toHaveAttribute('href', '/privacy/requests/row:β');
    expect(originalLink).toHaveAttribute('href', '/privacy/requests/row:α');
    expect(renewedLink.closest('tr')?.querySelector('td:nth-child(5)')).toHaveTextContent(
      'Fulfilled'
    );
    expect(originalLink.closest('tr')?.querySelector('td:nth-child(5)')).toHaveTextContent(
      'Received'
    );
    expect(Object.fromEntries(new FormData(changed.form ?? undefined))).toEqual({
      id: second.id,
      expectedStatus: 'fulfilled',
      status: 'fulfilled',
    });
    expect(Object.fromEntries(new FormData(pending.form ?? undefined))).toEqual({
      id: first.id,
      expectedStatus: 'received',
      status: 'fulfilled',
    });
    expect(mockUpdate).not.toHaveBeenCalled();
  });

  it('renders the current status badge for a row', () => {
    render(<RequestsTable requests={[makeRequest({ status: 'in_progress' })]} nowMs={NOW_MS} />);
    // "In progress" also appears as a <select> option, so match the badge span.
    const badges = screen.getAllByText('In progress').filter((el) => el.tagName === 'SPAN');
    expect(badges).toHaveLength(1);
  });
});

describe('RequestsTable prefill', () => {
  it('retains a draft for the same contact but clears it when the kind or subject changes', () => {
    const form = (subjectEmail: string, type: 'access' | 'erasure') => (
      <RequestsTable requests={[]} nowMs={NOW_MS} prefill={{ subjectEmail, type }} />
    );
    const { rerender } = render(form('first@example.test', 'access'));
    const notes = () => screen.getByLabelText('Notes (optional)');
    fireEvent.change(notes(), { target: { value: 'Pending confirmation' } });
    rerender(form('first@example.test', 'access'));
    expect(notes()).toHaveValue('Pending confirmation');

    rerender(form('first@example.test', 'erasure'));
    expect(screen.getByLabelText('Type')).toHaveValue('erasure');
    expect(notes()).toHaveValue('');
    fireEvent.change(screen.getByLabelText('Received on'), { target: { value: '2026-07-01' } });
    rerender(form('second@example.test', 'erasure'));
    expect(screen.getByLabelText('Subject email')).toHaveValue('second@example.test');
    expect(screen.getByLabelText('Received on')).toHaveValue('');
    expect(mockLog).not.toHaveBeenCalled();
  });

  it('opens the log form with the subject email and type filled in', () => {
    render(
      <RequestsTable
        requests={[]}
        nowMs={NOW_MS}
        prefill={{ subjectEmail: 'jane@example.com', type: 'erasure' }}
      />
    );

    expect(screen.getByLabelText(/Subject email/i)).toHaveValue('jane@example.com');
    expect(screen.getByLabelText(/^Type$/i)).toHaveValue('erasure');
  });

  it('never prefills the received date, which starts the statutory clock', () => {
    render(
      <RequestsTable
        requests={[]}
        nowMs={NOW_MS}
        prefill={{ subjectEmail: 'jane@example.com', type: 'erasure' }}
      />
    );

    expect(screen.getByLabelText(/Received on/i)).toHaveValue('');
  });

  it('checks for a prefill notice before resolving the next form identity', () => {
    const addresses = ['first@example.test', '', 'next@example.test'];
    const prefill = {
      type: 'access' as const,
      get subjectEmail() {
        return addresses.shift() ?? '';
      },
    };
    render(RequestList({ requests: [], prefill, maxReceivedOn: '2026-07-05' }));
    expect(screen.getByLabelText('Subject email')).toHaveValue('first@example.test');
    expect(screen.queryByText(/Filled in from a contact request/i)).not.toBeInTheDocument();
    expect(addresses).toHaveLength(0);
  });

  it('says where the prefilled values came from', () => {
    render(<RequestsTable requests={[]} nowMs={NOW_MS} prefill={{ subjectEmail: 'j@e.com' }} />);
    expect(screen.getByText(/Filled in from a contact request/i)).toBeInTheDocument();
  });

  it('leaves the form empty and unexplained without a prefill', () => {
    render(<RequestsTable requests={[]} nowMs={NOW_MS} />);

    expect(screen.getByLabelText(/Subject email/i)).toHaveValue('');
    expect(screen.getByLabelText(/^Type$/i)).toHaveValue('access');
    expect(screen.queryByText(/Filled in from a contact request/i)).not.toBeInTheDocument();
  });

  it('drops the prefill note once the request has been logged', async () => {
    mockLog.mockResolvedValue({ ok: true });
    render(<RequestsTable requests={[]} nowMs={NOW_MS} prefill={{ subjectEmail: 'j@e.com' }} />);

    fireEvent.change(screen.getByLabelText(/Received on/i), { target: { value: '2026-07-01' } });
    fireEvent.click(screen.getByRole('button', { name: /Log request/i }));

    expect(await screen.findByText(/Request logged/i)).toBeInTheDocument();
    expect(screen.queryByText(/Filled in from a contact request/i)).not.toBeInTheDocument();
  });
});
