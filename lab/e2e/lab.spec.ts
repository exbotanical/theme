import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

import { type Page, expect, test } from '@playwright/test'

const fixture = (name: string): string => fileURLToPath(new URL(`.fixture/${name}`, import.meta.url))
const SOFT = "extends = 'base'\n\n[colors]\n  bg = '#424050'\n"

const preview = (page: Page, index: number) => page.locator('#previews iframe').nth(index).contentFrame().locator('#sample')

test.beforeEach(() => {
    writeFileSync(fixture('palettes/soft.toml'), SOFT)
    rmSync(fixture('selected'), { force: true })
})

test('lists each palette and previews the selected one beside another', async ({ page }) => {
    await page.goto('/')
    await expect(page.getByRole('button', { name: 'base (selected)' })).toHaveClass('active')
    await expect(page.locator('.row')).toHaveCount(2)
    await expect(preview(page, 0)).toHaveText('base #282a36')
    await expect(preview(page, 1)).toHaveText('soft #424050')
})

test('marks inherited colors and previews an edit before it is saved', async ({ page }) => {
    await page.goto('/')
    await page.getByRole('button', { name: 'soft' }).click()
    await expect(page.locator('.row.inherited')).toHaveCount(1)
    await page.getByLabel('colors.bg').fill('#e6b2cf')
    await expect(page.locator('.row.changed')).toHaveCount(1)
    await expect(preview(page, 0)).toHaveText('soft #e6b2cf')
    await expect(page.getByRole('button', { name: 'Apply' })).toBeDisabled()
    expect(readFileSync(fixture('palettes/soft.toml'), 'utf8')).toBe(SOFT)
})

test('saves an edit into the palette file and reverts an unsaved one', async ({ page }) => {
    await page.goto('/')
    await page.getByRole('button', { name: 'soft' }).click()
    await page.getByLabel('colors.bg').fill('#e6b2cf')
    await page.getByRole('button', { name: 'Save' }).click()
    await expect(page.locator('#status')).toHaveText('saved soft')
    expect(readFileSync(fixture('palettes/soft.toml'), 'utf8')).toBe("extends = 'base'\n\n[colors]\n  bg = '#e6b2cf'\n")

    await page.getByLabel('colors.fg').fill('#000000')
    await page.getByRole('button', { name: 'Revert' }).click()
    await expect(page.locator('.row.changed')).toHaveCount(0)
})

test('applies a palette', async ({ page }) => {
    await page.goto('/')
    await page.getByRole('button', { name: 'soft' }).click()
    await page.getByRole('button', { name: 'Apply' }).click()
    await expect(page.getByRole('button', { name: 'soft (selected)' })).toBeVisible()
    expect(readFileSync(fixture('selected'), 'utf8')).toBe('soft\n')
    expect(readFileSync(fixture('out/colors'), 'utf8')).toBe('soft #424050\n')
})

test('works below a path prefix', async ({ page }) => {
    await page.goto('http://127.0.0.1:18342/theme/')
    await expect(page.locator('.row')).toHaveCount(2)
    await page.getByLabel('colors.bg').fill('#123456')
    await expect(preview(page, 0)).toHaveText('base #123456')
})
