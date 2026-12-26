/**
 * @jest-environment node
 */

import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const EXPECTED_SHA = 'a'.repeat(40);
const MOVED_SHA = 'b'.repeat(40);
const REPO_ROOT = path.resolve(__dirname, '../../../../..');
const WORKFLOW = path.join(REPO_ROOT, '.github/workflows/deployed-commit.yml');
const SCRIPT = 'scripts/ci/wait-for-deployed-main.sh';
const ADMIN_ORIGIN = 'https://example.test';
const HEALTH_URL = `${ADMIN_ORIGIN}/api/health`;

function workflowScript(): string {
  const lines = readFileSync(WORKFLOW, 'utf8').split('\n');
  const start = lines.indexOf('        run: |');
  if (start === -1) throw new Error('workflow run block not found');
  return lines
    .slice(start + 1)
    .map((line) => (line.startsWith('          ') ? line.slice(10) : line))
    .join('\n');
}

describe('wait-for-deployed-main', () => {
  let stubDirectory: string;

  beforeEach(() => {
    stubDirectory = mkdtempSync(path.join(os.tmpdir(), 'deployed-commit-'));
    const binaryDirectory = path.join(stubDirectory, 'apps/admin/target/debug');
    mkdirSync(binaryDirectory, { recursive: true });
    const intakeStub = path.join(binaryDirectory, 'intake-readiness');
    const nodeStub = path.join(stubDirectory, 'node');
    const ghStub = path.join(stubDirectory, 'gh');
    const curlStub = path.join(stubDirectory, 'curl');
    // Stands in for assert-deployed.js, and refuses to answer unless it was
    // asked about the expected commit and health URL through the real script path.
    writeFileSync(
      nodeStub,
      `#!${process.execPath}\n` +
        `const [script, ...args] = process.argv.slice(2);\n` +
        `if (!script.endsWith('/apps/admin/src/ci/assert-deployed.js')) process.exit(9);\n` +
        `if (args[args.indexOf('--sha') + 1] !== process.env.STUB_SHA) process.exit(9);\n` +
        `if (args[args.indexOf('--url') + 1] !== process.env.STUB_URL) process.exit(8);\n` +
        `if (Number(process.env.DEPLOY_CHECK_EXIT)) process.exit(Number(process.env.DEPLOY_CHECK_EXIT));\n` +
        `if (Number(process.env.CURL_EXIT)) process.exit(0);\n` +
        `let calls = 0;\n` +
        `global.fetch = async () => {\n` +
        `  const buildSha = calls++ ? process.env.NEXT_SHA : process.env.STUB_SHA;\n` +
        `  return Response.json({ buildSha, intake: { contact: 'configured' } });\n` +
        `};\n` +
        `require(script).main(args).then(code => process.exit(calls === 1 ? code : 8));\n`
    );
    writeFileSync(
      intakeStub,
      `#!${process.execPath}\n` +
        `const { readFileSync } = require('node:fs');\n` +
        `const args = process.argv.slice(2);\n` +
        `if (args[1] !== process.env.STUB_SHA || args[2] !== '--require' || args[3] !== 'contact') process.exit(9);\n` +
        `const body = JSON.parse(readFileSync(args[0], 'utf8'));\n` +
        `if (body.buildSha !== process.env.STUB_SHA || body.intake.contact !== 'configured') process.exit(9);\n` +
        `process.stdout.write('INTAKE_CALLED\\n');\n` +
        `process.exit(Number(process.env.INTAKE_CHECK_EXIT));\n`
    );
    chmodSync(intakeStub, 0o755);
    // Answers only the lookup of main's tip in this repository.
    writeFileSync(
      ghStub,
      `#!${process.execPath}\n` +
        `if (process.argv[3] !== 'repos/example/repository/commits/main') process.exit(9);\n` +
        `const code = Number(process.env.TIP_EXIT);\nif (code) process.exit(code);\n` +
        `process.stdout.write(process.env.TIP_OUTPUT ?? '');\n`
    );
    writeFileSync(
      curlStub,
      `#!${process.execPath}\n` +
        `const { writeFileSync } = require('node:fs');\n` +
        `const args = process.argv.slice(2);\n` +
        `const code = Number(process.env.CURL_EXIT);\n` +
        `if (code) process.exit(code);\n` +
        `const output = args[args.indexOf('--output') + 1];\n` +
        `if (!output || args.at(-1) !== process.env.STUB_URL) process.exit(9);\n` +
        `writeFileSync(output, JSON.stringify({ buildSha: process.env.NEXT_SHA, intake: {} }));\n`
    );
    chmodSync(nodeStub, 0o755);
    chmodSync(ghStub, 0o755);
    chmodSync(curlStub, 0o755);
  });

  afterEach(() => {
    rmSync(stubDirectory, { force: true, recursive: true });
  });

  function run(
    args: string[],
    deployCheckExit: number,
    tipOutput = EXPECTED_SHA,
    tipExit = 0,
    intakeCheckExit = 0,
    curlExit = 0,
    adminOrigin = ADMIN_ORIGIN
  ): { status: number | null; stdout: string } {
    const result = spawnSync('/bin/bash', args, {
      encoding: 'utf8',
      cwd: REPO_ROOT,
      env: {
        ...process.env,
        PATH: `${stubDirectory}:${process.env.PATH ?? ''}`,
        GITHUB_WORKSPACE: stubDirectory,
        ADMIN_ORIGIN: adminOrigin,
        EXPECTED_SHA,
        STUB_SHA: EXPECTED_SHA,
        NEXT_SHA: MOVED_SHA,
        STUB_URL: HEALTH_URL,
        TIMEOUT_SECONDS: '1',
        INTERVAL_SECONDS: '1',
        GITHUB_REPOSITORY: 'example/repository',
        DEPLOY_CHECK_EXIT: String(deployCheckExit),
        INTAKE_CHECK_EXIT: String(intakeCheckExit),
        CURL_EXIT: String(curlExit),
        TIP_OUTPUT: tipOutput,
        TIP_EXIT: String(tipExit),
      },
    });
    return { status: result.status, stdout: result.stdout ?? '' };
  }

  const runScript = (deployCheckExit: number, tipOutput?: string, tipExit?: number) =>
    run([SCRIPT, HEALTH_URL, EXPECTED_SHA], deployCheckExit, tipOutput, tipExit);

  const runWorkflowStep = (
    deployCheckExit: number,
    options: {
      tipOutput?: string;
      tipExit?: number;
      intakeCheckExit?: number;
      curlExit?: number;
    } = {}
  ) =>
    run(
      ['-c', workflowScript()],
      deployCheckExit,
      options.tipOutput,
      options.tipExit,
      options.intakeCheckExit,
      options.curlExit
    );

  describe('the script', () => {
    it('exits 0 when the expected commit is served', () => {
      expect(runScript(0, '', 99).status).toBe(0);
    });

    it('fails when main still points at the undeployed commit', () => {
      const result = runScript(1);

      expect(result.status).toBe(1);
      expect(result.stdout).toContain(`main is still ${EXPECTED_SHA}`);
    });

    it('exits 3 when a newer main commit superseded the deployment', () => {
      const result = runScript(1, MOVED_SHA);

      expect(result.status).toBe(3);
      expect(result.stdout).toContain(`SUPERSEDED: main has moved to ${MOVED_SHA}`);
    });

    it.each([
      ['', 2],
      ['not-an-object-name', 0],
    ])('fails closed when the current main tip is unreadable (%j, gh exit %i)', (tip, tipExit) => {
      const result = runScript(1, tip, tipExit);

      expect(result.status).toBe(1);
      expect(result.stdout).toContain('Supersession is unestablished');
    });

    it('refuses to run without both a health URL and a sha', () => {
      expect(run([SCRIPT, HEALTH_URL], 0).status).toBe(1);
    });
  });

  describe('the deployed-commit workflow step', () => {
    it('passes when the expected commit is served', () => {
      const result = runWorkflowStep(0, { tipOutput: '', tipExit: 99 });

      expect(result.status).toBe(0);
      expect(result.stdout).toContain('INTAKE_CALLED');
    });

    it('uses the matching response even if the next one would serve a different build', () => {
      const result = runWorkflowStep(0, { intakeCheckExit: 2 });
      expect(result.stdout).toContain('DEPLOYED:');
      expect(result.stdout).toContain('INTAKE_CALLED');
      expect(result.status).toBe(2);
    });

    it('passes when a newer main commit superseded the deployment', () => {
      const result = runWorkflowStep(1, { tipOutput: MOVED_SHA, intakeCheckExit: 99 });

      expect(result.status).toBe(0);
      expect(result.stdout).toContain(`SUPERSEDED: main has moved to ${MOVED_SHA}`);
      expect(result.stdout).not.toContain('INTAKE_CALLED');
    });

    it('fails when main still points at the undeployed commit', () => {
      expect(runWorkflowStep(1).status).toBe(1);
    });

    it('fails when the current main tip is unreadable', () => {
      expect(runWorkflowStep(1, { tipOutput: '', tipExit: 2 }).status).toBe(1);
    });

    it.each([1, 2])('propagates intake-readiness exit %i after a confirmed deploy', (exitCode) => {
      const result = runWorkflowStep(0, { intakeCheckExit: exitCode });

      expect(result.status).toBe(exitCode);
      expect(result.stdout).toContain('INTAKE_CALLED');
    });

    it('fails before the assertion when the health body cannot be fetched', () => {
      const result = runWorkflowStep(0, { curlExit: 22 });

      expect(result.status).toBe(22);
      expect(result.stdout).not.toContain('INTAKE_CALLED');
    });

    it('polls the same health URL when the origin ends with a slash', () => {
      expect(run(['-c', workflowScript()], 0, '', 99, 0, 0, `${ADMIN_ORIGIN}/`).status).toBe(0);
    });

    it('fails before polling when the deployed origin secret is missing', () => {
      const result = run(['-c', workflowScript()], 0, EXPECTED_SHA, 0, 0, 0, '');

      expect(result.status).toBe(1);
      expect(result.stdout).toContain('Missing repository secret: ADMIN_ORIGIN');
    });

    it('reads the deployed origin from a repository secret, never a literal', () => {
      const workflow = readFileSync(WORKFLOW, 'utf8');

      expect(workflow).toContain('          ADMIN_ORIGIN: ${{ secrets.ADMIN_ORIGIN }}\n');
      expect(workflow).not.toMatch(/https?:\/\//);
    });

    it('delegates to the script instead of carrying its own copy of the poll', () => {
      const step = workflowScript();

      expect(step).toContain(`bash ${SCRIPT} "\${ADMIN_ORIGIN%/}/api/health" "$EXPECTED_SHA"`);
      expect(step).toContain('"$GITHUB_WORKSPACE/apps/admin/target/debug/intake-readiness"');
      expect(step).toContain('"$health_file" "$EXPECTED_SHA" --require contact');
      expect(step).not.toContain('assert-deployed.js');
      expect(step).not.toContain('gh api');
    });
  });
});
