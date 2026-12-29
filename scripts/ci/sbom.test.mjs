// Tests for scripts/ci/sbom.sh. Every case runs the real script against a
// throwaway repository root with a stand-in syft (and, where a download would
// happen, a stand-in curl), so nothing here touches the network. The real tool
// runs in .github/workflows/sbom.yml, straight after these tests.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test, { after } from 'node:test';
import assert from 'node:assert/strict';

const SCRIPT = path.join(import.meta.dirname, 'sbom.sh');
const SHA = '13e8eb9b0d61ecc7be4c06753a7f4057d703f79c';

const PROD_MODULES = [
  'included:',
  '  dependencies: true',
  '  devDependencies: false',
  '  optionalDependencies: true',
  'nodeLinker: hoisted',
  '',
].join('\n');

// A stand-in syft: answers the version probe with `version`, and on `scan`
// records its arguments and writes FAKE_CDX / an SPDX stub to the -o targets.
const FAKE_SYFT = `#!/usr/bin/env bash
if [ "$1" = version ]; then echo "Version: \${FAKE_SYFT_VERSION}"; exit 0; fi
printf '%s\\n' "$@" > "$(dirname "$0")/../syft-args"
for arg in "$@"; do
  case "$arg" in
    cyclonedx-json=*) printf '%s' "\${FAKE_CDX}" > "\${arg#cyclonedx-json=}" ;;
    spdx-json=*) printf '{"spdxVersion":"SPDX-2.3","documentDescribes":["SPDXRef-app"],"packages":[{"SPDXID":"SPDXRef-app","name":"superadmin"}]}' > "\${arg#spdx-json=}" ;;
  esac
done
`;

// A stand-in curl that writes junk to its -o target, as a tampered or
// truncated download would.
const JUNK_CURL = `#!/usr/bin/env bash
while [ "$#" -gt 0 ]; do
  if [ "$1" = -o ]; then printf 'not the release tarball' > "$2"; fi
  shift
done
`;

const FAILING_CURL = `#!/usr/bin/env bash
echo "curl was called" >&2
exit 7
`;

function fakeRoot({ modules = PROD_MODULES, syft = true, curl = FAILING_CURL } = {}) {
  const root = mkdtempSync(path.join(tmpdir(), 'sbom-test-'));
  const bin = path.join(root, '.security-tools', 'bin');
  mkdirSync(bin, { recursive: true });
  if (syft) writeFileSync(path.join(bin, 'syft'), FAKE_SYFT, { mode: 0o755 });
  if (curl) writeFileSync(path.join(bin, 'curl'), curl, { mode: 0o755 });
  if (modules !== null) {
    mkdirSync(path.join(root, 'node_modules'));
    writeFileSync(path.join(root, 'node_modules', '.modules.yaml'), modules);
  }
  const manifest = (dir, dependencies) => {
    mkdirSync(path.join(root, dir), { recursive: true });
    writeFileSync(path.join(root, dir, 'package.json'), JSON.stringify({ dependencies }));
  };
  manifest('apps/admin', { '@superadmin/database': 'workspace:^', next: '16.3.5' });
  for (const file of ['Cargo.toml', 'Cargo.lock', 'src']) {
    symlinkSync(
      path.resolve(import.meta.dirname, '../../apps/admin', file),
      path.join(root, 'apps/admin', file)
    );
  }
  manifest('packages/database', { '@prisma/client': '^7.10.0', pg: '^8.16.3' });
  // A directory with no package.json is not a workspace package and is skipped.
  mkdirSync(path.join(root, 'packages', 'no-manifest'));
  return root;
}

// The shape syft writes: a library component per package, and a file
// component per manifest it read, named by path and carrying its hashes.
function cdx(names, files = names.map((name) => `/node_modules/${name}/package.json`)) {
  return JSON.stringify({
    bomFormat: 'CycloneDX',
    metadata: { component: { 'bom-ref': 'app' } },
    components: [
      ...names.map((name) => ({ type: 'library', name })),
      ...files.map((name) => ({ type: 'file', name })),
    ],
  });
}

