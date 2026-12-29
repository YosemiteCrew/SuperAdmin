import { fireEvent, render, screen } from '@testing-library/react';

import { adminAvatar } from '@/app/lib/native';
import { AdminsTable, type AdminRow } from '@/app/(routes)/(dashboard)/admins/AdminsTable';

const revokeMock = jest.fn();
jest.mock('@/app/(routes)/(dashboard)/admins/actions', () => ({
  revokeAdminAction: (...args: unknown[]) => revokeMock(...args),
}));

const base: AdminRow = {
  id: 'u-1',
  email: 'alice@example.com',
  displayName: 'Alice Smith',
  avatar: adminAvatar('Alice Smith', 'alice@example.com'),
  lastSignInAt: 1_700_000_000_000,
  disabled: false,
  totpEnrolled: true,
  isBootstrap: false,
  isSelf: false,
  isLastAdmin: false,
};

describe('AdminsTable', () => {
  const originalConfirm = globalThis.confirm;

  afterEach(() => {
    globalThis.confirm = originalConfirm;
  });

  it('renders an empty-state message when rows is empty', () => {
    render(<AdminsTable rows={[]} />);
    expect(screen.getByText(/No super-admins found/i)).toBeInTheDocument();
  });

  it('renders the admin email and display name', () => {
    render(<AdminsTable rows={[base]} />);
    expect(screen.getByText('alice@example.com')).toBeInTheDocument();
    expect(screen.getByText('Alice Smith')).toBeInTheDocument();
  });

  it('updates admin avatar initials from the name and colors from the email', () => {
    const table = (displayName: string, email: string) => (
      <AdminsTable
        rows={[{ ...base, displayName, email, avatar: adminAvatar(displayName, email) }]}
      />
    );
    const { rerender } = render(table('  ßeta\u00a0River North ', '😁@example.test'));
    const initials = screen.getByText('SSR');
    expect(initials).toHaveAttribute('aria-hidden', 'true');
    expect(initials).toHaveClass(
      'bg-[var(--avatar-violet-bg)]',
      'text-[color:var(--avatar-violet-ink)]'
    );

    rerender(table('  ', 'two@example.test'));
    expect(screen.getByText('TE')).toHaveClass(
      'bg-[var(--avatar-amber-bg)]',
      'text-[color:var(--avatar-amber-ink)]'
    );

    rerender(table('Double  Space', 'ada@example.test'));
    expect(screen.getByText('D')).toHaveClass(
      'bg-[var(--avatar-green-bg)]',
      'text-[color:var(--avatar-green-ink)]'
    );

    rerender(table('\uD801 \uDC28', 'alpha@example.test'));
    expect(screen.getByText('\uD801\uDC28')).toHaveAttribute('aria-hidden', 'true');

    rerender(table('', ''));
    expect(screen.getByText('?')).toHaveAttribute('aria-hidden', 'true');
  });

  it('shows the last sign-in in UTC, like the other lists', () => {
    render(<AdminsTable rows={[base]} />);
    expect(screen.getByText('Nov 14, 2023, 10:13 PM')).toBeInTheDocument();
  });

  it('shows TOTP enrolled status', () => {
    render(<AdminsTable rows={[base]} />);
    expect(screen.getByText('TOTP')).toBeInTheDocument();
  });

  it('shows Not enrolled when TOTP is not set up', () => {
    render(<AdminsTable rows={[{ ...base, totpEnrolled: false }]} />);
    expect(screen.getByText('Not enrolled')).toBeInTheDocument();
  });

  it('shows Active status for an enabled admin', () => {
    render(<AdminsTable rows={[base]} />);
    expect(screen.getByText('Active')).toBeInTheDocument();
  });

  it('shows Disabled status for a disabled admin', () => {
    render(<AdminsTable rows={[{ ...base, disabled: true }]} />);
    expect(screen.getByText('Disabled')).toBeInTheDocument();
  });

  it("shows the You badge for the caller's own row", () => {
    render(<AdminsTable rows={[{ ...base, isSelf: true }]} />);
    expect(screen.getByText('You')).toBeInTheDocument();
  });

  it("hides the Revoke button for the caller's own account", () => {
    render(<AdminsTable rows={[{ ...base, isSelf: true }]} />);
    expect(screen.queryByRole('button', { name: /Revoke/i })).not.toBeInTheDocument();
  });

  it('hides the Revoke button for bootstrap accounts', () => {
    render(<AdminsTable rows={[{ ...base, isBootstrap: true }]} />);
    expect(screen.queryByRole('button', { name: /Revoke/i })).not.toBeInTheDocument();
  });

  it('hides the Revoke button when this is the last admin', () => {
    render(<AdminsTable rows={[{ ...base, isLastAdmin: true }]} />);
    expect(screen.queryByRole('button', { name: /Revoke/i })).not.toBeInTheDocument();
  });

  it('shows the Revoke button for a revocable admin', () => {
    render(<AdminsTable rows={[base]} />);
    const revokeButton = screen.getByRole('button', { name: /Revoke/i });
    expect(revokeButton).toHaveClass('hover:bg-[var(--danger-bg)]');
    expect(revokeButton).not.toHaveClass('bg-[var(--danger-bg)]');
  });

  it('blocks revoke when confirm is dismissed', () => {
    globalThis.confirm = jest.fn(() => false);
    render(<AdminsTable rows={[base]} />);
    const form = screen.getByRole('button', { name: /Revoke/i }).closest('form')!;
    fireEvent.submit(form);
    expect(globalThis.confirm).toHaveBeenCalled();
  });

  it('shows Removing… and disables the button after confirmed revoke', () => {
    globalThis.confirm = jest.fn(() => true);
    render(<AdminsTable rows={[base]} />);
    const form = screen.getByRole('button', { name: /Revoke/i }).closest('form')!;
    fireEvent.submit(form);
    expect(screen.getByRole('button', { name: /Removing/i })).toBeDisabled();
  });

  it('renders a Manage link pointing to /users/[id]', () => {
    render(<AdminsTable rows={[base]} />);
    const link = screen.getByRole('link', { name: /Manage/i });
    expect(link).toHaveAttribute('href', `/users/${base.id}`);
  });

  it('carries the userId on the hidden input in the revoke form', () => {
    render(<AdminsTable rows={[base]} />);
    const hidden = screen
      .getByRole('button', { name: /Revoke/i })
      .closest('form')
      ?.querySelector('input[name="userId"]') as HTMLInputElement | null;
    expect(hidden?.value).toBe(base.id);
  });
});
