// Prints the version of the next release: the one in package.json if it is newer than the last
// release, otherwise the last release with its patch number raised.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const parse = (v) => /^v?(\d+)\.(\d+)\.(\d+)$/.exec(v)?.slice(1).map(Number);
const compare = (a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2];

export function nextVersion(wanted, tags) {
  const base = parse(wanted);
  if (!base) throw new Error(`package.json has an unusable version: ${wanted}`);
  const last = tags.map(parse).filter(Boolean).sort(compare).at(-1);
  if (!last || compare(base, last) > 0) return base.join('.');
  return [last[0], last[1], last[2] + 1].join('.');
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
  const tags = execFileSync('git', ['tag', '--list', 'v*'], { encoding: 'utf8' }).split(/\s+/);
  console.log(nextVersion(version, tags));
}
