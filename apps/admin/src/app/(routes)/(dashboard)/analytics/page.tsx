import type { Metadata } from 'next';
import { createElement } from 'react';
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
  analyticsMethodRow,
  analyticsMethods,
  analyticsMfa,
  analyticsOverview,
  analyticsPanels,
  analyticsQuery,
  analyticsTrend,
  analyticsVerification,
} from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

export const metadata: Metadata = {
  title: 'Analytics',
};

const METHOD_ICONS = {
  Mail: IoMailOutline,
  Google: IoLogoGoogle,
  Phone: IoPhonePortraitOutline,
  Key: IoKeyOutline,
};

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
    analyticsPanels(
      { trend, peakDay, sample: sampleHint },
      methodRows?.map((row) =>
        analyticsMethodRow(row, createElement, METHOD_ICONS, describeRecipeId)
      ) ?? null,
      createElement,
      IoSparklesOutline
    ),
    createElement
  );
}
