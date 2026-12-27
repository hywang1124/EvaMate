import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defaultSettings, useDesktop } from '../core/desktop'
import Surface from './Surface'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn().mockResolvedValue(undefined) }))
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
  emitTo: vi.fn(),
}))

const menu = { generation: 3, page: 'menu' as const, snapshot: null, settings: defaultSettings, sleeping: false }
beforeEach(() => {
  vi.clearAllMocks()
  vi.useFakeTimers()
  useDesktop.setState({ view: menu, error: '', busy: false, refresh: vi.fn().mockResolvedValue(undefined) })
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

describe('desktop focus transitions', () => {
  it('reclaims a closed panel after one minute and cancels on reuse', () => {
    useDesktop.setState({ view: { ...menu, page: null } })
    render(<Surface />)
    vi.advanceTimersByTime(59_999)
    expect(invoke).not.toHaveBeenCalledWith('release_panel', expect.anything())
    act(() => useDesktop.setState({ view: { ...menu, generation: 4 } }))
    vi.advanceTimersByTime(60_000)
    expect(invoke).not.toHaveBeenCalledWith('release_panel', expect.anything())
    act(() => useDesktop.setState({ view: { ...menu, page: null, generation: 5 } }))
    vi.advanceTimersByTime(60_000)
    expect(invoke).toHaveBeenCalledWith('release_panel', { generation: 5 })
  })

  it('keeps a menu during a transient focus change and lets the action through', () => {
    const focus = vi.spyOn(document, 'hasFocus').mockReturnValue(false)
    render(<Surface />)
    fireEvent.blur(window)
    expect(invoke).not.toHaveBeenCalledWith('navigate', expect.objectContaining({ intent: 'close' }))
    focus.mockReturnValue(true)
    vi.advanceTimersByTime(200)
    fireEvent.click(screen.getByRole('button', { name: '待复习' }))
    expect(invoke).toHaveBeenCalledWith('navigate', { intent: 'review', generation: 3 })
    expect(invoke).not.toHaveBeenCalledWith('navigate', expect.objectContaining({ intent: 'close' }))
  })

  it('dismisses on genuine blur without closing a newer view', () => {
    vi.spyOn(document, 'hasFocus').mockReturnValue(false)
    render(<Surface />)
    fireEvent.blur(window)
    vi.advanceTimersByTime(200)
    expect(invoke).toHaveBeenCalledWith('navigate', { intent: 'close', generation: 3 })
    vi.clearAllMocks()
    fireEvent.blur(window)
    act(() => useDesktop.setState({ view: { ...menu, generation: 4 } }))
    vi.advanceTimersByTime(200)
    expect(invoke).not.toHaveBeenCalledWith('navigate', expect.objectContaining({ intent: 'close' }))
  })

  it('saves size and theme in place and toggles each preference independently', async () => {
    const view = { ...menu, page: 'settings' as const }
    useDesktop.setState({ view })
    render(<Surface />)
    const save = async (control: HTMLElement, patch: Partial<typeof defaultSettings>) => {
      const settings = { ...useDesktop.getState().view?.settings, ...patch }
      vi.mocked(invoke).mockResolvedValueOnce({ ...view, settings })
      await act(async () => { fireEvent.click(control) })
      expect(invoke).toHaveBeenLastCalledWith('save_settings', { settings, generation: 3 })
    }
    const night = screen.getByRole('button', { name: '静谧夜间' })
    await save(night, { theme: 'night' })
    expect(night.getAttribute('aria-pressed')).toBe('true')
    const large = screen.getByRole('button', { name: /大型/ })
    await save(large, { size: 280 })
    expect(large.getAttribute('aria-pressed')).toBe('true')
    await save(screen.getByRole('switch', { name: '待机动画' }), { idleAnimation: false })
    await save(screen.getByRole('switch', { name: '减少动效' }), { reducedMotion: true })
    await save(screen.getByRole('switch', { name: '自动睡眠' }), { autoSleep: false })
    await save(screen.getByRole('switch', { name: '陪伴台词' }), { companionLines: false })
    expect(screen.getByRole('switch', { name: '减少动效' }).getAttribute('aria-checked')).toBe('true')
    expect(screen.getByRole('switch', { name: '自动睡眠' }).getAttribute('aria-checked')).toBe('false')
    await save(screen.getByText('恢复默认外观设置'), { ...defaultSettings, autoSleep: false, companionLines: false })
    expect(screen.getByText('作战终端').getAttribute('aria-pressed')).toBe('true')
    expect(screen.getByRole('switch', { name: '自动睡眠' }).getAttribute('aria-checked')).toBe('false')
    fireEvent.click(screen.getByText('恢复默认位置'))
    expect(invoke).toHaveBeenLastCalledWith('navigate', { intent: 'resetPosition', generation: 3 })
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(invoke).toHaveBeenLastCalledWith('navigate', { intent: 'close', generation: 3 })
    expect(vi.mocked(invoke).mock.calls.filter(([command]) => command === 'present')).toHaveLength(1)
  })
})
