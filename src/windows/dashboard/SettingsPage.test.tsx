import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import useHub from '../../core/hub'
import type { Hub } from '../../types/learning'
import Dashboard from '../Dashboard'
import { answered, fixture } from './fixtures.testdata'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const mock = vi.mocked(invoke)
const button = (name: string) => screen.getByRole('button', { name })
const click = (name: string) => fireEvent.click(button(name))
const toggle = (name: string) => fireEvent.click(screen.getByRole('switch', { name }))
const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } })

function open(data: Hub) {
  useHub.setState({ data, busy: false, error: '' })
  render(<Dashboard />)
  click('设置')
}

async function submit(data: Hub) {
  mock.mockResolvedValueOnce(data)
  await act(async () => { click('保存修改') })
  expect(mock).toHaveBeenLastCalledWith('hub_save', expect.objectContaining({ prefs: data.prefs }))
  expect(screen.getByText('已保存在本机')).toBeTruthy()
}

beforeEach(() => mock.mockReset())
afterEach(() => {
  cleanup()
  useHub.setState({ data: null, busy: false, error: '' })
})

describe('本机设置', () => {
  it('修改每日目标、假名、模式和考试日期，取消已设的日期不会改动其他字段', async () => {
    open(fixture())
    change('每日目标', '9')
    click('只复习')
    toggle('重点术语假名')
    change('考试名称', ' 模擬試験 ')
    change('考试日期', '2029-01-01')
    expect(screen.getByText('修改尚未保存')).toBeTruthy()
    const next = fixture()
    Object.assign(next.prefs, { goal: 9, mode: 'review', furigana: true, examName: '模擬試験', examDate: '2029-01-01' })
    await submit(next)
    click('清除日期')
    await submit({ ...next, prefs: { ...next.prefs, examDate: null } })
  })

  it('保存失败时保留用户填写值，支持重试与撤销', async () => {
    open(fixture())
    change('每日目标', '7')
    mock.mockRejectedValueOnce(new Error('数据库暂时不可写')).mockResolvedValueOnce(fixture())
    await act(async () => { click('保存修改') })
    expect(screen.getByRole('alert').textContent).toContain('数据库暂时不可写')
    expect((screen.getByLabelText('每日目标') as HTMLInputElement).value).toBe('7')
    click('撤销修改')
    expect((screen.getByLabelText('每日目标') as HTMLInputElement).value).toBe('5')
    change('每日目标', '6')
    const next = fixture()
    next.prefs.goal = 6
    await submit(next)
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('外观即时保存，恢复时保留睡眠和台词偏好', async () => {
    const data = answered()
    data.settings.autoSleep = false
    data.settings.companionLines = false
    open(data)
    click('外观与桌宠')
    const night = { ...data, settings: { ...data.settings, theme: 'night' } }
    mock.mockResolvedValueOnce(night)
    await act(async () => { click('静谧夜间') })
    expect(mock).toHaveBeenLastCalledWith('hub_appearance', expect.objectContaining({ settings: night.settings }))
    expect(button('静谧夜间').getAttribute('aria-pressed')).toBe('true')
    mock.mockResolvedValueOnce(data)
    await act(async () => { click('恢复默认外观') })
    expect(mock).toHaveBeenLastCalledWith('hub_appearance', expect.objectContaining({ settings: data.settings }))
    expect(useHub.getState().data?.metrics.attempts).toBe(1)
  })

  it('默认关闭提醒，支持跨日时段、免打扰、上限与暂停，间隔超过自动睡眠时有说明', async () => {
    open(fixture())
    click('学习提醒')
    expect(screen.getByRole('switch', { name: '启用弱提醒' }).getAttribute('aria-checked')).toBe('false')
    toggle('启用弱提醒')
    change('提醒开始', '21:00')
    change('提醒结束', '07:00')
    change('免打扰开始', '23:00')
    change('免打扰结束', '06:00')
    change('提醒间隔', '30')
    change('每日上限', '3')
    toggle('暂停提醒')
    toggle('今日不再提醒')
    expect(screen.getByText(/可能在提醒前就已休息/)).toBeTruthy()
    const next = fixture()
    next.prefs.reminder = {
      enabled: true, start: '21:00', end: '07:00', quietStart: '23:00', quietEnd: '06:00',
      interval: 30, limit: 3, paused: true, skipDate: next.metrics.today,
    }
    await submit(next)
  })

  it('没有日语语音时禁用播放，显示配置入口和纯文字降级说明', () => {
    open(fixture())
    click('本地朗读')
    expect((screen.getByRole('switch', { name: '启用本地朗读' }) as HTMLButtonElement).disabled).toBe(true)
    expect(screen.getByText(/本机暂未安装日语语音/).textContent).toContain('纯文字学习')
    expect(screen.queryByRole('button', { name: '试听' })).toBeNull()
    expect(mock).not.toHaveBeenCalled()
  })

  it('选择本机语音与语速，只有点击试听才发起朗读，可停止', async () => {
    const data = fixture()
    data.voices = ['日本語 A', '日本語 B']
    open(data)
    click('本地朗读')
    toggle('启用本地朗读')
    change('日语语音', '日本語 B')
    change('语速', '-2')
    const next = { ...data, prefs: { ...data.prefs, voiceEnabled: true, voice: '日本語 B', rate: -2 } }
    await submit(next)
    expect(mock).toHaveBeenCalledTimes(1)
    let finish: () => void = () => {}
    mock.mockReturnValueOnce(new Promise<void>(resolve => { finish = resolve }))
    click('试听')
    expect(screen.getAllByRole('button', { name: /^停止/ })).toHaveLength(1)
    expect(mock).toHaveBeenLastCalledWith('speak', expect.objectContaining({ token: expect.any(String) }))
    const token = mock.mock.calls.at(-1)?.[1]
    mock.mockResolvedValueOnce(undefined)
    await act(async () => { click('停止朗读') })
    expect(mock).toHaveBeenLastCalledWith('stop_speech', { token: token && 'token' in token ? token.token : undefined })
    await act(async () => finish())
    expect(button('试听')).toBeTruthy()
  })

  it('项目链接只请求受约束的本地命令，不在页面加载时打开外部地址', async () => {
    open(fixture())
    click('数据与关于')
    expect(screen.getByText(/不上传学习内容/)).toBeTruthy()
    expect(mock).not.toHaveBeenCalled()
    mock.mockResolvedValueOnce(undefined)
    await act(async () => { click('GitHub 项目') })
    expect(mock).toHaveBeenCalledWith('open_project')
  })
})
