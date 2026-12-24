import { apply, fetchPreview, fetchState, save } from './api'
import { hexToOklch, oklchToHex } from './color'
import { type ColorEntry, type LabState, changes, colorEntries } from './model'

const PREVIEW_DELAY_MS = 120
/** The decimals that the lightness, chroma, and hue labels show. */
const DECIMALS = [2, 3, 0]

function byId<T extends HTMLElement>(id: string, type: new () => T): T {
    const found = document.getElementById(id)
    if (!(found instanceof type)) throw new Error(`the page lacks the element #${id}`)
    return found
}

const tabs = byId('tabs', HTMLElement)
const reference = byId('reference', HTMLSelectElement)
const editors = byId('editors', HTMLElement)
const previews = byId('previews', HTMLElement)
const status = byId('status', HTMLElement)
const saveButton = byId('save', HTMLButtonElement)
const revertButton = byId('revert', HTMLButtonElement)
const applyButton = byId('apply', HTMLButtonElement)

let state: LabState = { selected: '', preview: false, palettes: [] }
let current = ''
/** The palette that the second preview shows. */
let compared = ''
/** The unsaved colors of each palette, by dotted key. */
const drafts = new Map<string, Map<string, string>>()
let previewTimer: ReturnType<typeof setTimeout> | undefined

function draftsOf(name: string): Map<string, string> {
    let palette = drafts.get(name)
    if (!palette) {
        palette = new Map()
        drafts.set(name, palette)
    }
    return palette
}

function entriesOf(name: string): ColorEntry[] {
    const palette = state.palettes.find((candidate) => candidate.name === name)
    return palette ? colorEntries(palette.values) : []
}

function report(message: string, failed = false): void {
    status.textContent = message
    status.classList.toggle('failed', failed)
}

function make<K extends keyof HTMLElementTagNameMap>(tag: K, className = '', text = ''): HTMLElementTagNameMap[K] {
    const made = document.createElement(tag)
    made.className = className
    made.textContent = text
    return made
}

function slider(label: string, max: number, step: number): { box: HTMLLabelElement; input: HTMLInputElement; value: HTMLElement } {
    const box = make('label')
    const input = make('input')
    input.type = 'range'
    input.min = '0'
    input.max = String(max)
    input.step = String(step)
    const value = make('i')
    box.append(make('b', '', label), value, input)
    return { box, input, value }
}

/** One editor row: a color box, the key, its hex, and lightness, chroma, and hue sliders. */
function row(entry: ColorEntry, own: boolean): HTMLElement {
    const box = make('div', own ? 'row' : 'row inherited')
    box.dataset.key = entry.key
    const picker = make('input')
    picker.type = 'color'
    picker.setAttribute('aria-label', entry.key)
    const hex = make('span', 'hex')
    const sliders = [slider('L', 1, 0.005), slider('C', 0.37, 0.002), slider('h', 360, 1)]
    const group = make('span', 'sliders')
    group.append(...sliders.map((part) => part.box))
    box.append(picker, make('span', 'name', entry.key), hex, group)

    // The control being used keeps its own value, so a dragged slider or an open picker stays live.
    const sync = (source: 'picker' | 'sliders' | 'all'): void => {
        const value = draftsOf(current).get(entry.key) ?? entry.value
        const { l, c, h } = hexToOklch(value)
        if (source !== 'picker') picker.value = value
        if (source !== 'sliders') {
            const parts = [l, c, h]
            sliders.forEach((part, index) => {
                part.input.value = String(parts[index] ?? 0)
            })
        }
        sliders.forEach((part, index) => {
            part.value.textContent = Number(part.input.value).toFixed(DECIMALS[index] ?? 0)
        })
        hex.textContent = value
        box.classList.toggle('changed', value !== entry.value)
    }
    const edit = (value: string, source: 'picker' | 'sliders'): void => {
        draftsOf(current).set(entry.key, value)
        sync(source)
        changed()
    }
    picker.addEventListener('input', () => edit(picker.value, 'picker'))
    for (const part of sliders) {
        part.input.addEventListener('input', () => {
            const [l, c, h] = sliders.map((each) => Number(each.input.value))
            edit(oklchToHex({ l: l ?? 0, c: c ?? 0, h: h ?? 0 }), 'sliders')
        })
    }
    sync('all')
    return box
}

