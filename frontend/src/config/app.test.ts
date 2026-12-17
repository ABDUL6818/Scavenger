import { afterEach, describe, expect, it, vi } from 'vitest'

// The shared constants module does not yet export the network map used by config.ts.
vi.mock('../lib/constants', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../lib/constants')>()),
  NETWORKS: { TESTNET: 'TESTNET', MAINNET: 'MAINNET' }
}))

const required = {
  VITE_CONTRACT_ID: 'TEST_CONTRACT',
  VITE_RPC_URL: 'https://rpc.example.org'
}

describe('Validated frontend configuration', () => {
  afterEach(() => {
    vi.unstubAllEnvs()
    vi.resetModules()
  })

  it('applies defaults when optional settings are absent', async () => {
    const { parseEnv } = await import('../config')
    expect(parseEnv(required)).toEqual({
      ...required,
      VITE_NETWORK: 'TESTNET',
      VITE_LOG_LEVEL: 'info'
    })
  })

  it('exposes normalized values through the public config', async () => {
    const settings = {
      ...required,
      VITE_NETWORK: 'MAINNET',
      VITE_API_BASE_URL: 'https://api.example.org',
      VITE_API_TIMEOUT: '4500',
      VITE_OFFLINE_MODE: ' YES ',
      VITE_ANALYTICS: '0',
      VITE_NOTIFICATIONS: 'on',
      VITE_LOG_LEVEL: 'warn',
      VITE_LOG_CONSOLE: 'false'
    }
    for (const [key, value] of Object.entries(settings)) vi.stubEnv(key, value)

    const { config, env } = await import('../config')
    expect(config).toEqual({
      contractId: required.VITE_CONTRACT_ID,
      rpcUrl: required.VITE_RPC_URL,
      network: 'MAINNET',
      apiBaseUrl: settings.VITE_API_BASE_URL,
      apiTimeout: 4500,
      offlineMode: true,
      analytics: false,
      notifications: true,
      logLevel: 'warn',
      logConsole: false
    })
    expect(Object.isFrozen(env)).toBe(true)
    expect(Object.isFrozen(config)).toBe(true)
  })

  it.each([
    ['VITE_CONTRACT_ID', ''],
    ['VITE_NETWORK', 'unknown'],
    ['VITE_RPC_URL', 'invalid'],
    ['VITE_API_BASE_URL', '/relative'],
    ['VITE_API_TIMEOUT', '0'],
    ['VITE_API_TIMEOUT', '1.5'],
    ['VITE_API_TIMEOUT', 'slow'],
    ['VITE_ANALYTICS', 'sometimes'],
    ['VITE_LOG_LEVEL', 'verbose']
  ])('identifies invalid %s settings (%s)', async (key, value) => {
    const { parseEnv } = await import('../config')
    expect(() => parseEnv({ ...required, [key]: value })).toThrow(key)
  })

  it('reports all missing required fields together at startup', async () => {
    vi.stubEnv('VITE_CONTRACT_ID', undefined)
    vi.stubEnv('VITE_RPC_URL', undefined)
    await expect(import('../config')).rejects.toThrow(/VITE_CONTRACT_ID.*VITE_RPC_URL/)
  })
})
