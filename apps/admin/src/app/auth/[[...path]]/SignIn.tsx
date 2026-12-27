'use client';

import { Suspense, useState } from 'react';
import { redirect, usePathname, useRouter, useSearchParams } from 'next/navigation';
import { canHandleRoute, getRoutingComponent } from 'supertokens-auth-react/ui';
import { MultiFactorAuthPreBuiltUI } from 'supertokens-auth-react/recipe/multifactorauth/prebuiltui';
import { TOTPPreBuiltUI } from 'supertokens-auth-react/recipe/totp/prebuiltui';
import { signIn } from 'supertokens-auth-react/recipe/emailpassword';

import { useHydrated } from '@/app/hooks/useHydrated';
import { Button } from '@/app/ui/components/Button';

import styles from '../auth.module.css';

export type SignInView = Readonly<{
  title: string;
  subtitle: string;
  email: { id: string; type: 'email'; label: string; autoComplete: 'email' };
  password: {
    id: string;
    label: string;
    autoComplete: 'current-password';
    show: string;
    hide: string;
  };
  incorrect: string;
  failure: string;
  submit: string;
  pending: string;
  help: string;
}>;

type ScreenProps = Readonly<{ view: SignInView }>;

const DEFAULT_AUTH_DESTINATION = '/dashboard';

function AuthCard({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <div className={`yc-auth-card ${styles.card}`}>
      <div className={`yc-auth-card-inner ${styles.cardInner}`}>{children}</div>
    </div>
  );
}

function AuthHeading({ title, subtitle }: Readonly<{ title: string; subtitle: string }>) {
  return (
    <div className={styles.heading}>
      <h1 className={`yc-auth-title ${styles.title}`}>{title}</h1>
      <p className={styles.subtitle}>{subtitle}</p>
    </div>
  );
}

function EyeIcon() {
  return (
    <svg
      width="22"
      height="22"
      viewBox="0 0 512 512"
      fill="currentColor"
      stroke="currentColor"
      strokeWidth="0"
      aria-hidden="true"
    >
      <circle cx="256" cy="256" r="64" />
      <path d="M490.84 238.6c-26.46-40.92-60.79-75.68-99.27-100.53C349 110.55 302 96 255.66 96c-42.52 0-84.33 12.15-124.27 36.11-40.73 24.43-77.63 60.12-109.68 106.07a31.92 31.92 0 0 0-.64 35.54c26.41 41.33 60.4 76.14 98.28 100.65C162 402 207.9 416 255.66 416c46.71 0 93.81-14.43 136.2-41.72 38.46-24.77 72.72-59.66 99.08-100.92a32.2 32.2 0 0 0-.1-34.76zM256 352a96 96 0 1 1 96-96 96.11 96.11 0 0 1-96 96z" />
    </svg>
  );
}

function EyeOffIcon() {
  return (
    <svg
      width="22"
      height="22"
      viewBox="0 0 512 512"
      fill="currentColor"
      stroke="currentColor"
      strokeWidth="0"
      aria-hidden="true"
    >
      <path d="M432 448a15.92 15.92 0 0 1-11.31-4.69l-352-352a16 16 0 0 1 22.62-22.62l352 352A16 16 0 0 1 432 448z" />
      <path d="M255.66 384c-41.49 0-81.5-12.28-118.92-36.5-34.07-22-64.74-53.51-88.7-91v-.08c19.94-28.57 41.78-52.73 65.24-72.21a2 2 0 0 0 .14-2.94L93.5 161.38a2 2 0 0 0-2.71-.12c-24.92 21-48.05 46.76-69.08 76.92a31.92 31.92 0 0 0-.64 35.54c26.41 41.33 60.4 76.14 98.28 100.65C162 402 207.9 416 255.66 416a239.13 239.13 0 0 0 75.8-12.58 2 2 0 0 0 .77-3.31l-21.58-21.58a4 4 0 0 0-3.83-1 204.8 204.8 0 0 1-51.16 6.47zM490.84 238.6c-26.46-40.92-60.79-75.68-99.27-100.53C349 110.55 302 96 255.66 96a236.06 236.06 0 0 0-72.25 11.39 2 2 0 0 0-.78 3.32l21.58 21.58a4 4 0 0 0 3.82 1A203.16 203.16 0 0 1 255.66 128c40.69 0 80.58 12.43 118.55 36.94 34.71 22.4 65.74 53.88 89.76 91a.13.13 0 0 1 0 .16 310.72 310.72 0 0 1-64.12 72.73 2 2 0 0 0-.15 2.95l19.9 19.89a2 2 0 0 0 2.7.13c25.21-21.1 48.4-47.13 69.32-77.74a32.2 32.2 0 0 0 .02-35.46z" />
      <path d="M256 160a95.88 95.88 0 0 0-21.37 2.4 2 2 0 0 0-1 3.38l112.59 112.56a2 2 0 0 0 3.38-1A96 96 0 0 0 256 160zM165.78 233.66a2 2 0 0 0-3.38 1 96 96 0 0 0 115 115 2 2 0 0 0 1-3.38z" />
    </svg>
  );
}

