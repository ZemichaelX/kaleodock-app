// src-tauri/nsis/installer.nsi is a fork of the NSIS template inside the Tauri
// CLI. This fails when the CLI ships a different template, so an upgrade can't
// quietly keep an old installer: compare the new template with ours, carry its
// changes over, then put its hash below.
//
// Run: node scripts/check-nsis-template.mjs
// With KALEO_UPSTREAM_OUT=<file> it also writes the CLI's template there.
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

// tauri-bundler 2.11.0, inside @tauri-apps/cli 2.13.0.
const UPSTREAM_SHA256 = 'c9de2fe1eb581c8a0b23efb1d9eae010a1b8f5b559db19c93de1abd802b6a551';
const START = 'Target {{installer_target}}';
const LAST_FUNCTION = 'Function un.SkipIfPassive';
const END = 'FunctionEnd\n';

// The CLI's native binary for this machine sits next to @tauri-apps/cli.
const require = createRequire(import.meta.url);
const cli = createRequire(require.resolve('@tauri-apps/cli/package.json'));
const { optionalDependencies } = cli('./package.json');
const binary = Object.keys(optionalDependencies)
  .map((name) => {
    try {
      const dir = dirname(cli.resolve(`${name}/package.json`));
      return join(dir, cli(`${name}/package.json`).main);
    } catch {
      return null;
    }
  })
  .find((path) => path !== null);
if (!binary) throw new Error('No Tauri CLI binary is installed. Run pnpm install.');

const bytes = await readFile(binary);
const start = bytes.indexOf(START);
const last = bytes.indexOf(LAST_FUNCTION, start);
const end = bytes.indexOf(END, last);
if (start < 0 || last < 0 || end < 0) {
  throw new Error(`The NSIS template was not found in ${binary}. Has the Tauri CLI changed how it ships it?`);
}
const template = bytes.subarray(start, end + END.length);
const hash = createHash('sha256').update(template).digest('hex');

if (process.env.KALEO_UPSTREAM_OUT) await writeFile(process.env.KALEO_UPSTREAM_OUT, template);
if (hash !== UPSTREAM_SHA256) {
  console.error(
    [
      'The Tauri CLI ships a new NSIS template.',
      'Write it out with KALEO_UPSTREAM_OUT=<file>, compare it with src-tauri/nsis/installer.nsi,',
      `carry the changes over, then set UPSTREAM_SHA256 in this script to ${hash}.`,
    ].join('\n'),
  );
  process.exit(1);
}
console.log('NSIS template: our fork matches the template in the installed Tauri CLI.');
