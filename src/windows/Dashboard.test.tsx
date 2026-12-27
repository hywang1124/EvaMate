import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import useHub from '../core/hub'
import type { Hub } from '../types/learning'
import Dashboard from './Dashboard'
import { answer, answered, example, fixture, word } from './dashboard/fixtures.testdata'
import { countdown } from './dashboard/views'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ emitTo: vi.fn().mockResolvedValue(undefined) }))

const button = (name: string | RegExp) => screen.getByRole('button', { name })
const click = (name: string | RegExp) => fireEvent.click(button(name))
const navigate = (name: string) => fireEvent.click(within(screen.getByRole('navigation')).getByRole('button', { name }))
const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } })
const mock = vi.mocked(invoke)

function open(data: Hub | null) {
  useHub.setState({ data, busy: false, error: '' })
  render(<Dashboard />)
}

function session(data = fixture()) {
  data.snapshot.session = { sessionId: answer.sessionId, origin: 'new', answer: null }
  return data
}

async function update(next: Hub, operation: () => unknown) {
  mock.mockResolvedValueOnce(next)
  await act(async () => { operation() })
}

beforeEach(() => mock.mockReset())
afterEach(() => {
  cleanup()
  useHub.setState({ data: null, busy: false, error: '' })
})

describe('学习中心的当前快照', () => {
  it('显示加载和失败状态，可以重试且空库没有伪造的正确率与考试日期', async () => {
    open(null)
    expect(screen.getByRole('status').textContent).toContain('正在载入')
    mock.mockRejectedValueOnce(new Error('测试读取失败'))
    await act(async () => { await useHub.getState().refresh() })
    expect(screen.getByRole('alert').textContent).toContain('测试读取失败')
    await update(fixture(), () => click('重新加载'))
    expect(screen.getByRole('img', { name: '今日已完成 0 题，目标 5 题' })).toBeTruthy()
    expect(screen.getByText('设置考试日期')).toBeTruthy()
    expect(screen.getByText('2028 年 2 月 29 日 · 周二')).toBeTruthy()
    navigate('学习记录')
    expect(screen.getAllByText('暂无样本')).toHaveLength(2)
    expect(screen.queryByText('0%')).toBeNull()
    expect(screen.getByText(/近 7 天还没有/)).toBeTruthy()
  })

  it('区分今天、明天、未来与已结束，并遵守倒计时显隐开关', () => {
    expect([null, -1, 0, 1, 2].map(countdown)).toEqual(['设置考试日期', '考试已结束', '今天考试', '明天考试', '还有 2 天'])
    const data = fixture()
    data.examDays = 1
    data.prefs.examDate = '2028-03-01'
    open(data)
    expect(screen.getByText('明天考试')).toBeTruthy()
    act(() => useHub.setState({ data: { ...data, prefs: { ...data.prefs, showCountdown: false } } }))
    expect(screen.queryByText('明天考试')).toBeNull()
    expect(screen.queryByText(data.prefs.examDate!)).toBeNull()
  })

  it('左侧切换与方向键仅改变选中控件，不会在选题时提前暴露答案', () => {
    open(fixture())
    const nav = within(screen.getByRole('navigation'))
    const today = nav.getByRole('button', { name: '今日学习' })
    today.focus()
    fireEvent.keyDown(today, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(nav.getByRole('button', { name: '题库' }))
    expect(today.getAttribute('aria-current')).toBe('page')
    navigate('题库')
    expect(mock).not.toHaveBeenCalled()
    expect(screen.queryByText(answer.explanationJa)).toBeNull()
    change('分类', '网络与 HTTP')
    expect(screen.queryByText(example.title)).toBeNull()
    change('难度', '2')
    expect(screen.getByText('没有匹配的题目')).toBeTruthy()
    click('清除筛选')
    change('学习状态', 'mastered')
    expect(screen.getByText('没有匹配的题目')).toBeTruthy()
    click('清除筛选')
    change('搜索标题、题干或知识点', '比較演算子')
    expect(screen.getByText(example.title)).toBeTruthy()
    expect(screen.queryByText('データの送信')).toBeNull()
    fireEvent.keyDown(screen.getByLabelText('搜索标题、题干或知识点'), { key: 'Escape' })
    expect(screen.getByText('データの送信')).toBeTruthy()
  })

  it('接续跨窗口的未答会话，只有确认换题时才替换', async () => {
    const data = session()
    open(data)
    navigate('题库')
    click(/データの送信/)
    expect(screen.getByRole('dialog').textContent).toContain('不计入作答历史')
    click('继续原题')
    expect(mock).not.toHaveBeenCalled()
    expect(screen.getByRole('group', { name: '选项' })).toBeTruthy()
    fireEvent.keyDown(window, { key: 'Escape' })
    click(/データの送信/)
    const next = session()
    next.snapshot.question = next.cards[1].question
    next.snapshot.session!.sessionId = 'second'
    await update(next, () => click('换到这题'))
    expect(mock).toHaveBeenCalledWith('hub_act', expect.objectContaining({ action: { type: 'pick', questionId: 'tcp' } }))
    expect(screen.getByText('受信したデータをどう処理するか。')).toBeTruthy()
    act(() => useHub.setState({ data }))
    expect(screen.getByText('题目已在另一窗口切换')).toBeTruthy()
    expect(screen.queryByRole('group', { name: '选项' })).toBeNull()
  })

  it('只做新题时保留模式和来源，连续点击只提交一次，解析与自评按会话保存', async () => {
    open(fixture())
    change('本次学习模式', 'new')
    await update(session(), () => click('开始学习'))
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({
      action: expect.objectContaining({ type: 'studyNext', mode: 'new' }),
    }))
    expect(screen.getByText(/新题 · 单选/)).toBeTruthy()
    expect(screen.queryByText(answer.explanationZh)).toBeNull()
    const option = button(/B 数量 >= 5/)
    await update(answered(), () => {
      fireEvent.click(option)
      fireEvent.click(option)
    })
    expect(mock).toHaveBeenCalledTimes(2)
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({
      action: { type: 'submit', sessionId: 'test-1', optionId: 'gte' },
    }))
    expect(screen.getByText('回答正确')).toBeTruthy()
    expect(screen.queryByRole('group', { name: '选项' })).toBeNull()
    const data = answered()
    data.snapshot.session!.answer!.reasons = ['guess']
    await update(data, () => click('猜对了'))
    expect(button('猜对了').getAttribute('aria-pressed')).toBe('true')
    await update(answered(), () => click('术语陌生'))
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({
      action: { type: 'diagnose', sessionId: 'test-1', reasons: ['guess', 'term'] },
    }))
    const ref = screen.getByText('日语参考说法')
    expect(ref.closest('details')?.open).toBe(false)
    fireEvent.click(ref)
    expect(screen.getByText(answer.referenceZh).closest('details')?.open).toBe(true)
  })

  it('只在审校过的文本中显示读音，Esc 关闭词卡仍保留答题状态', async () => {
    const data = session()
    open(data)
    click('继续学习')
    expect(document.querySelector('ruby')).toBeNull()
    const next = session()
    next.prefs.furigana = true
    await update(next, () => click('显示假名'))
    expect(document.querySelector('.ev-prompt rt')?.textContent).toBe(word.kana)
    expect(document.querySelector('pre rt')).toBeNull()
    expect(document.querySelector('pre')?.textContent).toBe(example.sql)
    fireEvent.click(screen.getAllByRole('button', { name: '查看术语 境界値' })[0])
    const dialog = screen.getByRole('dialog', { name: '术语卡片' })
    expect(within(dialog).getByText(word.definitionJa)).toBeTruthy()
    await update(next, () => click('收藏术语'))
    expect(mock).toHaveBeenLastCalledWith('hub_term', expect.objectContaining({
      id: word.id, favorite: true, state: 'none',
    }))
    fireEvent.keyDown(dialog, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('group', { name: '选项' })).toBeTruthy()
  })
})