function run(root, env = {}, args = []) {
  const result = spawnSync('bash', [SCRIPT, ...args], {
    encoding: 'utf8',
    env: {
      ...process.env,
      SBOM_REPO_ROOT: root,
      GITHUB_SHA: SHA,
      FAKE_SYFT_VERSION: '1.50.0',
      FAKE_CDX: cdx(['next', '@prisma/client', 'pg']),
      ...env,
    },
  });
  return { ...result, output: `${result.stdout}${result.stderr}` };
}

test('arguments are refused with usage, exit 2', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root, {}, ['all']);
  assert.equal(status, 2);
  assert.match(stderr, /usage/);
});

test('no node_modules is exit 2 and says how to install', (t) => {
  const root = fakeRoot({ modules: null });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root);
  assert.equal(status, 2);
  assert.match(stderr, /node_modules missing - run pnpm install --frozen-lockfile --prod/);
  assert.equal(existsSync(path.join(root, '.security-tools', 'syft-args')), false);
});

test('a node_modules with devDependencies is refused before anything is cataloged', (t) => {
  const root = fakeRoot({
    modules: PROD_MODULES.replace('devDependencies: false', 'devDependencies: true'),
  });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root);
  assert.equal(status, 2);
  assert.match(stderr, /includes devDependencies/);
  assert.equal(existsSync(path.join(root, '.security-tools', 'syft-args')), false);
});

let releaseRoot;
after(() => {
  if (releaseRoot) rmSync(releaseRoot, { recursive: true, force: true });
});

function stageRelease(root) {
  if (!releaseRoot) {
    releaseRoot = fakeRoot();
    const tools = path.join(releaseRoot, '.security-tools/bin');
    writeFileSync(
      path.join(tools, 'next'),
      '#!/bin/sh\nset -eu\n[ "$*" = "build --webpack" ]\nmkdir -p .next/server\ncp native/index.node .next/server/superadmin.node\n',
      { mode: 0o755 }
    );
    const result = spawnSync('cargo', ['run', '--locked', '--bin', 'sbom', '--', '--build-admin'], {
      cwd: path.resolve(import.meta.dirname, '../../apps/admin'),
      env: { ...process.env, SBOM_REPO_ROOT: releaseRoot, PATH: `${tools}:${process.env.PATH}` },
      encoding: 'utf8',
    });
    assert.equal(result.status, 0, result.stderr);
  }
  for (const dir of ['target/packaged', 'native', '.next/server']) {
    cpSync(path.join(releaseRoot, 'apps/admin', dir), path.join(root, 'apps/admin', dir), {
      recursive: true,
    });
  }
}

