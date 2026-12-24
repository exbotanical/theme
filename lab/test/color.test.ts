import { describe, expect, it } from 'vitest'

import { hexToOklch, isHex, oklchToHex } from '../src/color'

describe('isHex', () => {
    it.each([
        ['#282a36', true],
        ['#FF79C6', true],
        ['282a36', false],
        ['#12345', false],
        ['#12345g', false],
        [42, false],
    ])('%s is a color: %s', (value, expected) => {
        expect(isHex(value)).toBe(expected)
    })
})

describe('hexToOklch and oklchToHex', () => {
    it.each(['#000000', '#ffffff', '#282a36', '#e6b2cf', '#50fa7b', '#bd93f9'])('round-trips %s', (hex) => {
        expect(oklchToHex(hexToOklch(hex))).toBe(hex)
    })

    it('converts to the published OKLCH of sRGB red', () => {
        const { l, c, h } = hexToOklch('#ff0000')
        expect([l, c, h].map((part) => Number(part.toFixed(3)))).toEqual([0.628, 0.258, 29.234])
    })

    it('clips a color outside sRGB to the gamut', () => {
        expect(oklchToHex({ l: 0.7, c: 0.37, h: 145 })).toMatch(/^#[0-9a-f]{6}$/)
        expect(oklchToHex({ l: 1.2, c: 0, h: 0 })).toBe('#ffffff')
    })
})
