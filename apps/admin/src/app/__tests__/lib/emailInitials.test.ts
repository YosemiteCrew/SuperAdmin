import { emailInitials } from '@/app/lib/emailInitials';

describe('emailInitials', () => {
  it('uses the first two nonempty words before the domain', () => {
    expect(emailInitials('._Ana__de-La@example.test')).toBe('AD');
    expect(emailInitials('a.b.c@example.test')).toBe('AB');
  });

  it('keeps the original prefix for a single word', () => {
    expect(emailInitials('._alex@example.test')).toBe('._');
    expect(emailInitials('ßeta@example.test')).toBe('SSE');
  });

  it('does not use a domain as a second name', () => {
    expect(emailInitials('li@example.test')).toBe('LI');
    expect(emailInitials('x@example.test')).toBe('X');
  });

  it('keeps original character offsets when a name spans multiple units', () => {
    expect(emailInitials('😀.river@example.test')).toBe('\ud83dR');
    expect(emailInitials('😀@example.test')).toBe('😀');
  });

  it('displays the missing-name marker when the local part is absent', () => {
    expect(emailInitials(null)).toBe('—');
    expect(emailInitials('')).toBe('—');
    expect(emailInitials('@example.test')).toBe('—');
  });
});
