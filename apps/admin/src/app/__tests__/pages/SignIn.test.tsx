import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { renderToString } from 'react-dom/server.node';
import { canHandleRoute, getRoutingComponent } from 'supertokens-auth-react/ui';
import { MultiFactorAuthPreBuiltUI } from 'supertokens-auth-react/recipe/multifactorauth/prebuiltui';
import { TOTPPreBuiltUI } from 'supertokens-auth-react/recipe/totp/prebuiltui';
import AuthPage from '@/app/auth/[[...path]]/page';
import AuthLayout from '@/app/auth/layout';
import { redirect, usePathname, useRouter, useSearchParams } from 'next/navigation';
import { signIn } from 'supertokens-auth-react/recipe/emailpassword';

jest.mock('supertokens-auth-react/ui', () => ({
  canHandleRoute: jest.fn(),
  getRoutingComponent: jest.fn(),
}));

jest.mock('supertokens-auth-react/recipe/emailpassword', () => ({
  signIn: jest.fn(),
}));

describe('Auth sign-in page', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    (usePathname as jest.Mock).mockReturnValue('/auth');
    (useSearchParams as jest.Mock).mockReturnValue(new URLSearchParams());
  });

  it('waits for hydration before asking the browser to display a challenge', async () => {
    (usePathname as jest.Mock).mockReturnValue('/auth/mfa/totp');
    jest.mocked(canHandleRoute).mockReturnValue(true);
    jest.mocked(getRoutingComponent).mockReturnValue(<h1>Enter your code</h1>);
    const initial = renderToString(<AuthPage />);

    expect(canHandleRoute).not.toHaveBeenCalled();
    expect(getRoutingComponent).not.toHaveBeenCalled();
    expect(redirect).not.toHaveBeenCalled();
    expect(initial).not.toContain('Enter your code');

    const container = document.body.appendChild(document.createElement('div'));
    container.innerHTML = initial;
    const onRecoverableError = jest.fn();
    render(<AuthPage />, { container, hydrate: true, onRecoverableError });

    expect(await screen.findByRole('heading', { name: 'Enter your code' })).toBeVisible();
    const routes = [MultiFactorAuthPreBuiltUI, TOTPPreBuiltUI];
    expect(canHandleRoute).toHaveBeenCalledWith(routes);
    expect(getRoutingComponent).toHaveBeenCalledWith(routes);
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(redirect).not.toHaveBeenCalled();
  });

  it('returns an unsupported challenge to sign-in without opening a challenge', () => {
    (usePathname as jest.Mock).mockReturnValue('/auth/mfa/unknown');
    jest.mocked(canHandleRoute).mockReturnValue(false);
    render(<AuthPage />);

    expect(canHandleRoute).toHaveBeenCalled();
    expect(getRoutingComponent).not.toHaveBeenCalled();
    expect(redirect).toHaveBeenCalledWith('/auth');
  });

  it('renders the Yosemite Crew auth sign-in UI on /auth', () => {
    (usePathname as jest.Mock).mockReturnValue('/auth');
    (useSearchParams as jest.Mock).mockReturnValue(new URLSearchParams());

    render(
      <AuthLayout>
        <AuthPage />
      </AuthLayout>
    );

    expect(screen.getByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Sign in' })).toHaveClass('yc-primary-button');
    expect(screen.queryByRole('link', { name: 'Forgot password?' })).not.toBeInTheDocument();
    expect(redirect).not.toHaveBeenCalled();
  });

  it('sends the old password-reset address back to sign-in', () => {
    (usePathname as jest.Mock).mockReturnValue('/auth/reset-password');
    (useSearchParams as jest.Mock).mockReturnValue(new URLSearchParams({ token: 'tok-1' }));

    render(<AuthPage />);

    expect(redirect).toHaveBeenCalledWith('/auth');
    expect(screen.queryByRole('heading', { name: 'New password' })).not.toBeInTheDocument();
  });

  it('returns an invite recipient to the acceptance page after sign-in', async () => {
    const push = jest.fn();
    (useRouter as jest.Mock).mockReturnValue({ push });
    (useSearchParams as jest.Mock).mockReturnValue(
      new URLSearchParams({ returnTo: '/accept-invite?token=tok-1' })
    );
    (signIn as jest.Mock).mockResolvedValue({ status: 'OK' });

    render(<AuthPage />);
    fireEvent.change(screen.getByLabelText('Email'), { target: { value: 'new@x.com' } });
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'password' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Sign in' }).closest('form')!);

    await waitFor(() => expect(push).toHaveBeenCalledWith('/accept-invite?token=tok-1'));
  });

  it('does not navigate to an external return target after sign-in', async () => {
    const push = jest.fn();
    (useRouter as jest.Mock).mockReturnValue({ push });
    (useSearchParams as jest.Mock).mockReturnValue(
      new URLSearchParams({ returnTo: 'https://example.org/steal' })
    );
    (signIn as jest.Mock).mockResolvedValue({ status: 'OK' });

    render(<AuthPage />);
    fireEvent.change(screen.getByLabelText('Email'), { target: { value: 'new@x.com' } });
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'password' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Sign in' }).closest('form')!);

    await waitFor(() => expect(push).toHaveBeenCalledWith('/dashboard'));
  });
  it('does not navigate to a same-origin path other than the invite page', async () => {
    const push = jest.fn();
    (useRouter as jest.Mock).mockReturnValue({ push });
    (useSearchParams as jest.Mock).mockReturnValue(
      new URLSearchParams({ returnTo: '/dashboard/settings?token=tok-1' })
    );
    (signIn as jest.Mock).mockResolvedValue({ status: 'OK' });

    render(<AuthPage />);
    fireEvent.change(screen.getByLabelText('Email'), { target: { value: 'new@x.com' } });
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'password' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Sign in' }).closest('form')!);

    await waitFor(() => expect(push).toHaveBeenCalledWith('/dashboard'));
  });

  it('rebuilds the invite destination and drops every parameter but the token', async () => {
    const push = jest.fn();
    (useRouter as jest.Mock).mockReturnValue({ push });
    (useSearchParams as jest.Mock).mockReturnValue(
      new URLSearchParams({ returnTo: '/accept-invite?token=tok-1&next=//example.org' })
    );
    (signIn as jest.Mock).mockResolvedValue({ status: 'OK' });

    render(<AuthPage />);
    fireEvent.change(screen.getByLabelText('Email'), { target: { value: 'new@x.com' } });
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'password' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Sign in' }).closest('form')!);

    await waitFor(() => expect(push).toHaveBeenCalledWith('/accept-invite?token=tok-1'));
  });
});
