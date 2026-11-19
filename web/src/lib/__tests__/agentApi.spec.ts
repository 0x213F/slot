import { describe, expect, it } from 'vitest'
import { API_GROUPS, agentPrompt } from '@/lib/agentApi'

describe('agentPrompt', () => {
  const prompt = agentPrompt('http://192.168.4.77')

  it('fills in the base URL and the Basic user', () => {
    expect(prompt).toContain('Base URL: http://192.168.4.77')
    expect(prompt).toContain('curl -s -u slot:PIN http://192.168.4.77/api/tags')
  })

  it('lists every endpoint', () => {
    for (const group of API_GROUPS) {
      for (const e of group.endpoints) expect(prompt).toContain(`${e.method} ${e.path}`)
    }
  })

  it('carries the safety rules', () => {
    expect(prompt).toContain('.sav or .srm')
    expect(prompt).toMatch(/Back up first/)
    expect(prompt).toMatch(/Ask me before any DELETE/)
  })
})
