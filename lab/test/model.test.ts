import { describe, expect, it } from 'vitest'

import { changes, colorEntries, parseState } from '../src/model'

describe('colorEntries', () => {
    it('lists the colors at every depth in key order and skips other values', () => {
        const values = { default: true, colors: { bg: '#282A36', name: 'dark', deep: { fg: '#f8f8f2' } }, top: '#000000', count: 3 }
        expect(colorEntries(values)).toEqual([
            { key: 'colors.bg', table: 'colors', value: '#282a36' },
            { key: 'colors.deep.fg', table: 'colors.deep', value: '#f8f8f2' },
            { key: 'top', table: '', value: '#000000' },
        ])
    })
})

describe('changes', () => {
    it('keeps only the drafts that differ from the current colors', () => {
        const entries = colorEntries({ colors: { a: '#000000', b: '#111111' } })
        const drafts = new Map([
            ['colors.a', '#000000'],
            ['colors.b', '#222222'],
            ['colors.gone', '#333333'],
        ])
        expect(changes(entries, drafts)).toEqual({ 'colors.b': '#222222' })
    })
})

describe('parseState', () => {
    it('accepts the state that the server sends', () => {
        const state = { selected: 'a', preview: true, palettes: [{ name: 'a', own: ['colors.bg'], values: { colors: { bg: '#000000' } } }] }
        expect(parseState(state)).toEqual(state)
    })

    it.each([
        null,
        [],
        { selected: 'a', preview: true },
        { selected: 1, preview: true, palettes: [] },
        { selected: 'a', preview: 'yes', palettes: [] },
        { selected: 'a', preview: true, palettes: [{ name: 'a', own: [1], values: {} }] },
        { selected: 'a', preview: true, palettes: [{ name: 'a', own: [], values: [] }] },
    ])('rejects %j', (value) => {
        expect(() => parseState(value)).toThrow(Error)
    })
})
