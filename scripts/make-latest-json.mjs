// Writes the `latest.json` that the in-app updater downloads from the latest GitHub release.
//
//   node scripts/make-latest-json.mjs --version 2.0.9 --repo Owner/Name --tag v2.0.9 \
//        --asset GP-Discord-Switcher-Setup.exe --sig GP-Discord-Switcher-Setup.exe.sig --out latest.json
//
// The signature (made by `tauri build` with TAURI_SIGNING_PRIVATE_KEY) must belong to exactly the file that
// `--asset` names, otherwise the app refuses the update.
import { readFileSync, writeFileSync } from 'node:fs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, a, i, all) => (a.startsWith('--') ? [...pairs, [a.slice(2), all[i + 1]]] : pairs), []),
);
for (const key of ['version', 'repo', 'tag', 'asset', 'sig', 'out']) {
  if (!args[key]) {
    console.error(`missing --${key}`);
    process.exit(2);
  }
}

const signature = readFileSync(args.sig, 'utf8').trim();
if (!signature) {
  console.error(`signature file ${args.sig} is empty`);
  process.exit(1);
}

const latest = {
  version: args.version.replace(/^v/, ''),
  notes: `GP Discord Switcher ${args.tag}. Details: https://github.com/${args.repo}/releases/tag/${args.tag}`,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature,
      url: `https://github.com/${args.repo}/releases/download/${args.tag}/${args.asset}`,
    },
  },
};

writeFileSync(args.out, JSON.stringify(latest, null, 2) + '\n');
console.log(`wrote ${args.out} for ${latest.version}`);
