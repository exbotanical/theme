import { type LabState, parseState } from './model'

/** The paths resolve against the page's base URL, so the lab works below a proxy's path prefix. */
async function request(path: string, init?: RequestInit): Promise<Response> {
    const response = await fetch(path, init)
    if (!response.ok) {
        const body: unknown = await response.json().catch(() => null)
        const message = typeof body === 'object' && body !== null && 'error' in body && typeof body.error === 'string' ? body.error : response.statusText
        throw new Error(message)
    }
    return response
}

function post(path: string, body: unknown): Promise<Response> {
    return request(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })
}

async function state(response: Response): Promise<LabState> {
    const body: unknown = await response.json()
    return parseState(body)
}

export async function fetchState(): Promise<LabState> {
    return state(await request('api/state'))
}

/** Renders the preview template with the palette `name` and the unsaved `values`. */
export async function fetchPreview(name: string, values: Record<string, string>): Promise<string> {
    return (await post('api/preview', { name, values })).text()
}

export async function save(name: string, values: Record<string, string>): Promise<LabState> {
    return state(await post('api/save', { name, values }))
}

export async function apply(name: string): Promise<LabState> {
    return state(await post('api/apply', { name }))
}
