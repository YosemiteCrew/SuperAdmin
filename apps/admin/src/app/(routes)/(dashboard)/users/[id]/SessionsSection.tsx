import type { SessionInformation } from 'supertokens-node/recipe/session/types';

import { sessionBody, sessionExpiry, sessionRevokeAll } from '@/app/lib/native';

import { revokeAllSessionsAction, revokeSessionAction } from './actions';

const SESSION_TH =
  'px-[18px] py-[9px] text-[10px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]';
const SESSION_TD = 'px-[18px] py-3 text-[13px] text-[color:var(--ink-muted)]';

function formatDateTime(ms: number): string {
  return new Date(ms).toLocaleString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

export function SessionsSection({
  sessions,
  userId,
  showRevokeAll = true,
}: Readonly<{ sessions: SessionInformation[]; userId: string; showRevokeAll?: boolean }>) {
  const count = sessions.length;
  const revokeAll = sessionRevokeAll(sessions.length, Boolean(showRevokeAll));

  return (
    <section className="overflow-hidden rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]">
      <div className="flex items-center justify-between border-b border-[color:var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[11px]">
        <h2 className="text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]">
          Active sessions ({count})
        </h2>
        {revokeAll ? (
          <form action={revokeAllSessionsAction}>
            <input type="hidden" name="userId" value={userId} />
            <button
              type="submit"
              className="rounded-full border border-[color:var(--danger-border)] px-3 py-1 text-[11.5px] font-semibold text-[color:var(--danger-text)] transition-colors hover:bg-[var(--danger-bg)]"
            >
              {revokeAll}
            </button>
          </form>
        ) : null}
      </div>
      {renderBody()}
    </section>
  );

  function renderBody() {
    const body = sessionBody(sessions.length);
    return body.kind === 'empty' ? (
      <div className="p-[18px] text-[13px] text-[color:var(--ink-muted)]">{body.message}</div>
    ) : (
      <div className="overflow-x-auto">
        <table className="min-w-[640px] border-collapse">
          <thead>
            <tr className="border-b border-[color:var(--hairline)] bg-[var(--screen-2)] text-left">
              <th className={SESSION_TH}>{body.columns[0]}</th>
              <th className={SESSION_TH}>{body.columns[1]}</th>
              <th className={SESSION_TH}>{body.columns[2]}</th>
              <th className={SESSION_TH}>{body.columns[3]}</th>
              <th className={`${SESSION_TH} text-right`}>{body.columns[4]}</th>
            </tr>
          </thead>
          <tbody>
            {sessions.map((session) => (
              <tr
                key={session.sessionHandle}
                className="border-b border-[color:var(--hairline)] last:border-b-0"
              >
                <td
                  className="px-[18px] py-3 font-mono text-[11.5px] text-[color:var(--ink-muted)]"
                  title={session.sessionHandle}
                >
                  {session.sessionHandle.slice(0, body.prefix)}
                  {body.suffix}
                </td>
                <td className={SESSION_TD}>{session.tenantId}</td>
                <td className={SESSION_TD}>{formatDateTime(session.timeCreated)}</td>
                <td className={SESSION_TD}>{sessionExpiry(session.expiry - Date.now())}</td>
                <td className="px-[18px] py-3 text-right">
                  <form action={revokeSessionAction}>
                    <input type="hidden" name="sessionHandle" value={session.sessionHandle} />
                    <button
                      type="submit"
                      className="rounded-full border border-[color:var(--divider)] px-3 py-1 text-[12px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)]"
                    >
                      {body.revoke}
                    </button>
                  </form>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  }
}
