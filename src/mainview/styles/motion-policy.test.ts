import { describe, expect, it } from 'vitest';

const reducedMotionQuery = ['prefers', 'reduced-motion'].join('-');
const mainviewSources = import.meta.glob('../**/*.{css,ts,vue}', {
  eager: true,
  import: 'default',
  query: '?raw',
}) as Record<string, string>;

describe('mainview motion policy', () => {
  it('keeps product animations independent from the Windows motion preference', () => {
    const offenders = Object.entries(mainviewSources)
      .filter(([file]) => !file.endsWith('/utils/runtime-diagnostics.ts'))
      .filter(([, source]) => source.includes(reducedMotionQuery))
      .map(([file]) => file);

    expect(offenders).toEqual([]);
  });
});