function checkRelease(root, cdx, spdx) {
  const built = readFileSync(path.join(root, 'compiled'));
  const addon = path.join(root, 'superadmin.node');
  assert.deepEqual(readFileSync(addon), built);
  assert.deepEqual(readFileSync(path.join(root, 'apps/admin/native/index.node')), built);
  assert.deepEqual(readFileSync(path.join(root, 'apps/admin/.next/server/superadmin.node')), built);
  const digest = createHash('sha256').update(built).digest('hex');
  const native = (format) =>
    JSON.parse(
      readFileSync(
        path.join(root, 'apps/admin/.next/server/superadmin.native.' + format + '.json'),
        'utf8'
      )
    );
  const cyclone = native('cdx');
  const software = native('spdx');
  assert.equal(cyclone.bomFormat, 'CycloneDX');
  assert.equal(software.spdxVersion, 'SPDX-2.3');
  const library = (component) => component.name === 'superadmin.node';
  assert.equal(cyclone.components.find(library).hashes[0].content, digest);
  assert.equal(software.packages.find(library).checksums[0].checksumValue, digest);
  for (const [parts, combined] of [
    [cyclone.components, cdx.components],
    [software.packages.slice(1), spdx.packages],
  ]) {
    assert.deepEqual(combined.slice(-parts.length), parts);
  }
  assert.equal(typeof createRequire(import.meta.url)(addon).publicHealth, 'function');

  const target = spawnSync('rustc', ['-vV'], {
    cwd: path.resolve(import.meta.dirname, '../../apps/admin'),
    encoding: 'utf8',
  });
  assert.equal(target.status, 0);
  const host = /^host: (.+)$/m.exec(target.stdout)[1];
  function find(name) {
    const components = cdx.components.filter((c) => c.name === name);
    const packages = spdx.packages.filter((p) => p.name === name);
    assert.equal(components.length, 1, name);
    assert.equal(packages.length, 1, name);
    const [component] = components;
    const [pkg] = packages;
    assert.ok(component.version);
    assert.equal(component.version, pkg.versionInfo);
    return { component, pkg };
  }
  const { component, pkg } = find('superadmin.node');
  assert.deepEqual(component.hashes, [{ alg: 'SHA-256', content: digest }]);
  assert.deepEqual(pkg.checksums, [{ algorithm: 'SHA256', checksumValue: digest }]);
  assert.equal(pkg.packageFileName, '.next/server/superadmin.node');
  assert.equal(pkg.sourceInfo, `Rust target: ${host}`);
  assert.deepEqual(component.properties, [
    { name: 'target', value: host },
    { name: 'path', value: pkg.packageFileName },
  ]);
  for (const name of ['neon-macros', 'serde_derive', 'syn', 'windows-link', 'wasi']) {
    assert.ok(!cdx.components.some((c) => c.purl?.startsWith(`pkg:cargo/${name}@`)));
    assert.ok(!spdx.packages.some((p) => p.name === name));
  }
  for (const [from, to] of [
    ['app', 'superadmin.node'],
    ['superadmin.node', 'neon'],
    ['superadmin.node', 'regex'],
    ['superadmin.node', 'serde'],
    ['superadmin.node', 'serde_json'],
    ['neon', 'serde_json'],
    ['serde_json', 'memchr'],
    ['regex', 'memchr'],
  ]) {
    const parent = from === 'app' ? null : find(from);
    const child = find(to);
    const ref = parent?.component['bom-ref'] ?? 'app';
    const id = parent?.pkg.SPDXID ?? 'SPDXRef-app';
    assert.ok(
      cdx.dependencies.some(
        (d) => d.ref === ref && d.dependsOn.includes(child.component['bom-ref'])
      ),
      `${from} -> ${to}`
    );
    assert.ok(
      spdx.relationships.some(
        (r) =>
          r.spdxElementId === id &&
          r.relationshipType === 'DEPENDS_ON' &&
          r.relatedSpdxElement === child.pkg.SPDXID
      ),
      `${from} -> ${to}`
    );
  }
}

test('a production install writes both formats for the deployed commit', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  stageRelease(root);
  const bin = path.join(root, '.security-tools', 'bin');
  writeFileSync(
    path.join(bin, 'sha256sum'),
    `#!/bin/sh
set -eu
export PATH="$ORIGINAL_PATH"
case "$1" in
  */libsuperadmin.so|*/libsuperadmin.dylib) cp "$1" "$SBOM_REPO_ROOT/compiled" ;;
  */.next/server/superadmin.node) cp "$1" "$SBOM_REPO_ROOT/superadmin.node" ;;
esac
if command -v sha256sum >/dev/null; then exec sha256sum "$@"; fi
exec shasum -a 256 "$@"
`,
    { mode: 0o755 }
  );
  const { status, stdout, output } = run(root, {
    PATH: `${bin}:${process.env.PATH}`,
    ORIGINAL_PATH: process.env.PATH,
  });
  assert.equal(status, 0, output);
  const cdxFile = path.join(root, 'security', 'sbom', 'superadmin.cdx.json');
  const spdxFile = path.join(root, 'security', 'sbom', 'superadmin.spdx.json');
  const cdxReport = JSON.parse(readFileSync(cdxFile, 'utf8'));
  const spdxReport = JSON.parse(readFileSync(spdxFile, 'utf8'));
  assert.equal(cdxReport.bomFormat, 'CycloneDX');
  assert.equal(spdxReport.spdxVersion, 'SPDX-2.3');
  checkRelease(root, cdxReport, spdxReport);
  assert.match(stdout, /SBOM lists 3 packages,/);
  assert.match(stdout, new RegExp(`SBOMs written for ${SHA}`));

  const args = readFileSync(path.join(root, '.security-tools', 'syft-args'), 'utf8').split('\n');
  assert.equal(args[0], 'scan');
  assert.equal(args[1], `dir:${root}`);
  // Only the installed-package cataloger: the lockfile would add every
  // development tool.
  const catalogers = args.indexOf('--override-default-catalogers');
  assert.notEqual(catalogers, -1);
  assert.equal(args[catalogers + 1], 'javascript-package-cataloger');
  assert.equal(args[args.indexOf('--source-version') + 1], SHA);
});

