import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { emitTo } from '@tauri-apps/api/event'
import { applyAppearance, defaultSettings, saveSettings, useDesktop } from './desktop'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ emitTo: vi.fn().mockResolvedValue(undefined) }))

const question = { generation: 1, page: 'quiz', snapshot: { session: { sessionId: 'one', answer: null } } }
const result = {
  ...question,
  snapshot: { session: { sessionId: 'one', answer: { correct: true } } },
}
const submit = { type: 'submit', sessionId: 'one', optionId: 'gt' } as const
const state = useDesktop.getState

beforeEach(async () => {
  vi.clearAllMocks()
  useDesktop.setState({ view: null, error: '', busy: false })
  vi.mocked(invoke).mockResolvedValueOnce(question)
  await state().refresh()
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

describe('local view synchronization', () => {
  it('switches both theme and motion tokens and restores defaults', () => {
    const root = document.documentElement
    applyAppearance({ ...defaultSettings, theme: 'night', reducedMotion: true })
    expect(root.dataset.theme).toBe('night')
    expect(root.dataset.reduced).toBe('true')
    applyAppearance(defaultSettings)
    expect(root.dataset.theme).toBe('terminal')
    expect(root.dataset.reduced).toBe('false')
  })

  it('persists a settings change only once and discards a reply after close', async () => {
    const settings = { ...defaultSettings, size: 280 as const }
    const view = { settings: defaultSettings, generation: 2, page: 'settings' as const, snapshot: null, sleeping: false }
    useDesktop.setState({ view })
    let reply: (value: unknown) => void = () => {}
    vi.mocked(invoke).mockReturnValueOnce(new Promise(resolve => { reply = resolve }))
      .mockResolvedValueOnce({ ...view, generation: 3, page: null, settings })
    const pending = saveSettings(settings)
    await saveSettings(settings)
    expect(invoke).toHaveBeenCalledTimes(2)
    expect(invoke).toHaveBeenLastCalledWith('save_settings', { settings, generation: 2 })
    await state().refresh()
    reply({ ...view, settings })
    await pending
    expect(state().view?.page).toBeNull()
    expect(state().view?.settings.size).toBe(280)
    expect(state().busy).toBe(false)
  })

  it('does not apply a rejected setting and lets the user retry', async () => {
    const view = { settings: defaultSettings, generation: 2, page: 'settings' as const, snapshot: null, sleeping: false }
    const next = { ...defaultSettings, theme: 'night' as const }
    useDesktop.setState({ view })
    vi.mocked(invoke).mockRejectedValueOnce(new Error('write failed'))
      .mockResolvedValueOnce({ ...view, settings: next })
    await saveSettings(next)
    expect(state().view?.settings).toEqual(defaultSettings)
    expect(state().error).toContain('write failed')
    await saveSettings(next)
    expect(state().view?.settings).toEqual(next)
    expect(state().error).toBe('')
  })

  it('allows only one pending IPC and paints the answer before pet feedback', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(result)
    await Promise.all([state().act(submit), state().act(submit)])
    expect(invoke).toHaveBeenCalledTimes(2)
    expect(invoke).toHaveBeenLastCalledWith('act', { action: submit, generation: 1 })
    expect(state().view?.snapshot?.session?.answer?.correct).toBe(true)
    expect(emitTo).not.toHaveBeenCalled()
    vi.advanceTimersByTime(350)
    expect(emitTo).toHaveBeenCalledWith('pet', 'answer-feedback', { sessionId: 'one', correct: true })
  })

  it('does not reopen a closed panel after a delayed submit', async () => {
    let reply: (value: unknown) => void = () => {}
    vi.mocked(invoke).mockReturnValueOnce(new Promise(resolve => { reply = resolve }))
      .mockResolvedValueOnce({ generation: 2, page: null, snapshot: null })
    const pending = state().act(submit)
    await state().refresh()
    reply(result)
    await pending
    vi.runAllTimers()
    expect(state().view?.page).toBeNull()
    expect(state().busy).toBe(false)
    expect(emitTo).not.toHaveBeenCalled()
  })

  it('rejects a delayed read from before the answer even within one generation', async () => {
    let reply: (value: unknown) => void = () => {}
    vi.mocked(invoke).mockReturnValueOnce(new Promise(resolve => { reply = resolve }))
      .mockResolvedValueOnce(result)
    const earlier = state().refresh()
    await state().act(submit)
    reply(question)
    await earlier
    expect(state().view?.snapshot?.session?.answer?.correct).toBe(true)
  })

  it('ignores earlier snapshots and allows retry after a failed write', async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ generation: 0, page: 'menu' })
      .mockRejectedValueOnce(new Error('storage busy'))
      .mockResolvedValueOnce(result)
    await state().refresh()
    expect(state().view?.page).toBe('quiz')
    await state().act(submit)
    expect(state().error).toContain('storage busy')
    expect(state().busy).toBe(false)
    await state().act(submit)
    expect(state().error).toBe('')
    expect(state().view?.snapshot?.session?.answer?.correct).toBe(true)
  })
})
