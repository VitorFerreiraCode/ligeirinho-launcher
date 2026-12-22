import { describe, expect, it } from 'vitest'
import { ehNatal } from './temporada'

describe('Natal', () => {
  it('vai de 1º/12 a 06/01, todo ano', () => {
    expect(ehNatal(new Date(2026, 10, 30, 23, 59))).toBe(false)
    expect(ehNatal(new Date(2026, 11, 1))).toBe(true)
    expect(ehNatal(new Date(2027, 0, 6, 23, 59))).toBe(true)
    expect(ehNatal(new Date(2027, 0, 7))).toBe(false)
    expect(ehNatal(new Date(2030, 11, 25))).toBe(true)
    expect(ehNatal(new Date(2030, 6, 1))).toBe(false)
  })
})
