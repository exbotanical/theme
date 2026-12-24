import { defineConfig } from '@playwright/test'

export default defineConfig({
    testDir: 'e2e',
    workers: 1,
    use: { baseURL: 'http://127.0.0.1:18341/' },
    webServer: [
        { command: 'bash e2e/serve.bash', url: 'http://127.0.0.1:18341/', reuseExistingServer: false },
        { command: 'node e2e/proxy.ts', url: 'http://127.0.0.1:18342/theme/', reuseExistingServer: false },
    ],
})
