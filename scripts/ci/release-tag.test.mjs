// Every case runs the release command inside a
// throwaway git repository.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import assert from 'node:assert/strict';

const command = [
  'run',
  '--quiet',
  '--locked',
  '--manifest-path',
  path.resolve(import.meta.dirname, '../../apps/admin/Cargo.toml'),
  '--bin',
  'release-tag',
  '--',
];
const GIT_ENV = {
  GIT_AUTHOR_NAME: 'Test',
  GIT_AUTHOR_EMAIL: 'test@example.test',
  GIT_COMMITTER_NAME: 'Test',
  GIT_COMMITTER_EMAIL: 'test@example.test',
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_SYSTEM: '/dev/null',
};

function repository(t) {
  const root = mkdtempSync(path.join(tmpdir(), 'release-tag-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => {
    const result = spawnSync('git', args, {
      cwd: root,
      encoding: 'utf8',
      env: { ...process.env, ...GIT_ENV },
    });
    assert.equal(result.status, 0, `git ${args.join(' ')}: ${result.stderr}`);
  };
  const commit = (subject) => {
    writeFileSync(path.join(root, 'file.txt'), `${subject}\n`);
    git('add', 'file.txt');
    git('commit', '--quiet', '-m', subject);
  };
  const nextTag = (date) =>
    spawnSync('cargo', command, {
      cwd: root,
      encoding: 'utf8',
      env: { ...process.env, ...GIT_ENV, ...(date === undefined ? {} : { RELEASE_DATE: date }) },
    });
  git('init', '--quiet', '--initial-branch=main');
  commit('chore: start');
  return { git, commit, nextTag };
}

test('names the first release of a day by its date', (t) => {
  const { nextTag } = repository(t);
  const result = nextTag('2026.12.25');
  assert.equal(result.status, 0);
  assert.equal(result.stdout, 'v2026.12.25\n');
});

test('numbers a later release on the same day', (t) => {
  const { git, commit, nextTag } = repository(t);
  git('tag', 'v2026.12.25');
  commit('fix: one');
  assert.equal(nextTag('2026.12.25').stdout, 'v2026.12.25.2\n');
  git('tag', 'v2026.12.25.2');
  commit('fix: two');
  assert.equal(nextTag('2026.12.25').stdout, 'v2026.12.25.3\n');
});

test('refuses a commit that is already released', (t) => {
  const { git, nextTag } = repository(t);
  git('tag', 'v2026.12.24');
  const result = nextTag('2026.12.25');
  assert.equal(result.status, 1);
  assert.equal(result.stdout, '');
  assert.match(result.stderr, /already released as v2026\.12\.24/);
});

test('ignores tags that are not releases', (t) => {
  const { git, nextTag } = repository(t);
  git('tag', 'checkpoint');
  assert.equal(nextTag('2026.12.25').stdout, 'v2026.12.25\n');
});

test('uses today in UTC when no date is given', (t) => {
  const { nextTag } = repository(t);
  const result = nextTag();
  assert.equal(result.status, 0);
  assert.match(result.stdout, /^v\d{4}\.\d{2}\.\d{2}\n$/);
});

test('rejects a date in another form', (t) => {
  const { nextTag } = repository(t);
  const result = nextTag('25-12-2026');
  assert.equal(result.status, 2);
  assert.equal(result.stdout, '');
});
