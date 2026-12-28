import type { Metadata } from 'next';
import { createElement } from 'react';
import type { IconType } from 'react-icons';
import {
  IoKeyOutline,
  IoLogoGoogle,
  IoMailOutline,
  IoPhonePortraitOutline,
  IoSparklesOutline,
} from 'react-icons/io5';
import supertokens from 'supertokens-node';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { getMFAStats } from '@/app/features/analytics';
import { describeRecipeId } from '@/app/features/users/filter';
import {
  analyticsActivity,
  analyticsMethods,
  analyticsMfa,
  analyticsOverview,
  analyticsQuery,
  analyticsTrend,
  analyticsVerification,
} from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

export const metadata: Metadata = {
  title: 'Analytics',
};

const CARD_CLASS =
  'rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';
const PANEL_LABEL_CLASS =
  'text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]';

const METHOD_ICONS = new Map<string, IconType>([
  ['emailpassword', IoMailOutline],
  ['thirdparty', IoLogoGoogle],
  ['passwordless', IoPhonePortraitOutline],
]);

export default async function AnalyticsPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const [totalUsers, newest, mfaStats] = await Promise.all([
    supertokens.getUserCount(),
    supertokens.getUsersNewestFirst(analyticsQuery()),
    getMFAStats(),
  ]);

  const users = newest.users;
  const size = users.length;
  const timestamps = users.map((u) => u.timeJoined);
  const { sampleHint, last7, last30 } = analyticsActivity(timestamps, getServerTimestamp(), size);
  const verification = analyticsVerification(size, (index, matches) =>
    users[index].loginMethods.some((method) => matches(method.recipeId, () => method.verified))
  );
  const methodRows = analyticsMethods(users.map((u) => u.loginMethods.map((m) => m.recipeId)));

  const now = new Date();
  const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const { trend, peakDay } = analyticsTrend(timestamps, midnight, (start) =>
    new Date(start).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
  );

  return analyticsOverview(
    {
      total: String(totalUsers),
      week: last7,
      month: last30,
      sample: sampleHint,
      verification,
      mfa: analyticsMfa(mfaStats),
    },
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-[1.35fr_1fr] sm:items-start">
      <section className={`${CARD_CLASS} px-[22px] py-5`}>
        <div className="flex items-center justify-between">
          <h2 className={PANEL_LABEL_CLASS}>Signups · last {trend.length} days</h2>
          {sampleHint ? (
            <span className="text-[11.5px] text-[color:var(--ink-faint)]">{sampleHint}</span>
          ) : null}
        </div>
        <ul className="mt-3 flex flex-col gap-1">
          {trend.map((day) => (
            <li key={day.label} className="flex items-center gap-3">
              <span className="w-[46px] shrink-0 text-[11px] text-[color:var(--ink-faint)] tabular-nums">
                {day.label}
              </span>
              <span className="h-[9px] flex-1 overflow-hidden rounded-full bg-[var(--inset)]">
                <span
                  className="block h-full rounded-full bg-[var(--blue)]"
                  style={{ width: day.width }}
                />
              </span>
              <span className="w-[26px] shrink-0 text-right text-[11.5px] font-semibold text-[color:var(--ink)] tabular-nums">
                {day.count}
              </span>
            </li>
          ))}
        </ul>
      </section>

      <div className="flex flex-col gap-4">
        <section className={`${CARD_CLASS} overflow-hidden`}>
          <div className="border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-3">
            <h2 className={PANEL_LABEL_CLASS}>Sign-in methods</h2>
          </div>
          {methodRows === null ? (
            <div className="p-5 text-sm text-[color:var(--ink-faint)]">No users yet.</div>
          ) : (
            <div className="overflow-x-auto">
              <table className="min-w-[360px] border-collapse text-[13.5px]">
                <tbody>
                  {methodRows.map(({ method, count, share }) => {
                    const Icon = METHOD_ICONS.get(method) ?? IoKeyOutline;
                    return (
                      <tr
                        key={method}
                        className="border-b border-[var(--hairline)] last:border-b-0"
                      >
                        <td className="px-[18px] py-3.5 font-semibold text-[color:var(--ink)]">
                          <span className="flex items-center gap-2.5">
                            <span
                              aria-hidden
                              className="flex h-[30px] w-[30px] flex-none items-center justify-center rounded-[10px] bg-[var(--nav-active-bg)] text-[15px] text-[color:var(--nav-active)]"
                            >
                              <Icon />
                            </span>
                            {describeRecipeId(method)}
                          </span>
                        </td>
                        <td className="px-[18px] py-3.5 text-right font-bold text-[color:var(--ink)] tabular-nums">
                          {count}
                        </td>
                        {/* Share of the sample (dev). Kept in the warm-bone table:
                            the count alone does not say how common a method is. */}
                        <td className="w-[52px] px-[18px] py-3.5 text-right text-[11.5px] text-[color:var(--ink-faint)] tabular-nums">
                          {share}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>

        {peakDay ? (
          <section className="flex flex-col gap-2 rounded-[18px] border border-[var(--hairline)] bg-[var(--screen-2)] px-5 py-[18px]">
            <h2 className="flex items-center gap-2 text-[10.5px] font-bold uppercase tracking-[0.12em] text-[color:var(--ink-faint)]">
              <IoSparklesOutline aria-hidden className="text-[13px]" />
              Peak day
            </h2>
            <p className="font-[family-name:var(--font-serif-display)] text-[21px] font-normal leading-[1.3] tracking-[-0.01em] text-[color:var(--ink)]">
              {peakDay.label}:{' '}
              <em className="italic text-[color:var(--blue-text)]">
                {peakDay.count} signup{peakDay.suffix}
              </em>
              , the busiest of the last {trend.length} days.
            </p>
          </section>
        ) : null}
      </div>
    </div>,
    createElement
  );
}
