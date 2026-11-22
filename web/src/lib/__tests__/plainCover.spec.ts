import { describe, expect, it } from 'vitest'
import { fitFontSize, moved } from '@/lib/plainCover'

describe('plain cover', () => {
  it('uses the biggest size for a short title', () => {
    expect(fitFontSize(px => px * 4)).toBe(64)
  })

  it('shrinks a long title to fit 80% of the cover', () => {
    const px = fitFontSize(px => px * 20)
    expect(px * 20).toBeLessThanOrEqual(480)
    expect((px + 2) * 20).toBeGreaterThan(480)
  })

  it('stops at the smallest size', () => {
    expect(fitFontSize(() => 10_000)).toBe(12)
  })
})

describe('moved', () => {
  it('moves a track up and down', () => {
    expect(moved(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b'])
    expect(moved(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c'])
  })

  it('ignores moves off the ends', () => {
    expect(moved(['a', 'b'], 0, -1)).toEqual(['a', 'b'])
    expect(moved(['a', 'b'], 1, 2)).toEqual(['a', 'b'])
  })
})
