/** A color in OKLCH: lightness 0–1, chroma, and hue in degrees 0–360. */
export interface Oklch {
    readonly l: number
    readonly c: number
    readonly h: number
}

const HEX = /^#[0-9a-f]{6}$/i

/** Whether `value` is a color of the form `#rrggbb`. */
export function isHex(value: unknown): value is string {
    return typeof value === 'string' && HEX.test(value)
}

const toLinear = (channel: number): number => {
    const value = channel / 255
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
}

const toGamma = (value: number): number => {
    if (value <= 0) return 0
    if (value >= 1) return 1
    return value <= 0.0031308 ? 12.92 * value : 1.055 * value ** (1 / 2.4) - 0.055
}

/** Converts `#rrggbb` to OKLCH with Björn Ottosson's OKLab matrices. */
export function hexToOklch(hex: string): Oklch {
    const n = Number.parseInt(hex.slice(1), 16)
    const r = toLinear((n >> 16) & 255)
    const g = toLinear((n >> 8) & 255)
    const b = toLinear(n & 255)
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    const lightness = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s
    const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s
    const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s
    return { l: lightness, c: Math.hypot(a, bb), h: ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360 }
}

/** Converts OKLCH to `#rrggbb`, clipping each channel to the sRGB range. */
export function oklchToHex({ l, c, h }: Oklch): string {
    const a = c * Math.cos((h * Math.PI) / 180)
    const b = c * Math.sin((h * Math.PI) / 180)
    const lc = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3
    const mc = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3
    const sc = (l - 0.0894841775 * a - 1.291485548 * b) ** 3
    const rgb = [
        4.0767416621 * lc - 3.3077115913 * mc + 0.2309699292 * sc,
        -1.2684380046 * lc + 2.6097574011 * mc - 0.3413193965 * sc,
        -0.0041960863 * lc - 0.7034186147 * mc + 1.707614701 * sc,
    ]
    return `#${rgb.map((value) => Math.round(toGamma(value) * 255).toString(16).padStart(2, '0')).join('')}`
}