function renderEditors(): void {
    const palette = state.palettes.find((candidate) => candidate.name === current)
    editors.replaceChildren()
    if (!palette) return
    let table: string | undefined
    for (const entry of colorEntries(palette.values)) {
        if (entry.table !== table) {
            table = entry.table
            editors.append(make('h2', '', table || 'top level'))
        }
        editors.append(row(entry, palette.own.includes(entry.key)))
    }
}

function renderTabs(): void {
    tabs.replaceChildren(
        ...state.palettes.map(({ name }) => {
            const button = make('button', name === current ? 'active' : '', name === state.selected ? `${name} (selected)` : name)
            button.type = 'button'
            button.addEventListener('click', () => {
                current = name
                render()
            })
            return button
        }),
    )
    reference.replaceChildren(...state.palettes.map(({ name }) => new Option(name, name, false, name === compared)))
}

function swatches(name: string, values: Record<string, string>): HTMLElement {
    const grid = make('div', 'swatches')
    for (const entry of entriesOf(name)) {
        const swatch = make('span', 'swatch', entry.key)
        swatch.style.background = values[entry.key] ?? entry.value
        swatch.title = entry.key
        grid.append(swatch)
    }
    return grid
}

async function previewOf(name: string, values: Record<string, string>): Promise<HTMLElement> {
    const figure = make('figure')
    figure.append(make('figcaption', '', name === current ? `${name}, editing` : name))
    if (state.preview) {
        const frame = make('iframe')
        frame.title = `preview of ${name}`
        frame.srcdoc = await fetchPreview(name, values)
        figure.append(frame)
    } else {
        figure.append(swatches(name, values))
    }
    return figure
}

async function renderPreviews(): Promise<void> {
    try {
        const edited = changes(entriesOf(current), draftsOf(current))
        previews.replaceChildren(await previewOf(current, edited), await previewOf(compared || current, {}))
    } catch (error) {
        report(error instanceof Error ? error.message : String(error), true)
    }
}

/** Updates the buttons and schedules a preview once the edits pause. */
function changed(): void {
    const count = Object.keys(changes(entriesOf(current), draftsOf(current))).length
    saveButton.disabled = count === 0
    revertButton.disabled = count === 0
    applyButton.disabled = count > 0
    applyButton.title = count > 0 ? 'Save the changes before applying the palette' : ''
    clearTimeout(previewTimer)
    previewTimer = setTimeout(() => void renderPreviews(), PREVIEW_DELAY_MS)
}

function render(): void {
    renderTabs()
    renderEditors()
    changed()
}

async function act(work: () => Promise<LabState>, done: string): Promise<void> {
    try {
        report('working')
        state = await work()
        drafts.delete(current)
        render()
        report(done)
    } catch (error) {
        report(error instanceof Error ? error.message : String(error), true)
    }
}

saveButton.addEventListener('click', () => void act(() => save(current, changes(entriesOf(current), draftsOf(current))), `saved ${current}`))
applyButton.addEventListener('click', () => void act(() => apply(current), `applied ${current}`))
revertButton.addEventListener('click', () => {
    drafts.delete(current)
    render()
    report(`reverted ${current}`)
})
reference.addEventListener('change', () => {
    compared = reference.value
    void renderPreviews()
})

async function start(): Promise<void> {
    try {
        state = await fetchState()
        current = state.selected
        compared = state.palettes.find(({ name }) => name !== current)?.name ?? current
        render()
        report('')
    } catch (error) {
        report(error instanceof Error ? error.message : String(error), true)
    }
}

void start()
