/**
 * @jest-environment node
 */
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import {
  ENV_FILES,
  REQUIRED_SCHEMA,
  resolveDatabaseUrl,
  schemaProblem,
} from '../../../../../../packages/database/scripts/assert-schema.js';

/**
 * The guard that stands in front of `prisma migrate deploy`.
 *
 * Dropping `?schema=superadmin` is a one-character change that produces no
 * error at any point: the migration re-runs into an empty `public`, the deploy
 * reports success, and the panel comes up looking freshly installed with the
 * compliance register invisible. This is the only thing between that change and
 * a live database, so it gets tested like a control rather than like a script.
 */

// Most fixtures carry no userinfo at all. A `user:secret@host` string in source
// is what the scanners on this repo read as a hardcoded credential, and they are
// right to: a fixture is not worth teaching a security gate to ignore that
// shape. The guard never looks at userinfo, so its absence changes nothing about
// what is under test.
const HOST = 'db.example.invalid:5432/postgres';
const url = (query: string) => `postgresql://${HOST}${query}`;

// The one case that must carry userinfo is the redaction check, and it is
// assembled at run time so no credential-shaped literal exists in the file.
const NAME_PART = 'example-operator';
const SECRET_PART = ['prose', 'standing', 'in', 'for', 'a', 'value'].join('-');
const urlWithUserInfo = (query: string) =>
  `postgresql://${NAME_PART}:${SECRET_PART}@${HOST}${query}`;

describe('schemaProblem', () => {
  it('accepts the required schema', () => {
    expect(schemaProblem(url(`?schema=${REQUIRED_SCHEMA}`))).toBeNull();
  });

  it('accepts it alongside other connection parameters', () => {
    expect(
      schemaProblem(url(`?pgbouncer=true&schema=${REQUIRED_SCHEMA}&connection_limit=1`))
    ).toBeNull();
  });

  it('rejects a URL with no schema parameter', () => {
    const problem = schemaProblem(url(''));
    expect(problem).toContain('no schema parameter');
    expect(problem).toContain(REQUIRED_SCHEMA);
  });

  it('rejects the public schema, and says which one it found', () => {
    const problem = schemaProblem(url('?schema=public'));
    expect(problem).toContain('schema=public');
  });

  it('rejects a near miss rather than matching loosely', () => {
    // A substring check would accept this and let the deploy run into the wrong
    // schema, which is the exact outcome the guard exists to prevent.
    expect(schemaProblem(url('?schema=superadmin_old'))).toContain('schema=superadmin_old');
  });

  // Prisma reports both of these itself, and more accurately. A second opinion
  // here would put a worse diagnosis in front of the real one.
  it('says nothing when DATABASE_URL is unset', () => {
    expect(schemaProblem(undefined)).toBeNull();
    expect(schemaProblem('')).toBeNull();
  });

  it('says nothing when DATABASE_URL is not a URL at all', () => {
    expect(schemaProblem('this is not a connection string')).toBeNull();
  });

  it('never puts any part of the credential in its output', () => {
    // The output goes to a build log, which is not a place a password can be
    // taken back out of.
    const problem = schemaProblem(urlWithUserInfo('?schema=public'));
    expect(problem).toContain('schema=public');
    expect(problem).not.toContain(SECRET_PART);
    expect(problem).not.toContain(NAME_PART);
    expect(problem).not.toContain('db.example.invalid');
  });
});

describe('resolveDatabaseUrl', () => {
  const env = (values: Record<string, string>) => values as NodeJS.ProcessEnv;

  it('reads DATABASE_URL from the environment', () => {
    expect(resolveDatabaseUrl(env({ DATABASE_URL: url('?schema=superadmin') }))).toContain(
      'schema=superadmin'
    );
  });

  it('returns nothing when the environment has no DATABASE_URL', () => {
    expect(resolveDatabaseUrl(env({}))).toBeUndefined();
  });

  // dotenv loads the .env files into process.env before this is called, which is
  // how Prisma resolves the same value - and dotenv does not overwrite a
  // variable that is already set, so the environment still wins. What this pins
  // is WHICH files: reading the wrong one would let the guard pass while Prisma
  // migrated on a different value.
  it('is backed by both files Prisma reads, addressed from the package not the cwd', () => {
    expect(ENV_FILES).toHaveLength(2);
    expect(ENV_FILES.every((file: string) => file.startsWith('/'))).toBe(true);
    expect(ENV_FILES[0].endsWith('/packages/database/.env')).toBe(true);
    expect(ENV_FILES[1].endsWith('/packages/database/prisma/.env')).toBe(true);
  });
});

