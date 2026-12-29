import { expect, it } from 'vitest';
// @ts-expect-error plain script without types
import { nextVersion } from '../../scripts/next-version.mjs';

it('chooses the next release version', () => {
  expect(nextVersion('1.0.0', [''])).toBe('1.0.0');
  expect(nextVersion('1.0.0', ['v1.0.0'])).toBe('1.0.1');
  expect(nextVersion('1.0.0', ['v1.0.9', 'v1.0.10', 'v1.0.2'])).toBe('1.0.11');
  expect(nextVersion('1.1.0', ['v1.0.10', 'nightly'])).toBe('1.1.0');
  expect(() => nextVersion('1.0', [])).toThrow();
});
