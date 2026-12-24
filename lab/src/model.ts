import { isHex } from './color'

/** A palette as the server resolves it, with the dotted keys that its own file sets. */
export interface Palette {
    readonly name: string
    readonly own: readonly string[]
    readonly values: Readonly<Record<string, unknown>>
}

export interface LabState {
    readonly selected: string
    readonly preview: boolean
    readonly palettes: readonly Palette[]
}

/** A color of a palette: its dotted key, its table, and its value. */
export interface ColorEntry {
    readonly key: string
    readonly table: string
    readonly value: string
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isStringArray(value: unknown): value is string[] {
    return Array.isArray(value) && value.every((item) => typeof item === 'string')
}

function parsePalette(value: unknown): Palette {
    if (!isRecord(value) || typeof value.name !== 'string' || !isStringArray(value.own) || !isRecord(value.values)) {
        throw new Error('a palette of the lab state is malformed')
    }
    return { name: value.name, own: value.own, values: value.values }
}

/** Checks the JSON of `GET api/state`, which the page trusts only after this check. */
export function parseState(value: unknown): LabState {
    if (!isRecord(value) || typeof value.selected !== 'string' || typeof value.preview !== 'boolean' || !Array.isArray(value.palettes)) {
        throw new Error('the lab state is malformed')
    }
    return { selected: value.selected, preview: value.preview, palettes: value.palettes.map(parsePalette) }
}

/** Lists every `#rrggbb` value of `values` at any depth, in the palette's key order. */
export function colorEntries(values: Readonly<Record<string, unknown>>, prefix = ''): ColorEntry[] {
    return Object.entries(values).flatMap(([key, value]) => {
        const path = prefix ? `${prefix}.${key}` : key
        if (isRecord(value)) return colorEntries(value, path)
        if (!isHex(value)) return []
        return [{ key: path, table: prefix, value: value.toLowerCase() }]
    })
}

/** The entries of `drafts` that differ from the palette's current colors. */
export function changes(entries: readonly ColorEntry[], drafts: ReadonlyMap<string, string>): Record<string, string> {
    const changed: Record<string, string> = {}
    for (const entry of entries) {
        const draft = drafts.get(entry.key)
        if (draft !== undefined && draft !== entry.value) changed[entry.key] = draft
    }
    return changed
}
