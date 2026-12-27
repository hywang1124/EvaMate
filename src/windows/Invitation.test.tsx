import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { applyAppearance, defaultSettings } from '../core/desktop'
import Invitation from './Invitation'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const mock = vi.mocked(invoke)
const button = (name: string) => screen.getByRole('button', { name })
const escape = () => fireEvent.keyDown(window, { key: 'Escape' })

async function open() {
  mock.mockResolvedValueOnce({ ...defaultSettings, theme: 'night', reducedMotion: true })
  await act(async () => { render(<Invitation />) })
}

beforeEach(() => {
  mock.mockReset().mockResolvedValue(undefined)
})

afterEach(() => {
  cleanup()
  applyAppearance(defaultSettings)
})

describe('弱提醒邀请', () => {
  it('挂载时应用外观，不主动聚焦、不自动开始，卸载后移除键盘监听', async () => {
    const focus = document.activeElement
    await open()
    expect(document.documentElement.dataset.theme).toBe('night')
    expect(document.documentElement.dataset.reduced).toBe('true')
    expect(document.activeElement).toBe(focus)
    expect(screen.getByText('一問だけ、やってみませんか。')).toBeTruthy()
    fireEvent.keyDown(window, { key: 'Enter' })
    fireEvent.keyDown(window, { key: 'Escape', isComposing: true })
    cleanup()
    escape()
    expect(mock.mock.calls).toEqual([['invitation']])
  })

  it.each([
    ['开始学习', 'start'],
    ['稍后', 'later'],
    ['忽略', 'ignore'],
    ['Esc', 'ignore'],
  ])('%s 只响应一次，等待处理期间禁止其余操作', async (name, action) => {
    await open()
    let finish!: () => void
    mock.mockReturnValueOnce(new Promise<void>(resolve => { finish = resolve }))
    if (name === 'Esc') escape()
    else fireEvent.click(button(name))
    expect(mock).toHaveBeenLastCalledWith('respond', { action })
    for (const control of screen.getAllByRole('button')) {
      expect(control.hasAttribute('disabled')).toBe(true)
      fireEvent.click(control)
    }
    escape()
    await act(async () => finish())
    expect(mock.mock.calls).toEqual([['invitation'], ['respond', { action }]])
  })

  it('保存失败显示原因并恢复按钮，用户可以手动重试同一选择', async () => {
    await open()
    mock.mockRejectedValueOnce('暂时无法保存提醒')
    await act(async () => { fireEvent.click(button('稍后')) })
    expect(screen.getByRole('alert').textContent).toContain('暂时无法保存提醒')
    for (const control of screen.getAllByRole('button')) {
      expect(control.hasAttribute('disabled')).toBe(false)
    }
    await act(async () => { fireEvent.click(button('稍后')) })
    expect(mock.mock.calls).toEqual([
      ['invitation'], ['respond', { action: 'later' }], ['respond', { action: 'later' }],
    ])
  })
})
