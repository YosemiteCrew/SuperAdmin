/**
 * @jest-environment node
 */

import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import nextConfig from '../../../../next.config';

const projectDir = path.resolve(__dirname, '../../../..');
const addon = path.join(projectDir, 'native/index.node');
const manifest = path.join(projectDir, 'Cargo.toml');
const gate = 'cargo run --locked --bin check-package -- "$(command -v node)" --routes';

function check(root: string) {
  return spawnSync(
    'cargo',
    [
      'run',
      '--locked',
      '--quiet',
      '--manifest-path',
      manifest,
      '--bin',
      'check-package',
      '--',
      process.execPath,
    ],
    { cwd: root, encoding: 'utf8' }
  );
}

describe('packaged submissions and downloads', () => {
  let root: string;
  let distDir: string;
  let file: string;
  beforeEach(() => {
    root = mkdtempSync(path.join(tmpdir(), 'admin-built-'));
    distDir = path.join(root, '.next');
    file = path.join(distDir, 'server/superadmin.node');
    mkdirSync(path.dirname(file), { recursive: true });
  });
  afterEach(() => rmSync(root, { force: true, recursive: true }));

  it('reads the packaged consent history when no development copy is present', async () => {
    await nextConfig.compiler?.runAfterProductionCompile?.({ projectDir, distDir });
    const mode = jest.replaceProperty(process.env, 'NODE_ENV', 'production');
    const directory = jest.spyOn(process, 'cwd').mockReturnValue(root);
    try {
      jest.isolateModules(() => {
        const { ledgerHistory, ledgerDecisions } =
          jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
        expect(ledgerHistory('subject-a')).toEqual({
          where: { subjectId: 'subject-a' },
          orderBy: { seq: 'desc' },
          take: 500,
        });
        const seq = BigInt('9007199254740993');
        expect(ledgerDecisions([null, seq])).toEqual({ where: { seq: { in: [seq] } } });
      });
    } finally {
      directory.mockRestore();
      mode.restore();
    }
  });

  it('uses the shipped file for both forms and both downloads', async () => {
    await nextConfig.compiler?.runAfterProductionCompile?.({ projectDir, distDir });
    expect(nextConfig.outputFileTracingIncludes?.['/*']).toContain(
      './.next/server/superadmin.node'
    );
    const result = check(root);
    expect(result.stderr).toBe('');
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('Packaged contact, consent and both CSV downloads passed.');
  }, 90000);

  it('rejects a package with only a checkout copy', () => {
    symlinkSync(path.dirname(addon), path.join(root, 'native'), 'dir');
    expect(check(root).status).toBe(1);
  }, 90000);

  it('rejects an incompatible file', () => {
    writeFileSync(file, 'invalid');
    const result = check(root);
    expect(result.stderr).toContain('Cannot load packaged submissions and downloads');
    expect(result.status).toBe(1);
  }, 90000);

  it('rejects a link outside the package', () => {
    symlinkSync(addon, file);
    const result = check(root);
    expect(result.stderr).toContain('Expected a packaged file');
    expect(result.status).toBe(1);
  }, 90000);

  it('installs the selected compiler and checks the package after both builds', () => {
    const settings = readFileSync(path.join(projectDir, 'rust-toolchain.toml'), 'utf8');
    const release = readFileSync(path.resolve(projectDir, '../../amplify.yml'), 'utf8');
    const ci = readFileSync(
      path.resolve(projectDir, '../../.github/workflows/ci-affected.yaml'),
      'utf8'
    );
    const pin = /channel = "([0-9]+\.[0-9]+\.[0-9]+)"/.exec(settings)?.[1];
    expect(pin).toBeDefined();
    expect(release).toContain(`export RUSTUP_TOOLCHAIN=${pin}`);
    expect(release.indexOf('sha256sum --check')).toBeGreaterThan(0);
    expect(release.indexOf('./rustup-init -y')).toBeGreaterThan(
      release.indexOf('sha256sum --check')
    );
    expect(release.indexOf('rustup toolchain install')).toBeGreaterThan(0);
    expect(release.indexOf('rustup toolchain install')).toBeLessThan(
      release.indexOf('pnpm run build')
    );
    for (const spec of [release, ci]) {
      const build = spec.indexOf('pnpm run build --filter admin');
      expect(build).toBeGreaterThan(0);
      expect(spec.indexOf(gate)).toBeGreaterThan(build);
    }
    expect(release.indexOf(gate)).toBeLessThan(release.indexOf('node "$NEXT_BIN" start'));
  });
});