test('a scoped runtime dependency encoded as group and name still counts', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  stageRelease(root);
  const FAKE_CDX = JSON.stringify({
    metadata: { component: { 'bom-ref': 'app' } },
    components: [
      { type: 'library', name: 'next' },
      { type: 'library', group: '@prisma', name: 'client' },
      { type: 'library', name: 'pg' },
    ],
  });
  const { status, output } = run(root, { FAKE_CDX });
  assert.equal(status, 0, output);
});

test('a runtime dependency missing from the SBOM is exit 1 and is named', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  // A file component is a manifest, not a package, so one named pg does not
  // stand in for the package.
  const FAKE_CDX = cdx(['next', '@prisma/client'], ['pg']);
  const { status, stderr } = run(root, { FAKE_CDX });
  assert.equal(status, 1);
  assert.match(stderr, /SBOM is missing runtime dependencies: pg$/m);
  assert.doesNotMatch(stderr, /next/);
});

test('a repository without a packages directory still checks the apps', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  rmSync(path.join(root, 'packages'), { recursive: true });
  const { status, stderr } = run(root, { FAKE_CDX: cdx(['@prisma/client', 'pg']) });
  assert.equal(status, 1);
  assert.match(stderr, /SBOM is missing runtime dependencies: next$/m);
});

test('an SBOM with no components fails and lists every runtime dependency', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root, { FAKE_CDX: '{}' });
  assert.equal(status, 1);
  assert.match(stderr, /missing runtime dependencies: @prisma\/client, next, pg/);
});

test('syft at the pinned version is used as is, with no download', (t) => {
  const root = fakeRoot();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  stageRelease(root);
  const { status, output } = run(root);
  assert.equal(status, 0, output);
  assert.doesNotMatch(output, /installing syft|curl was called/);
});

test('syft at another version triggers a download, and a digest mismatch installs nothing', (t) => {
  const root = fakeRoot({ curl: JUNK_CURL });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root, { FAKE_SYFT_VERSION: '1.49.0' });
  assert.equal(status, 1);
  assert.match(stderr, /installing syft v1\.50\.0/);
  assert.match(stderr, /DIGEST MISMATCH for syft_1\.50\.0_(linux|darwin)_(amd64|arm64)\.tar\.gz/);
  // The stand-in syft was not replaced, and nothing was cataloged.
  assert.match(readFileSync(path.join(root, '.security-tools', 'bin', 'syft'), 'utf8'), /FAKE_CDX/);
  assert.equal(existsSync(path.join(root, '.security-tools', 'syft-args')), false);
});

test('a failed download stops the run', (t) => {
  const root = fakeRoot({ syft: false });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { status, stderr } = run(root, { PATH: `/usr/bin:/bin` });
  assert.notEqual(status, 0);
  assert.match(stderr, /curl was called/);
  assert.equal(existsSync(path.join(root, 'security', 'sbom', 'superadmin.cdx.json')), false);
});
