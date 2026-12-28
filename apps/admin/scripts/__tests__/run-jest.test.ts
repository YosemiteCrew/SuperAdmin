/**
 * @jest-environment node
 */
// Tests for the jest wrapper's exit-status handling.
//
// The wrapper is the only path CI takes to the test suite, and `turbo` keys the
// task result off its exit status, so any run it reports as 0 is a green
// required check. These tests pin what it must NOT report as success.
//
// They stub the TOOL rather than the call site: a directory holding an
// executable named `jest` becomes the entire PATH, so the wrapper's real
// `spawn('jest', ...)` is exercised end to end. Asserting on an exported helper
// instead would leave the wiring — which is where the defect lived — untested.
// PATH is replaced rather than prepended: the ambient PATH under a pnpm script
// contains node_modules/.bin, so anything less would find the real jest and run
// the whole suite inside one of its own tests.
//
// Written as a jest test rather than a `node:test` script (the convention for
// scripts/ elsewhere in this repo) so that it runs inside the existing required
// `Test` step rather than needing a CI home of its own.
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const project = path.resolve(__dirname, '../..');
let buildDir: string;
let wrapper: string;

beforeAll(() => {
  buildDir = mkdtempSync(path.join(os.tmpdir(), 'admin-runner-'));
  wrapper = path.join(buildDir, 'run-jest');
  execFileSync('rustc', ['--edition=2024', 'src/bin/run-jest.rs', '-o', wrapper], { cwd: project });
});

afterAll(() => {
  if (buildDir) rmSync(buildDir, { force: true, recursive: true });
});

let stubDir: string;

/**
 * Install `body` as the `jest` executable the wrapper will find.
 * The shebang names this node binary outright so the stub does not need
 * anything else on PATH to run.
 */
function stubJest(body: string): void {
  const stub = path.join(stubDir, 'jest');
  writeFileSync(stub, `#!${process.execPath}\n${body}\n`);
  chmodSync(stub, 0o755);
}

/** Run the wrapper against the stub directory alone. */
function runWrapper(
  options: { args: string[]; ci?: string } = { args: ['--someArg'], ci: 'true' }
) {
  const result = spawnSync(wrapper, options.args, {
    encoding: 'utf8',
    env: {
      CI: options.ci,
      // This repo's ProcessEnv augmentation makes NODE_ENV required, and the
      // env is replaced rather than spread, so it has to be named here.
      NODE_ENV: 'test',
      PATH: stubDir,
    },
  });
  return { status: result.status, stderr: result.stderr ?? '', stdout: result.stdout ?? '' };
}

beforeEach(() => {
  stubDir = mkdtempSync(path.join(os.tmpdir(), 'run-jest-stub-'));
});

afterEach(() => {
  rmSync(stubDir, { force: true, recursive: true });
});

describe('test selection', () => {
  it.each([undefined, 'false', '1', 'TRUE'])('blocks untargeted runs with CI=%s', (ci) => {
    stubJest("process.stdout.write('started');");
    const args = ['--watch', '--watchAll=true', 'x--testRegex', '--testPath'];
    const { status, stderr, stdout } = runWrapper({ args, ci });
    expect(status).toBe(1);
    expect(stderr).toContain('Full test suite run blocked');
    expect(stdout).toBe('');
  });

  it.each(['--testPathPatterns=users', '--testRegex=^a.*$', '--watchAll'])(
    'forwards %s and every argument literally',
    (target) => {
      stubJest('process.stdout.write(JSON.stringify(process.argv.slice(2)));');
      const args = ['--runInBand', target, '--', 'Å β', '', '$HOME', '*.tsx'];
      const { status, stderr, stdout } = runWrapper({ args });
      expect(status).toBe(0);
      expect(stderr).toBe('');
      expect(stdout).toBe(JSON.stringify(args));
    }
  );
});

describe('test exit status', () => {
  it('passes a successful jest run through as 0', () => {
    stubJest('process.exit(0);');
    expect(runWrapper().status).toBe(0);
  });

  // The must-fail arm. Without it, an assertion that the other cases are
  // non-zero could be satisfied by a wrapper that fails unconditionally.
  it('passes a failing jest run through as its own non-zero code', () => {
    stubJest('process.exit(3);');
    expect(runWrapper().status).toBe(3);
  });

  it('reports failure when jest is killed by a signal', () => {
    // A terminated test process must fail even when there is no exit code.
    stubJest("process.kill(process.pid, 'SIGKILL');");
    const { status, stderr } = runWrapper();
    expect(status).not.toBe(0);
    // Check the diagnostic as well as the exit code.
    expect(stderr).toContain('SIGKILL');
  });

  it('reports failure when jest cannot be started at all', () => {
    // An empty directory distinguishes a launch failure from a failing test.
    const { status, stderr } = runWrapper();
    expect(status).not.toBe(0);
    expect(stderr).toContain('Could not start jest');
  });
});
