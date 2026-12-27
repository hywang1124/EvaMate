import { createElement } from 'react'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { emitTo, listen } from '@tauri-apps/api/event'
import type { Entry, Hub } from '../types/learning'
import HubWindow from '../windows/HubWindow'
import { answer, answered, fixture } from '../windows/dashboard/fixtures.testdata'
import { applyAppearance, defaultSettings } from './desktop'
import useHub from './hub'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
  emitTo: vi.fn().mockResolvedValue(undefined),
}))

const mock = vi.mocked(invoke)
const state = useHub.getState
const submit = { type: 'submit', sessionId: answer.sessionId, optionId: answer.optionId } as const

function question(version = 1, sessionId = answer.sessionId) {
  const data = fixture()
  data.version = version
  data.snapshot.session = { sessionId, origin: 'new', answer: null }
  return data
}

function pendingReply<T>() {
  let resolve!: (data: T) => void
  let reject!: (error: Error) => void
  mock.mockReturnValueOnce(new Promise<T>((ok, fail) => { resolve = ok; reject = fail }))
  return { resolve, reject }
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.clearAllMocks()
  mock.mockReset()
  useHub.setState({ data: question(), busy: false, error: '' })
})

afterEach(() => {
  cleanup()
  useHub.setState({ data: null, busy: false, error: '' })
  applyAppearance(defaultSettings)
  vi.useRealTimers()
})

describe('学习中心与其他窗口同步', () => {
  it('先订阅再加载，接到通知后保留所在页面并更新进度，卸载时取消订阅', async () => {
    useHub.setState({ data: null })
    const off = vi.fn()
    vi.mocked(listen).mockResolvedValueOnce(off)
    mock.mockResolvedValueOnce(question()).mockResolvedValueOnce(undefined)
    await act(async () => { render(createElement(HubWindow)) })
    expect(listen).toHaveBeenCalledWith('hub-changed', expect.any(Function))
    expect(listen).toHaveBeenCalledBefore(mock)
    expect(mock.mock.calls).toEqual([['hub_view'], ['dashboard_ready']])
    fireEvent.click(screen.getByRole('button', { name: '题库' }))
    expect(screen.getByRole('button', { name: '继续作答' })).toBeTruthy()

    const next = answered()
    next.version = 2
    next.settings.theme = 'night'
    mock.mockResolvedValueOnce(next)
    const changed = vi.mocked(listen).mock.calls[0][1]
    await act(async () => { changed({ event: 'hub-changed', id: 1, payload: null }) })
    expect(mock).toHaveBeenLastCalledWith('hub_view')
    expect(screen.getByRole('heading', { name: '题库' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: '继续作答' })).toBeNull()
    expect(screen.getByText('1 / 5')).toBeTruthy()
    expect(document.documentElement.dataset.theme).toBe('night')
    await act(async () => cleanup())
    expect(off).toHaveBeenCalledTimes(1)
  })

  it('丢弃过期的成功和失败回包，即便同一版本也不回退界面或显示旧错误', async () => {
    const stale = pendingReply<Hub>()
    const first = state().refresh()
    const failed = pendingReply<Hub>()
    const second = state().refresh()
    const latest = question(2, 'latest')
    mock.mockResolvedValueOnce(latest)
    await state().refresh()
    stale.resolve(question(2, 'stale'))
    failed.reject(new Error('过期请求失败'))
    await Promise.all([first, second])
    mock.mockResolvedValueOnce(question(1))
    await state().refresh()
    expect(state().data).toEqual(latest)
    expect(state().error).toBe('')
  })

  it('提交中合并刷新通知，切换会话后不发送上一题的表情反馈', async () => {
    const reply = pendingReply<Hub>()
    const pending = state().act(submit)
    await Promise.all([state().refresh(), state().refresh(), state().act(submit)])
    expect(mock.mock.calls).toEqual([['hub_act', { action: submit, version: 1 }]])
    expect(state().busy).toBe(true)
    mock.mockResolvedValueOnce(question(3, 'next'))
    reply.resolve({ ...answered(), version: 2 })
    await pending
    expect(mock).toHaveBeenCalledTimes(2)
    expect(mock).toHaveBeenLastCalledWith('hub_view')
    expect(state().data?.snapshot.session?.sessionId).toBe('next')
    expect(state().busy).toBe(false)
    vi.runAllTimers()
    expect(emitTo).not.toHaveBeenCalled()
  })

  it('版本冲突只刷新不自动重放，手动重试使用新版本，解析先于唯一的表情反馈', async () => {
    mock.mockRejectedValueOnce('另一窗口已更新学习记录').mockResolvedValueOnce(question(2))
    await state().act(submit)
    expect(state().busy).toBe(false)
    expect(state().error).toContain('另一窗口已更新')
    expect(state().data?.snapshot.session?.answer).toBeNull()
    expect(mock.mock.calls.map(([command]) => command)).toEqual(['hub_act', 'hub_view'])
    mock.mockResolvedValueOnce({ ...answered(), version: 3 })
    await Promise.all([state().act(submit), state().act(submit)])
    expect(mock).toHaveBeenCalledTimes(3)
    expect(mock).toHaveBeenLastCalledWith('hub_act', { action: submit, version: 2 })
    expect(state().error).toBe('')
    expect(state().data?.snapshot.session?.answer?.explanationJa).toBe(answer.explanationJa)
    vi.advanceTimersByTime(349)
    expect(emitTo).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    expect(emitTo).toHaveBeenCalledTimes(1)
    expect(emitTo).toHaveBeenCalledWith('pet', 'answer-feedback', { sessionId: answer.sessionId, correct: true })
  })

  it('失败后的补读晚于下一次成功提交时，不把旧错误带回已完成的会话', async () => {
    mock.mockRejectedValueOnce('暂时无法保存')
    const stale = pendingReply<Hub>()
    const failed = state().act(submit)
    await Promise.resolve()
    expect(mock).toHaveBeenLastCalledWith('hub_view')
    mock.mockResolvedValueOnce({ ...answered(), version: 2 })
    await state().act(submit)
    expect(state().data?.snapshot.session?.answer?.sessionId).toBe(answer.sessionId)
    stale.resolve(question())
    await failed
    expect(state().data?.version).toBe(2)
    expect(state().error).toBe('')
  })

  it('按版本和偏移量加载更多，同版本刷新保留展开的历史，新版本重新读取旧页', async () => {
    const data = answered()
    data.metrics.attempts = 2
    useHub.setState({ data })
    const record = { ...data.history[0], answer: { ...answer, sessionId: 'earlier' } }
    mock.mockResolvedValueOnce([record])
    await Promise.all([state().more(), state().more()])
    expect(mock.mock.calls).toEqual([['hub_history', { version: 1, offset: 1 }]])
    mock.mockResolvedValueOnce({ ...data })
    await state().refresh()
    expect(mock).toHaveBeenCalledTimes(2)
    expect(state().data?.history[1]).toEqual(record)
    const updated: Entry = { ...record, answer: { ...record.answer, reasons: ['term'] } }
    mock.mockResolvedValueOnce({ ...data, version: 2, history: [...data.history] }).mockResolvedValueOnce([updated])
    await state().refresh()
    expect(mock).toHaveBeenLastCalledWith('hub_history', { version: 2, offset: 1 })
    expect(state().data?.history).toEqual([data.history[0], updated])
  })
})
