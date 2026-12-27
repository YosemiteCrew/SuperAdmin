export function InviteExpiry({ expiresAt }: Readonly<{ expiresAt: number }>) {
  const expiry = new Date(expiresAt);
  return (
    <time dateTime={expiry.toISOString()}>
      {expiry.toLocaleString('en-US', {
        month: 'short',
        day: 'numeric',
        year: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
      })}
    </time>
  );
}