function FloatingField({
  id,
  type = 'text',
  label,
  value,
  onChange,
  autoComplete,
  required = true,
}: Readonly<{
  id: string;
  type?: 'text' | 'email';
  label: string;
  value: string;
  onChange: (v: string) => void;
  autoComplete?: string;
  required?: boolean;
}>) {
  return (
    <div className="yc-auth-field-wrap">
      <input
        id={id}
        type={type}
        placeholder=" "
        value={value}
        onChange={(e) => onChange(e.target.value)}
        required={required}
        className={`yc-auth-field ${styles.field}`}
        autoComplete={autoComplete}
      />
      <label htmlFor={id} className={`yc-auth-field-label ${styles.fieldLabel}`}>
        {label}
      </label>
    </div>
  );
}

function PasswordField({
  value,
  onChange,
  field,
}: Readonly<{
  value: string;
  onChange: (v: string) => void;
  field: SignInView['password'];
}>) {
  const { id, label, autoComplete } = field;
  const [show, setShow] = useState(false);
  return (
    <div className="yc-auth-field-wrap">
      <input
        id={id}
        type={show ? 'text' : 'password'}
        placeholder=" "
        value={value}
        onChange={(e) => onChange(e.target.value)}
        required
        className={`yc-auth-field yc-auth-password-field ${styles.field} ${styles.passwordField}`}
        autoComplete={autoComplete}
      />
      <label htmlFor={id} className={`yc-auth-field-label ${styles.fieldLabel}`}>
        {label}
      </label>
      <button
        type="button"
        onClick={() => setShow((v) => !v)}
        className={`yc-auth-password-toggle ${styles.passwordToggle}`}
        aria-label={show ? field.hide : field.show}
      >
        {show ? <EyeOffIcon /> : <EyeIcon />}
      </button>
    </div>
  );
}

function SignInForm({
  view,
  returnTo = DEFAULT_AUTH_DESTINATION,
}: ScreenProps & Readonly<{ returnTo?: string }>) {
  const router = useRouter();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);

  async function handleSubmit(e: React.SyntheticEvent<HTMLFormElement>) {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      const res = await signIn({
        formFields: [
          { id: 'email', value: email },
          { id: 'password', value: password },
        ],
      });
      if (res.status === 'OK') {
        router.push(returnTo);
      } else if (res.status === 'WRONG_CREDENTIALS_ERROR') {
        setError(view.incorrect);
      } else {
        setError(view.failure);
      }
    } catch {
      setError(view.failure);
    } finally {
      setLoading(false);
    }
  }

  return (
    <AuthCard>
      <AuthHeading title={view.title} subtitle={view.subtitle} />

      {error ? <p className={`yc-auth-error ${styles.error}`}>{error}</p> : null}

      <form onSubmit={handleSubmit} className="yc-auth-form">
        <div className={`yc-auth-fields ${styles.fields}`}>
          <FloatingField
            id={view.email.id}
            type={view.email.type}
            label={view.email.label}
            value={email}
            onChange={setEmail}
            autoComplete={view.email.autoComplete}
          />
          <PasswordField value={password} onChange={setPassword} field={view.password} />
        </div>

        <Button type="submit" disabled={loading} className={`yc-auth-submit ${styles.submit}`}>
          {loading ? view.pending : view.submit}
        </Button>
      </form>

      <p className={styles.foot}>{view.help}</p>
    </AuthCard>
  );
}

const MFA_PREBUILT_UI = [MultiFactorAuthPreBuiltUI, TOTPPreBuiltUI];

// Strips trailing slashes with a single linear scan — no regex, so there is no
// backtracking/ReDoS surface and no arbitrary length cap.
function stripTrailingSlashes(path: string): string {
  let end = path.length;
  while (end > 0 && path[end - 1] === '/') end -= 1;
  return path.slice(0, end);
}

function safeInviteReturnTo(value: string | null): string {
  if (!value) return DEFAULT_AUTH_DESTINATION;
  try {
    const parsed = new URL(value, 'https://internal.invalid');
    const inviteToken = parsed.searchParams.get('token');
    if (
      parsed.origin === 'https://internal.invalid' &&
      parsed.pathname === '/accept-invite' &&
      inviteToken
    ) {
      return `/accept-invite?token=${encodeURIComponent(inviteToken)}`;
    }
  } catch {
    // Invalid or external return targets always fall through to the dashboard.
  }
  return DEFAULT_AUTH_DESTINATION;
}

function Challenge() {
  const hydrated = useHydrated();
  if (!hydrated) return null;
  if (canHandleRoute(MFA_PREBUILT_UI)) return getRoutingComponent(MFA_PREBUILT_UI);
  redirect('/auth');
}

function AuthContent(props: ScreenProps) {
  const pathname = usePathname();
  const searchParams = useSearchParams();

  const normalizedPath = stripTrailingSlashes(pathname ?? '/auth') || '/auth';

  if (normalizedPath.startsWith('/auth/mfa')) return <Challenge />;

  // Sign-in is the only screen here; any other /auth path goes back to it.
  if (normalizedPath !== '/auth') redirect('/auth');
  return (
    <SignInForm view={props.view} returnTo={safeInviteReturnTo(searchParams.get('returnTo'))} />
  );
}

export default function SignIn({ view }: ScreenProps) {
  return (
    <Suspense>
      <AuthContent view={view} />
    </Suspense>
  );
}
