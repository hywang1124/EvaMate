import { invoke } from '@tauri-apps/api/core'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defaultSettings } from '../core/desktop'
import { AUTO_SLEEP_MINUTES } from '../core/petState'
import type { PetStatus } from '../types/study'
import Pet from './Pet'

const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
vi.mock('framer-motion', () => ({ useReducedMotion: () => false }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (name: string, fn: (event: { payload: unknown }) => void) => {
    listeners.set(name, fn)
    return () => listeners.delete(name)
  },
  emitTo: vi.fn(),
}))

const status: PetStatus = { settings: defaultSettings, sleeping: false, visible: true, studying: false }
const character = {
  image: 'idle.png',
  manifest: {
    name: 'Orbit',
    lines: { ja: { petting: 'お疲れさま。' } },
    interaction: { headBottom: 0.34, faceY: 0.3, torsoY: 0.64, speechY: 0.2 },
  },
}
const pointer = { pointerId: 1, button: 0, clientX: 40, clientY: 60, isPrimary: true }
const delay = AUTO_SLEEP_MINUTES * 60_000

function update(changes: Partial<PetStatus>) {
  act(() => listeners.get('pet-status')?.({ payload: { ...status, ...changes } }))
}

async function mountPet() {
  await act(async () => { render(<Pet />) })
  const pet = screen.getByRole('img', { name: 'Orbit' }).parentElement!
  pet.setPointerCapture = vi.fn()
  return pet
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.mocked(invoke).mockReset().mockImplementation(async command => {
    if (command === 'character') return character
    if (command === 'pet_status') return status
  })
})
afterEach(async () => {
  await act(async () => { cleanup() })
  vi.useRealTimers()
  expect(listeners.size).toBe(0)
})

describe('桌宠窗口', () => {
  it('抖动后轻触与真正的拖动只触发各自的交互，取消不会生成第二次触碰', async () => {
    const pet = await mountPet()
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 42 })
    fireEvent.pointerUp(pet, { ...pointer, clientX: 42 })
    expect(screen.getByText('お疲れさま。')).toBeTruthy()
    expect(invoke).not.toHaveBeenCalledWith('drag_window', expect.anything())
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 50 })
    expect(invoke).toHaveBeenCalledWith('drag_window', { x: 40, y: 60 })
    expect(pet.dataset.phase).toBe('dragging')
    fireEvent.pointerCancel(pet, pointer)
    fireEvent.pointerUp(pet, pointer)
    expect(invoke).toHaveBeenCalledWith('finish_drag')
    expect(pet.dataset.phase).toBe('idle')
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('睡眠中拖动不唤醒，点击只唤醒，动作结束后恢复待机', async () => {
    const pet = await mountPet()
    update({ sleeping: true })
    expect(pet.querySelector('.pet-breath')).toBeNull()
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 80 })
    fireEvent.pointerUp(pet, pointer)
    expect(pet.dataset.phase).toBe('sleeping')
    expect(invoke).not.toHaveBeenCalledWith('navigate', { intent: 'wake' })
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerUp(pet, pointer)
    expect(invoke).toHaveBeenCalledWith('navigate', { intent: 'wake' })
    update({ sleeping: false })
    expect(pet.dataset.phase).toBe('waking')
    act(() => vi.advanceTimersByTime(1000))
    expect(pet.dataset.phase).toBe('idle')
    expect(pet.querySelector('.pet-breath')).toBeTruthy()
  })

  it('移动 IPC 未返回时松手仍发送抓取点，最后位置由后端一次结算', async () => {
    const pet = await mountPet()
    let finish = () => {}
    const pending = new Promise<void>(resolve => { finish = resolve })
    vi.mocked(invoke).mockReturnValueOnce(pending)
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 48 })
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 110 })
    fireEvent.pointerUp(pet, { ...pointer, clientX: 127 })
    fireEvent.lostPointerCapture(pet, pointer)
    const drags = vi.mocked(invoke).mock.calls.filter(([name]) => name.includes('drag'))
    expect(drags).toEqual([
      ['drag_window', { x: 40, y: 60 }],
      ['finish_drag', { x: 40, y: 60 }],
    ])
    expect(pet.dataset.phase).toBe('idle')
    finish()
    await pending
  })

  it('快速松手没有中间移动事件也不会错判成摸头，隐藏中断拖动不继续跟随指针', async () => {
    const pet = await mountPet()
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerUp(pet, { ...pointer, clientX: 58 })
    expect(invoke).toHaveBeenCalledWith('finish_drag', { x: 40, y: 60 })
    expect(screen.queryByRole('status')).toBeNull()
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerMove(pet, { ...pointer, buttons: 1, clientX: 50 })
    update({ visible: false })
    expect(invoke).toHaveBeenLastCalledWith('finish_drag')
    update({})
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerUp(pet, pointer)
    expect(pet.dataset.phase).toBe('petting')
  })

  it('学习、隐藏及明确关闭时不启动睡眠倒计时，移入角色重置计时', async () => {
    const pet = await mountPet()
    for (const inactive of [{ studying: true }, { visible: false },
      { settings: { ...defaultSettings, autoSleep: false } }]) {
      update(inactive)
      act(() => vi.advanceTimersByTime(delay + 10))
    }
    expect(invoke).not.toHaveBeenCalledWith('navigate', { intent: 'autoSleep' })
    update({})
    act(() => vi.advanceTimersByTime(delay - 1))
    fireEvent.pointerOver(pet)
    act(() => vi.advanceTimersByTime(1))
    expect(invoke).not.toHaveBeenCalledWith('navigate', { intent: 'autoSleep' })
    act(() => vi.advanceTimersByTime(delay - 1))
    expect(invoke).toHaveBeenCalledWith('navigate', { intent: 'autoSleep' })
  })

  it('空闲期间重复同步状态或仅切换外观不会延后自动睡眠', async () => {
    await mountPet()
    act(() => vi.advanceTimersByTime(delay / 2))
    update({})
    update({ settings: { ...defaultSettings, reducedMotion: true } })
    act(() => vi.advanceTimersByTime(delay / 2 - 1))
    expect(invoke).not.toHaveBeenCalledWith('navigate', { intent: 'autoSleep' })
    act(() => vi.advanceTimersByTime(1))
    expect(invoke).toHaveBeenCalledWith('navigate', { intent: 'autoSleep' })
  })

  it('隐藏后不保留图层和反馈，重放判题不会二次演出', async () => {
    const pet = await mountPet()
    const answer = () => act(() => listeners.get('answer-feedback')?.({
      payload: { sessionId: 'one', correct: false },
    }))
    answer()
    expect(pet.dataset.phase).toBe('thinking')
    update({ visible: false })
    expect(pet.querySelectorAll('img')).toHaveLength(1)
    expect(pet.querySelector('[role="status"]')).toBeNull()
    update({})
    answer()
    expect(pet.dataset.phase).toBe('idle')
    update({ settings: { ...defaultSettings, theme: 'night', reducedMotion: true, companionLines: false } })
    fireEvent.pointerDown(pet, pointer)
    fireEvent.pointerUp(pet, pointer)
    expect(document.documentElement.dataset.theme).toBe('night')
    expect(pet.dataset.phase).toBe('petting')
    expect(pet.querySelectorAll('img')).toHaveLength(1)
    expect(screen.queryByText('お疲れさま。')).toBeNull()
  })
})
