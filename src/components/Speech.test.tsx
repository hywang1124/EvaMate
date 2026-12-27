import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { useDesktop } from '../core/desktop'
import useHub from '../core/hub'
import { answer, example, fixture, word } from '../windows/dashboard/fixtures.testdata'
import { QuestionBody } from './QuestionBody'
import { Speech, stopSpeech } from './Speech'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const mock = vi.mocked(invoke)
const button = (name: string) => screen.getByRole('button', { name })
const prompt = <Speech label="朗读题干" text={example.prompt} />

function enableVoice() {
  const data = fixture()
  data.voices = ['日本語 A']
  data.prefs.voiceEnabled = true
  useHub.setState({ data })
}

function start(label: string, text: string) {
  let finish!: () => void
  let fail!: (error: Error) => void
  mock.mockReturnValueOnce(new Promise<void>((resolve, reject) => { finish = resolve; fail = reject }))
  fireEvent.click(button(label))
  expect(mock).toHaveBeenLastCalledWith('speak', { text, token: expect.any(String) })
  const args = mock.mock.calls.at(-1)?.[1]
  if (!args || !('token' in args) || typeof args.token !== 'string') throw new Error('缺少本次朗读的标识')
  expect(button('停止朗读').getAttribute('aria-pressed')).toBe('true')
  return { token: args.token, finish, fail }
}

beforeEach(() => {
  mock.mockReset().mockResolvedValue(undefined)
})

afterEach(() => {
  cleanup()
  useHub.setState({ data: null })
  useDesktop.setState({ view: null })
})

describe('按需本地朗读', () => {
  it('默认关闭，面板启用后仍须主动点击，空文本不可播放', async () => {
    const data = fixture()
    const { rerender } = render(prompt)
    expect(screen.queryByRole('button')).toBeNull()
    const view = {
      settings: data.settings, generation: 1, sleeping: false, page: 'quiz' as const, snapshot: data.snapshot,
    }
    act(() => useDesktop.setState({ view: { ...view, prefs: data.prefs } }))
    expect(screen.queryByRole('button')).toBeNull()
    act(() => useDesktop.setState({ view: { ...view, prefs: { ...data.prefs, voiceEnabled: true } } }))
    expect(button('朗读题干').getAttribute('aria-pressed')).toBe('false')
    rerender(<Speech label="朗读题干" text="  " />)
    fireEvent.click(button('朗读题干'))
    expect(button('朗读题干').hasAttribute('disabled')).toBe(true)
    await stopSpeech()
    expect(mock).not.toHaveBeenCalled()
  })

  it('连续点击同一按钮依次播放、停止、重新播放，旧请求报错不打断当前播放', async () => {
    enableVoice()
    render(prompt)
    const first = start('朗读题干', example.prompt)
    fireEvent.click(button('停止朗读'))
    expect(mock).toHaveBeenLastCalledWith('stop_speech', { token: first.token })
    const second = start('朗读题干', example.prompt)
    expect(second.token).not.toBe(first.token)
    await act(async () => first.fail(new Error('已取消')))
    expect(screen.queryByRole('alert')).toBeNull()
    expect(button('停止朗读').getAttribute('aria-pressed')).toBe('true')
    await act(async () => second.finish())
    expect(button('朗读题干').getAttribute('aria-pressed')).toBe('false')
    expect(mock).toHaveBeenCalledTimes(3)
  })

  it('同一窗口只有最新按钮显示播放中，迟到的完成事件和重复停止不会误停其他朗读', async () => {
    enableVoice()
    render(<>{prompt}<Speech label="朗读术语" text={word.ja} /></>)
    const first = start('朗读题干', example.prompt)
    const second = start('朗读术语', word.ja)
    expect(button('朗读题干').getAttribute('aria-pressed')).toBe('false')
    await act(async () => first.finish())
    expect(button('停止朗读')).toBeTruthy()
    await act(async () => { await Promise.all([stopSpeech(), stopSpeech()]) })
    expect(mock.mock.calls.filter(([cmd]) => cmd === 'stop_speech')).toEqual([
      ['stop_speech', { token: second.token }],
    ])
    await act(async () => second.finish())
    expect(button('朗读术语').getAttribute('aria-pressed')).toBe('false')
  })

  it.each(['切换文本', '关闭偏好', '卸载组件'])('%s 时停止当前朗读且不自动播放新内容', async change => {
    enableVoice()
    const { rerender, unmount } = render(prompt)
    const current = start('朗读题干', example.prompt)
    if (change === '切换文本') rerender(<Speech label="朗读题干" text={word.exampleJa} />)
    if (change === '关闭偏好') act(() => useHub.setState({ data: fixture() }))
    if (change === '卸载组件') unmount()
    expect(mock).toHaveBeenLastCalledWith('stop_speech', { token: current.token })
    await act(async () => current.fail(new Error('已停止')))
    expect(mock).toHaveBeenCalledTimes(2)
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('button', { name: '停止朗读' })).toBeNull()
  })

  it('语音不可用时仍能读题作答，重试只发送日文正文，成功后清除提示', async () => {
    enableVoice()
    const submit = vi.fn().mockResolvedValue(undefined)
    const { snapshot } = fixture()
    snapshot.session = { sessionId: answer.sessionId, answer: null }
    render(<QuestionBody snapshot={snapshot} act={submit} busy={false} />)
    mock.mockRejectedValueOnce('本地朗读暂不可用，仍可阅读文字。')
    await act(async () => { fireEvent.click(button('朗读题干')) })
    expect(screen.getByRole('alert').textContent).toContain('仍可阅读文字')
    expect(screen.getByText(example.prompt)).toBeTruthy()
    fireEvent.click(button('B 数量 >= 5'))
    expect(submit).toHaveBeenCalledWith({ type: 'submit', sessionId: answer.sessionId, optionId: answer.optionId })
    const retry = start('朗读题干', example.prompt)
    await act(async () => retry.finish())
    expect(screen.queryByRole('alert')).toBeNull()
    expect(mock.mock.calls.map(([cmd]) => cmd)).toEqual(['speak', 'speak'])
  })
})
