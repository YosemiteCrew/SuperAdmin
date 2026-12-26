// Compare branches in throwaway repositories.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
  'branch-drift',
  '--',
];

function repository(t) {
  const root = mkdtempSync(path.join(tmpdir(), 'branch-drift-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => {
    const result = spawnSync('git', args, {
      cwd: root,
      encoding: 'utf8',
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: 'Test',
        GIT_AUTHOR_EMAIL: 'test@example.test',
        GIT_COMMITTER_NAME: 'Test',
        GIT_COMMITTER_EMAIL: 'test@example.test',
        GIT_CONFIG_GLOBAL: '/dev/null',
        GIT_CONFIG_SYSTEM: '/dev/null',
      },
    });
    assert.equal(result.status, 0, `git ${args.join(' ')}: ${result.stderr}`);
    return result.stdout;
  };
  const commit = (file, subject) => {
    writeFileSync(path.join(root, file), `${subject}\n`);
    git('add', file);
    git('commit', '--quiet', '-m', subject);
  };
  git('init', '--quiet', '--initial-branch=main');
  commit('base.txt', 'chore: start');
  git('branch', 'dev');
  const drift = (...args) =>
    spawnSync('cargo', [...command, ...args], { cwd: root, encoding: 'utf8' });
  return { root, git, commit, drift };
}

test('passes when dev has everything that is on main', (t) => {
  const { git, commit, drift } = repository(t);
  git('checkout', '--quiet', 'dev');
  commit('feature.txt', 'feat: only on dev');

  const result = drift('main', 'dev');

  assert.equal(result.status, 0);
  assert.match(result.stdout, /dev has every change that is on main/);
});

test('fails and names each commit main has that dev lacks', (t) => {
  const { commit, drift } = repository(t);
  commit('fix.txt', 'fix: straight to main');
  commit('other.txt', 'fix: another one');

  const result = drift('main', 'dev');

  assert.equal(result.status, 1);
  assert.match(result.stdout, /main has 2 commit\(s\) that dev lacks/);
  assert.match(result.stdout, /fix: straight to main/);
  assert.match(result.stdout, /fix: another one/);
});

test('passes after dev is merged into main, ignoring the merge commit', (t) => {
  const { git, commit, drift } = repository(t);
  git('checkout', '--quiet', 'dev');
  commit('feature.txt', 'feat: ready to release');
  git('checkout', '--quiet', 'main');
  git('merge', '--quiet', '--no-ff', '-m', 'chore: promote dev to main', 'dev');

  const result = drift('main', 'dev');

  assert.equal(result.status, 0);
});

test('fails when a merge commit on main carries a change of its own', (t) => {
  const { root, git, commit, drift } = repository(t);
  git('checkout', '--quiet', 'dev');
  commit('feature.txt', 'feat: ready to release');
  git('checkout', '--quiet', 'main');
  git('merge', '--quiet', '--no-ff', '--no-commit', 'dev');
  writeFileSync(path.join(root, 'feature.txt'), 'edited while merging\n');
  git('add', 'feature.txt');
  git('commit', '--quiet', '-m', 'chore: promote dev to main');
  const result = drift('main', 'dev');
  assert.equal(result.status, 1);
  assert.match(result.stdout, /main has 1 commit\(s\) that dev lacks/);
  assert.match(result.stdout, /chore: promote dev to main/);
});

test('reruns the pull request check when the target branch changes', () => {
  const workflow = readFileSync(
    path.join(import.meta.dirname, '../../.github/workflows/branch-drift.yml'),
    'utf8'
  );
  const types = /pull_request:\n\s+types: \[([^\]]+)\]/.exec(workflow);
  assert.ok(types, 'pull_request types are listed');
  assert.ok(
    types[1]
      .split(',')
      .map((type) => type.trim())
      .includes('edited')
  );
});

test('compares the branches on every pull request into main', () => {
  const workflow = readFileSync(
    path.join(import.meta.dirname, '../../.github/workflows/branch-drift.yml'),
    'utf8'
  );
  const job = /\n {2}contained:\n {4}name: dev contains main\n {4}if: (.+)\n/.exec(workflow);
  assert.ok(job, 'the job has a condition');
  assert.equal(job[1], "github.event_name != 'pull_request' || github.base_ref == 'main'");
});

test('passes again once main is merged back into dev', (t) => {
  const { git, commit, drift } = repository(t);
  commit('fix.txt', 'fix: straight to main');
  assert.equal(drift('main', 'dev').status, 1);
  git('checkout', '--quiet', 'dev');
  git('merge', '--quiet', '--no-ff', '-m', 'chore: merge main into dev', 'main');

  assert.equal(drift('main', 'dev').status, 0);
});

test('exits 2 on wrong usage and on a ref that does not exist', (t) => {
  const { drift } = repository(t);

  assert.equal(drift('main').status, 2);
  const unknown = drift('main', 'no-such-branch');
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /unknown ref: no-such-branch/);
});