describe('复习、技术日语与学习记录', () => {
  it('新库没有提前复习入口，首次作答后更新今日标题并显示提前复习提示', () => {
    open(fixture())
    expect(screen.getByText('まずは一問、解いてみましょう。')).toBeTruthy()
    navigate('复习中心')
    expect(screen.queryByText(/提前复习/)).toBeNull()
    expect(screen.queryByText('查看全部待复习')).toBeNull()
    expect(button('浏览题库')).toBeTruthy()
    act(() => useHub.setState({ data: answered() }))
    expect(screen.getByText(/提前复习/)).toBeTruthy()
    expect(button('查看全部待复习')).toBeTruthy()
    navigate('今日学习')
    expect(screen.getByText('もう一問、解いてみましょう。')).toBeTruthy()
    expect(button('继续学习')).toBeTruthy()
  })

  it('最近作答直达对应会话，更新后仍保留原记录，全部历史只打开列表', async () => {
    const data = answered()
    open(data)
    click(/答对.*条件の確認/)
    expect(screen.getByText('回答正确')).toBeTruthy()
    const updated = answered()
    const retry = { ...answer, sessionId: 'retry', correct: false, optionId: 'eq' }
    updated.history.unshift({ ...data.history[0], origin: 'practice', answer: retry })
    updated.snapshot.records[0].answer = retry
    updated.metrics.attempts = 2
    act(() => useHub.setState({ data: updated }))
    await update(updated, () => click('猜对了'))
    expect(mock).toHaveBeenCalledWith('hub_act', expect.objectContaining({
      action: { type: 'diagnose', sessionId: answer.sessionId, reasons: ['guess'] },
    }))
    click('返回学习历史')
    expect(document.activeElement).toBe(button(/条件の確認.*答对/))
    navigate('今日学习')
    click('全部历史')
    expect(within(screen.getByRole('group', { name: '学习历史' })).getAllByRole('button')).toHaveLength(2)
    expect(screen.queryByText('返回学习历史')).toBeNull()
  })

  it('按真实到期开始一组复习，支持手动掌握，空队列可浏览题库', async () => {
    const data = answered()
    open(data)
    navigate('复习中心')
    expect(screen.getByText('今天没有到期题')).toBeTruthy()
    click('查看全部待复习')
    click(/条件の確認/)
    expect(screen.getByText('2028-03-01')).toBeTruthy()
    await update(data, () => click('标记已掌握'))
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({
      action: { type: 'setKnowledge', questionId: example.id, mastered: true },
    }))
    click('返回全部待复习')
    const changed = answered()
    changed.cards[0].due = '2028-02-28'
    act(() => useHub.setState({ data: changed }))
    click('今日到期')
    const next = session(changed)
    next.snapshot.session!.origin = 'due'
    await update(next, () => click('开始复习'))
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({ action: { type: 'pick', questionId: example.id } }))
    expect(screen.getByText(/到期复习 · 单选/)).toBeTruthy()
  })

  it('从每次历史补充自评并保留错误事实，不用最新记录替代原会话', async () => {
    const data = answered()
    const old = { ...answer, sessionId: 'earlier', correct: false, optionId: 'eq' }
    data.history.push({ questionId: example.id, revision: 1, origin: 'practice', answer: old })
    data.metrics.attempts = 2
    data.unavailable = 1
    open(data)
    navigate('复习中心')
    click('学习历史')
    expect(screen.getByText(/旧记录仍保存在本机/)).toBeTruthy()
    click(/答错主动练习|答错 主动练习/)
    expect(screen.getByText('回答有误')).toBeTruthy()
    expect(screen.queryByText('猜对了')).toBeNull()
    await update(data, () => click('题意误读'))
    expect(mock).toHaveBeenLastCalledWith('hub_act', expect.objectContaining({
      action: { type: 'diagnose', sessionId: 'earlier', reasons: ['misread'] },
    }))
    expect(screen.getByText('回答有误')).toBeTruthy()
  })

  it('表达复习先隐藏参考说法，独立结算，不创建技术作答', async () => {
    const data = answered()
    data.cards[0].expressionDue = '2028-03-01'
    open(data)
    navigate('复习中心')
    click('表达待练')
    click('开始表达练习')
    expect(mock).not.toHaveBeenCalled()
    expect(screen.getByText(answer.reviewPromptJa)).toBeTruthy()
    expect(screen.queryByRole('group', { name: '选项' })).toBeNull()
    const reference = screen.getByText('日语参考说法')
    expect(reference.closest('details')?.open).toBe(false)
    fireEvent.click(reference)
    expect(screen.getByText(answer.referenceZh).closest('details')?.open).toBe(true)
    await update(answered(), () => click('已能说明'))
    expect(mock).toHaveBeenCalledTimes(1)
    expect(mock).toHaveBeenCalledWith('hub_act', expect.objectContaining({
      action: { type: 'setExpression', questionId: example.id, mastered: true },
    }))
  })

  it('通过日文、读音、英文和中文查找术语，独立保存收藏与掌握，并可跳到关联题', async () => {
    const data = fixture()
    open(data)
    navigate('技术日语')
    const field = '搜索日语、假名、英文或中文'
    for (const text of ['境界', 'きょうかいち', 'ｷｮｳｶｲﾁ', 'BOUNDARY', '边界值']) {
      change(field, text)
      expect(screen.getByText(word.exampleZh)).toBeTruthy()
    }
    change('分类', '网络与 HTTP')
    expect(screen.getByText('没有匹配的术语')).toBeTruthy()
    click('清除筛选')
    const favorite = fixture()
    favorite.terms[0].favorite = true
    await update(favorite, () => click('收藏术语'))
    const controls = within(screen.getByRole('group', { name: '术语学习' }))
    await update(favorite, () => fireEvent.click(controls.getByRole('button', { name: '待复习' })))
    expect(mock).toHaveBeenLastCalledWith('hub_term', expect.objectContaining({ favorite: true, state: 'pending' }))
    await update(favorite, () => fireEvent.click(controls.getByRole('button', { name: '已掌握' })))
    expect(mock).toHaveBeenLastCalledWith('hub_term', expect.objectContaining({ favorite: true, state: 'mastered' }))
    await update(session(), () => click(example.title))
    expect(screen.getByRole('group', { name: '选项' })).toBeTruthy()
  })

  it('分别展示首次与到期正确率、不同天数趋势及误读原因', () => {
    const data = answered()
    Object.assign(data.metrics, { dueCorrect: 1, dueAttempts: 3, attempts: 4 })
    data.metrics.weak = [{ knowledge: '比較演算子', errors: 2 }]
    data.metrics.reasons.misread = 1
    open(data)
    navigate('学习记录')
    expect(screen.getByText('100%')).toBeTruthy()
    expect(screen.getByText('33%')).toBeTruthy()
    expect(screen.getByText('到期答对 1 / 3 次')).toBeTruthy()
    expect(screen.getByText('题意误读')).toBeTruthy()
    expect(screen.getByText('比較演算子')).toBeTruthy()
    expect(screen.getAllByRole('button', { name: /完成 \d+ 题/ })).toHaveLength(7)
    click('30 天')
    expect(screen.getAllByRole('button', { name: /完成 \d+ 题/ })).toHaveLength(30)
  })

  it('已掌握术语直达筛选，已能说明只做统计，表达待练单独进入复习', () => {
    const data = answered()
    data.terms.push({ ...word, id: 'network', ja: '通信', zh: '通信', state: 'mastered' })
    data.cards[0].expressionMasteredAt = answer.answeredAt
    data.cards[1].expressionDue = data.metrics.today
    open(data)
    navigate('学习记录')
    click(/已掌握术语/)
    const filters = within(screen.getByRole('group', { name: '术语筛选' }))
    expect(filters.getByRole('button', { name: '已掌握', pressed: true })).toBeTruthy()
    const list = within(screen.getByRole('group', { name: '术语列表' }))
    expect(list.getAllByRole('button')).toHaveLength(1)
    expect(list.getByRole('button', { name: /通信/ })).toBeTruthy()
    navigate('技术日语')
    expect(screen.getByText('共 2 个')).toBeTruthy()
    navigate('学习记录')
    expect(screen.getByText('已能说明').closest('button')).toBeNull()
    expect(screen.getByText('1 / 2 题')).toBeTruthy()
    click(/表达待练 1 题/)
    const queue = within(screen.getByRole('group', { name: '表达待练' }))
    expect(queue.getByRole('button', { name: /データの送信/ })).toBeTruthy()
    expect(queue.queryByText(example.title)).toBeNull()
  })

  it('长术语列表只保留一个 Tab 停靠点，方向键、首尾、鼠标和搜索都能更新当前词', () => {
    const data = fixture()
    data.terms = Array.from({ length: 135 }, (_, i) => ({ ...word, id: String(i), ja: `単語${i}` }))
    open(data)
    navigate('技术日语')
    const list = screen.getByRole('group', { name: '术语列表' })
    const words = within(list).getAllByRole('button')
    const stops = () => words.filter(item => item.tabIndex === 0)
    expect(stops()).toEqual([words[0]])
    act(() => words[0].focus())
    fireEvent.keyDown(words[0], { key: 'End' })
    expect(document.activeElement).toBe(words[134])
    expect(stops()).toEqual([words[134]])
    fireEvent.keyDown(words[134], { key: 'ArrowUp' })
    expect(screen.getByRole('heading', { name: '単語133' })).toBeTruthy()
    fireEvent.keyDown(words[133], { key: 'Home' })
    fireEvent.keyDown(words[0], { key: 'ArrowDown' })
    expect(document.activeElement).toBe(words[1])
    fireEvent.click(words[12])
    expect(stops()).toEqual([words[12]])
    change('搜索日语、假名、英文或中文', '単語100')
    expect(within(list).getByRole('button').tabIndex).toBe(0)
    expect(screen.getByRole('heading', { name: '単語100' })).toBeTruthy()
  })

  it('趋势图仅选中日期可 Tab 进入，方向键及首尾可切换，悬停预览保留键盘位置', () => {
    open(answered())
    navigate('学习记录')
    click('30 天')
    const chart = within(screen.getByRole('group', { name: '近 30 天每日完成题数' }))
    const bars = chart.getAllByRole('button')
    const stops = () => bars.filter(item => item.tabIndex === 0)
    expect(stops()).toEqual([bars[29]])
    act(() => bars[29].focus())
    fireEvent.keyDown(bars[29], { key: 'Home' })
    expect(document.activeElement).toBe(bars[0])
    fireEvent.keyDown(bars[0], { key: 'ArrowRight' })
    expect(document.activeElement).toBe(bars[1])
    expect(stops()).toEqual([bars[1]])
    fireEvent.mouseEnter(bars[29])
    expect(chart.getByText('1 题')).toBeTruthy()
    expect(stops()).toEqual([bars[1]])
    fireEvent.mouseLeave(bars[29])
    expect(chart.getByText('2028-02-01')).toBeTruthy()
    fireEvent.keyDown(bars[1], { key: 'End' })
    fireEvent.keyDown(bars[29], { key: 'ArrowLeft' })
    expect(document.activeElement).toBe(bars[28])
    expect(stops()).toEqual([bars[28]])
    fireEvent.click(bars[0])
    expect(stops()).toEqual([bars[0]])
    click('7 天')
    expect(screen.getAllByRole('button', { name: /完成 \d+ 题/ }).filter(b => b.tabIndex === 0)).toEqual([bars[29]])
  })
})