const packageDir = dirname(ENV_FILES[0]);
const guard = join(packageDir, 'scripts', 'assert-schema.js');
const right = url('?schema=superadmin');
const wrong = url('?schema=public');
const unreadable = Symbol('directory');

function runGuard(rootFile?: string, schemaFile?: string | typeof unreadable, inherited?: string) {
  const root = mkdtempSync(join(tmpdir(), 'schema-guard-'));
  try {
    const script = join(root, 'scripts', 'assert-schema.js');
    const nested = join(root, 'prisma', '.env');
    mkdirSync(dirname(script));
    mkdirSync(dirname(nested));
    // Resolve the package's loader even when the temporary directory is inside another project.
    mkdirSync(join(root, 'node_modules'));
    symlinkSync(
      join(packageDir, 'node_modules', 'dotenv'),
      join(root, 'node_modules', 'dotenv'),
      'junction'
    );
    copyFileSync(guard, script);
    if (rootFile !== undefined) writeFileSync(join(root, '.env'), rootFile);
    if (schemaFile === unreadable) mkdirSync(nested);
    else if (schemaFile !== undefined) writeFileSync(nested, schemaFile);

    const result = spawnSync(process.execPath, [script], {
      cwd: dirname(script),
      encoding: 'utf8',
      env: {
        NODE_ENV: 'test',
        DOTENV_CONFIG_QUIET: 'true',
        ...(inherited === undefined ? {} : { DATABASE_URL: inherited }),
      },
    });
    if (result.error) throw result.error;
    expect(result.signal).toBeNull();
    expect(result.stdout).toBe('');
    expect(result.stderr).not.toContain(root);
    expect(result.stderr).not.toContain(HOST);
    return { status: result.status, error: result.stderr.trim() };
  } finally {
    rmSync(root, { force: true, recursive: true });
  }
}

describe('migration schema check', () => {
  const accepted = { status: 0, error: '' };
  const rejected = { status: 1, error: expect.stringContaining('schema=public') };

  it('uses the package file before the one beside the schema from a different cwd', () => {
    expect(runGuard(`DATABASE_URL=${wrong}`, `DATABASE_URL=${right}`)).toEqual(rejected);
  });

  it('reads the file beside the schema even when the package file is missing', () => {
    expect(runGuard(undefined, `export DATABASE_URL = "${wrong}" # comment`)).toEqual(rejected);
  });

  it('uses the package loader settings when opening the file beside the schema', () => {
    const root = `DATABASE_URL=${right}\nDOTENV_OVERRIDE=true`;
    expect(runGuard(root, `DATABASE_URL=${wrong}`)).toEqual(rejected);
  });

  it('keeps the inherited value ahead of both files, including an explicit empty value', () => {
    const local = `DATABASE_URL=${wrong}`;
    expect(runGuard(local, local, right)).toEqual(accepted);
    expect(runGuard(local, local, '')).toEqual(accepted);
    expect(runGuard(undefined, undefined, wrong)).toEqual(rejected);
  });

  it('checks both files even when the inherited value selects the correct schema', () => {
    expect(runGuard(undefined, unreadable, right)).toEqual({
      status: 1,
      error:
        'Could not read the .env files to check DATABASE_URL (EISDIR).\n' +
        'Refusing to migrate rather than assume the value is correct.',
    });
  });

  it('uses the final assignment in one file and ignores assignment text inside quotes', () => {
    expect(runGuard(`DATABASE_URL=${right}\r\nDATABASE_URL='${wrong}'`)).toEqual(rejected);
    expect(runGuard(`OTHER="first\nDATABASE_URL=${right}\nlast"`, `DATABASE_URL=${wrong}`)).toEqual(
      rejected
    );
  });

  it('honors the first decoded schema key and ignores fragments', () => {
    expect(runGuard(undefined, undefined, url('?%73chema=public&schema=superadmin'))).toEqual(
      rejected
    );
    expect(runGuard(undefined, undefined, url('?schema=%73uperadmin&schema=public'))).toEqual(
      accepted
    );
    expect(runGuard(undefined, undefined, url('#?schema=superadmin'))).toEqual({
      status: 1,
      error: expect.stringContaining('no schema parameter'),
    });
  });
});
