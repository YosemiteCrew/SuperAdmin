const load = process.getBuiltinModule('node:module').createRequire(`${process.cwd()}/package.json`);
const native: typeof import('../../../native/index') = load('./native/index.node');

export const { parseConsentSubmission, auditCsv, usersCsv, escapeCsvField, rowsToCsv } = native;
