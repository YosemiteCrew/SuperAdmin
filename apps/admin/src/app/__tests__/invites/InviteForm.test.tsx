import { fireEvent, render, screen, waitFor } from '@testing-library/react';

import { InviteForm } from '@/app/(routes)/(dashboard)/invites/InviteForm';

const createInviteActionMock = jest.fn();
jest.mock('@/app/(routes)/(dashboard)/invites/actions', () => ({
  createInviteAction: (...a: unknown[]) => createInviteActionMock(...a),
}));

const writeTextMock = jest.fn();

beforeEach(() => {
  createInviteActionMock.mockReset().mockResolvedValue({});
  writeTextMock.mockReset().mockResolvedValue(undefined);
  Object.defineProperty(globalThis.navigator, 'clipboard', {
    value: { writeText: writeTextMock },
    configurable: true,
  });
});

function emailInput() {
  return screen.getByLabelText(/recipient email/i) as HTMLInputElement;
}

function submit(email: string) {
  fireEvent.change(emailInput(), { target: { value: email } });
  fireEvent.submit(screen.getByRole('button', { name: /generate link/i }).closest('form')!);
}

describe('InviteForm', () => {
  it('submits the entered email to the action', async () => {
    render(<InviteForm lifetimeHours={24} />);
    submit('new@x.com');

    await waitFor(() => expect(createInviteActionMock).toHaveBeenCalledTimes(1));
    const fd = createInviteActionMock.mock.calls[0][0] as FormData;
    expect(fd.get('email')).toBe('new@x.com');
  });

  it('shows no invite link until one is generated', () => {
    render(<InviteForm lifetimeHours={24} />);
    expect(screen.queryByText(/invite link ready/i)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^copy$/i })).not.toBeInTheDocument();
  });

  it('shows the generated link and clears the field on success', async () => {
    createInviteActionMock.mockResolvedValue({ inviteUrl: 'https://admin.test/accept?t=1' });
    render(<InviteForm lifetimeHours={24} />);
    submit('new@x.com');

    expect(await screen.findByText('Invite link ready')).toBeInTheDocument();
    expect(screen.getByText('https://admin.test/accept?t=1')).toBeInTheDocument();
    await waitFor(() => expect(emailInput().value).toBe(''));
  });

  it('shows the supplied lifetime before and after generating the link', async () => {
    createInviteActionMock.mockResolvedValue({ inviteUrl: 'https://admin.test/accept?t=2' });
    render(<InviteForm lifetimeHours={36} />);

    expect(screen.getByText(/The link expires in 36 hours\./)).toBeInTheDocument();
    submit('new@example.test');

    expect(await screen.findByText('Invite link ready')).toBeInTheDocument();
    expect(screen.getByText(/Expires in 36 hours · accepting/)).toBeInTheDocument();
  });

  it('copies the generated link to the clipboard', async () => {
    createInviteActionMock.mockResolvedValue({ inviteUrl: 'https://admin.test/accept?t=1' });
    render(<InviteForm lifetimeHours={24} />);
    submit('new@x.com');

    fireEvent.click(await screen.findByRole('button', { name: /^copy$/i }));
    await waitFor(() =>
      expect(writeTextMock).toHaveBeenCalledWith('https://admin.test/accept?t=1')
    );
    expect(await screen.findByRole('status')).toHaveTextContent('Copied to clipboard.');
  });

  it('explains how to recover when clipboard access fails', async () => {
    writeTextMock.mockRejectedValue(new Error('clipboard denied'));
    createInviteActionMock.mockResolvedValue({ inviteUrl: 'https://admin.test/accept?t=1' });
    render(<InviteForm lifetimeHours={24} />);
    submit('new@x.com');

    fireEvent.click(await screen.findByRole('button', { name: /^copy$/i }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/copy it manually/i);
  });

  it('shows the error and produces no link on failure', async () => {
    createInviteActionMock.mockResolvedValue({ error: 'That user is already a super-admin.' });
    render(<InviteForm lifetimeHours={24} />);
    submit('taken@x.com');

    expect(await screen.findByText('That user is already a super-admin.')).toBeInTheDocument();
    expect(screen.queryByText(/invite link ready/i)).not.toBeInTheDocument();
  });

  it('preserves the field when the action fails', async () => {
    createInviteActionMock.mockResolvedValue({ error: 'That user is already a super-admin.' });
    render(<InviteForm lifetimeHours={24} />);
    submit('taken@x.com');

    await screen.findByText('That user is already a super-admin.');
    expect(emailInput().value).toBe('taken@x.com');
  });

  it('keeps the form and entered email when the action rejects', async () => {
    createInviteActionMock.mockRejectedValue(new Error('database unavailable'));
    render(<InviteForm lifetimeHours={24} />);
    submit('retry@x.com');

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Invite could not be created. Try again.'
    );
    expect(emailInput().value).toBe('retry@x.com');
  });
});
