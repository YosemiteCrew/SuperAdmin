import { render, screen } from '@testing-library/react';

import { OrgMembers } from '@/app/(routes)/(dashboard)/organizations/[id]/OrgMembers';
import type { SuperAdminOrganizationMember } from '@/app/features/organizations/types';

const MEMBERS: SuperAdminOrganizationMember[] = [
  {
    userId: 'user-1',
    roleCode: 'doctor',
    roleDisplay: 'Veterinarian',
    since: '2026-07-01T09:00:00.000Z',
  },
  { userId: 'user-2', roleCode: 'nurse', since: '2026-07-02T09:00:00.000Z' },
];

describe('OrgMembers', () => {
  it('links each member to the account page that can explain a sign-in failure', () => {
    render(<OrgMembers members={MEMBERS} memberCount={2} />);

    expect(screen.getByRole('link', { name: 'user-1' })).toHaveAttribute('href', '/users/user-1');
    expect(screen.getByRole('link', { name: 'user-2' })).toHaveAttribute('href', '/users/user-2');
  });

  it('encodes an id so a slash in it cannot point the link at another route', () => {
    render(
      <OrgMembers
        members={[{ userId: 'a/b', roleCode: 'doctor', since: '2026-07-01T09:00:00.000Z' }]}
        memberCount={1}
      />
    );

    expect(screen.getByRole('link', { name: 'a/b' })).toHaveAttribute('href', '/users/a%2Fb');
  });

  it('falls back to the role code when there is no display name', () => {
    render(<OrgMembers members={MEMBERS} memberCount={2} />);

    expect(screen.getByText('Veterinarian')).toBeInTheDocument();
    expect(screen.getByText('nurse')).toBeInTheDocument();
  });

  it('renders both rows when one person holds two roles, without a duplicate key', () => {
    // Uniqueness on the membership table is (practitioner, organisation, role),
    // so this is two legitimate rows. Keying by userId alone makes React drop
    // one of them on a re-render and warns rather than failing.
    const consoleError = jest.spyOn(console, 'error').mockImplementation(() => {});

    render(
      <OrgMembers
        members={[
          {
            userId: 'user-1',
            roleCode: 'doctor',
            roleDisplay: 'Veterinarian',
            since: '2026-07-01T09:00:00.000Z',
          },
          {
            userId: 'user-1',
            roleCode: 'admin',
            roleDisplay: 'Practice admin',
            since: '2026-07-03T09:00:00.000Z',
          },
        ]}
        memberCount={2}
      />
    );

    expect(screen.getAllByRole('link', { name: 'user-1' })).toHaveLength(2);
    expect(consoleError).not.toHaveBeenCalled();

    consoleError.mockRestore();
  });

  it('retains the right account and role when two memberships change order', () => {
    const userId = 'München / 百?#';
    const first = { ...MEMBERS[0], userId, roleDisplay: '' };
    const second = { ...MEMBERS[1], userId };
    const { rerender } = render(<OrgMembers members={[first, second]} memberCount={2} />);
    const [doctor, nurse] = screen.getAllByRole('listitem');
    expect(doctor).not.toHaveTextContent('doctor');
    expect(nurse).toHaveTextContent('nurse');
    for (const link of screen.getAllByRole('link', { name: userId })) {
      expect(link).toHaveAttribute('href', '/users/M%C3%BCnchen%20%2F%20%E7%99%BE%3F%23');
    }

    rerender(<OrgMembers members={[second, first]} memberCount={2} />);
    const reordered = screen.getAllByRole('listitem');
    expect(reordered[0]).toBe(nurse);
    expect(reordered[1]).toBe(doctor);
  });

  it('leaves membership dates and roles intact when a directory read recovers', () => {
    const { rerender } = render(<OrgMembers members={null} memberCount={2} />);
    expect(screen.queryByRole('list')).not.toBeInTheDocument();
    rerender(<OrgMembers members={[]} memberCount={2} />);
    expect(screen.getByText(/count above disagrees/i)).toBeInTheDocument();
    rerender(
      <OrgMembers members={[{ ...MEMBERS[0], since: 'invalid' }, MEMBERS[1]]} memberCount={2} />
    );
    expect(screen.queryByText(/count above disagrees/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/couldn't load/i)).not.toBeInTheDocument();
    const [first, second] = screen.getAllByRole('listitem');
    expect(first).toHaveTextContent('VeterinarianMember since —');
    expect(second).toHaveTextContent('nurseMember since ');
    expect(second).not.toHaveTextContent('—');
  });

  it('only converts the reported count when the member list is empty', () => {
    const valueOf = jest.fn(() => '3');
    const props = { memberCount: 0 };
    Object.defineProperty(props, 'memberCount', { value: { valueOf } });
    const { rerender } = render(<OrgMembers members={null} {...props} />);
    rerender(<OrgMembers members={MEMBERS} {...props} />);
    expect(valueOf).not.toHaveBeenCalled();
    rerender(<OrgMembers members={[]} {...props} />);
    expect(valueOf).toHaveBeenCalledTimes(1);
    expect(screen.getByText(/count above disagrees/i)).toBeInTheDocument();
  });

  it('keeps the original order of populated slots in a sparse list', () => {
    const sparse = new Array<SuperAdminOrganizationMember>(5);
    sparse[1] = MEMBERS[1];
    sparse[3] = MEMBERS[0];
    render(<OrgMembers members={sparse} memberCount={2} />);
    expect(screen.getAllByRole('link').map((link) => link.textContent)).toEqual([
      'user-2',
      'user-1',
    ]);
  });

  it('names no cause for a failed read', () => {
    // The page catches every failure, so copy that explains one of them is a
    // diagnosis for the rest - and naming the missing endpoint would go stale
    // the day it ships.
    render(<OrgMembers members={null} memberCount={4} />);

    expect(screen.getByText(/Couldn't load the member list/i)).toBeInTheDocument();
    expect(screen.queryByText(/endpoint/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/connected/i)).not.toBeInTheDocument();
  });

  it('distinguishes a failed read from an organisation with no members', () => {
    const { rerender } = render(<OrgMembers members={null} memberCount={4} />);
    expect(screen.getByText(/Couldn't load the member list/i)).toBeInTheDocument();
    expect(screen.queryByText(/No active members/i)).not.toBeInTheDocument();

    rerender(<OrgMembers members={[]} memberCount={0} />);
    expect(screen.getByText(/No active members/i)).toBeInTheDocument();
    expect(screen.queryByText(/Couldn't load the member list/i)).not.toBeInTheDocument();
  });

  it('flags an empty list that contradicts the count, rather than showing them side by side', () => {
    // memberCount and the list are resolved by one predicate, so a disagreement
    // means something matched for one and not the other - which is exactly the
    // defect this list was added alongside.
    render(<OrgMembers members={[]} memberCount={7} />);

    expect(screen.getByText(/count above disagrees/i)).toBeInTheDocument();
  });

  it('says nothing about the count when an empty list agrees with it', () => {
    render(<OrgMembers members={[]} memberCount={0} />);

    expect(screen.queryByText(/count above disagrees/i)).not.toBeInTheDocument();
  });

  it('shows the local calendar day the member joined', () => {
    const since = '2024-02-29T23:30:00Z';
    render(<OrgMembers members={[{ ...MEMBERS[0], since }]} memberCount={1} />);

    const day = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' }).format(new Date(since));
    expect(screen.getByText(`Member since ${day}`)).toBeInTheDocument();
  });

  it('renders an unparseable join date as a dash rather than Invalid Date', () => {
    render(
      <OrgMembers
        members={[{ userId: 'user-3', roleCode: 'doctor', since: 'not-a-date' }]}
        memberCount={1}
      />
    );

    expect(screen.getByText('Member since —')).toBeInTheDocument();
  });
});
