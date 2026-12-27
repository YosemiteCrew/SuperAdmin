import { redirect } from 'next/navigation';
import { createElement } from 'react';
import supertokens from 'supertokens-node';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { requireSuperAdmin } from '@/app/config/backend';
import { dashboardShell } from '@/app/lib/native';
import { Header } from '@/app/ui/layout/Header';
import { Sidebar } from '@/app/ui/layout/Sidebar';
import { CommandPalette } from '@/app/ui/overlays/CommandPalette';
import styles from '@/app/ui/layout/shell.module.css';

const sidebar = <Sidebar />;
const commandPalette = <CommandPalette />;

type SessionResult = {
  email: string;
  firstName: string | null;
  lastName: string | null;
};

async function requireSession(): Promise<SessionResult> {
  const { userId } = await requireSuperAdmin('page');

  const user = await supertokens.getUser(userId);
  const email = user?.emails[0];
  if (!email) {
    redirect('/auth');
  }

  let firstName: string | null = null;
  let lastName: string | null = null;
  try {
    const { metadata } = await UserMetadataNode.getUserMetadata(userId);
    if (typeof metadata.firstName === 'string' && metadata.firstName.trim()) {
      firstName = metadata.firstName.trim();
    }
    if (typeof metadata.lastName === 'string' && metadata.lastName.trim()) {
      lastName = metadata.lastName.trim();
    }
  } catch {
    /* metadata failure shouldn't crash the whole dashboard */
  }

  return { email, firstName, lastName };
}

export default async function DashboardLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  const { email, firstName, lastName } = await requireSession();

  const shellRoot = styles.shellRoot;
  const shellMain = styles.shellMain;
  const header = <Header email={email} firstName={firstName} lastName={lastName} />;
  const classes = { shellRoot, shellMain, shellContent: styles.shellContent };
  const nodes: React.ReactNode[] = [];
  const root = dashboardShell((...args) => {
    switch (args[0]) {
      case 'Sidebar':
        return nodes.push(sidebar) - 1;
      case 'Header':
        return nodes.push(header) - 1;
      case 'Children':
        return nodes.push(children) - 1;
      case 'CommandPalette':
        return nodes.push(commandPalette) - 1;
      case 'main': {
        const [, { id, className, tabIndex }, child] = args;
        const props = { id, className: classes[className], tabIndex };
        return nodes.push(createElement('main', props, nodes[child])) - 1;
      }
      case 'div': {
        const [tag, { className }, ...ids] = args;
        const props = { className: classes[className] };
        return nodes.push(createElement(tag, props, ...ids.map((i) => nodes[i]))) - 1;
      }
    }
  });
  return nodes[root];
}
