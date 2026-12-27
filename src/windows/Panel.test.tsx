import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Action, Answer, ReviewRecord, Snapshot } from '../types/study'
import Menu from './Menu'
import Panel from './Panel'

afterEach(cleanup)

const question: Snapshot['question'] = {
  id: 'sql-1',
  knowledge: '比較演算子',
  source: 'EvaMate 原创 · SQL-001',
  title: '数量の条件',
  prompt: 'どの商品が選ばれますか。',
  rows: [{ id: '1', stock: 20 }, { id: '2', stock: 25 }],
  sql: 'SELECT id FROM products\nWHERE stock > 20;',
  options: [
    { id: 'both', text: '1、2' }, { id: 'high', text: '2' },
    { id: 'equal', text: '1' }, { id: 'none', text: 'なし' },
  ],
  hintZh: '注意边界值。',
}

const answer: Answer = {
  optionId: 'high',
  correct: true,
  correctOptionId: 'high',
  answeredAt: 1770000000000,
  explanationJa: '商品2だけが選ばれます。',
  explanationZh: '只有商品 2 符合条件。',
  misconceptionZh: '大于不包含边界。',
  reviewPromptJa: 'コードレビューでどう説明しますか。',
  terms: [{ ja: '20を超える', sql: '> 20', zh: '大于 20' }],
  referenceJa: '境界値もテストしませんか。',
  expressionMarked: false,
}

function panel(result: Answer | null = null) {
  const snapshot: Snapshot = {
    records: [],
    question,
    session: { sessionId: 'current', answer: result },
    review: {
      pending: result !== null && !result.correct,
      incorrect: result !== null && !result.correct,
      expression: false,
      masteredAt: null,
    },
    stats: {
      attempts: result ? 1 : 0, correct: result?.correct ? 1 : 0,
      lastAnsweredAt: result?.answeredAt ?? null,
    },
  }
  return {
    snapshot,
    page: 'quiz' as const,
    busy: false,
    act: vi.fn<(action: Action) => Promise<void>>().mockResolvedValue(undefined),
    onReview: vi.fn(),
    close: vi.fn(),
  }
}

describe('desktop menu and study panel', () => {
  it('routes each menu action by its stable id', () => {
    const select = vi.fn()
    render(<Menu select={select} />)
    for (const name of ['来一题', '待复习', '隐藏桌宠', '退出']) {
      fireEvent.click(screen.getByRole('button', { name }))
    }
    expect(select.mock.calls).toEqual([['quiz'], ['review'], ['hide'], ['exit']])
  })

  it('shows the original SQL and table, reveals the hint on request and submits by id', () => {
    const props = panel()
    const { rerender } = render(<Panel {...props} />)
    expect(screen.getByLabelText('SQL').textContent).toBe(question.sql)
    expect(within(screen.getByRole('table')).getByText('20')).toBeTruthy()
    expect(screen.queryByText(answer.explanationJa)).toBeNull()
    const hint = screen.getByText('中文提示')
    expect(hint.closest('details')?.open).toBe(false)
    fireEvent.click(hint)
    expect(screen.getByText(question.hintZh).closest('details')?.open).toBe(true)
    const choices = within(screen.getByRole('group', { name: '选项' })).getAllByRole('button')
    expect(choices).toHaveLength(4)
    fireEvent.click(choices[1])
    expect(props.act).toHaveBeenCalledWith({ type: 'submit', sessionId: 'current', optionId: 'high' })
    rerender(<Panel {...props} busy />)
    fireEvent.click(choices[2])
    expect(props.act).toHaveBeenCalledTimes(1)
    fireEvent.click(screen.getByRole('button', { name: '关闭' }))
    expect(props.close).toHaveBeenCalledOnce()
  })

  it('collapses the options, reveals review Japanese independently and marks a correct answer', () => {
    const props = panel(answer)
    render(<Panel {...props} />)
    expect(screen.queryByRole('group', { name: '选项' })).toBeNull()
    expect(screen.getByText('回答正确')).toBeTruthy()
    expect(screen.getByText(answer.explanationJa)).toBeTruthy()
    expect(screen.getByText('20を超える', { selector: '.ev-terms dt' })).toBeTruthy()
    const reference = screen.getByText(answer.referenceJa).closest('details')
    expect(reference?.open).toBe(false)
    fireEvent.click(screen.getByText('日语参考说法'))
    expect(reference?.open).toBe(true)
    const zh = screen.getByText(answer.explanationZh).closest('details')
    expect(zh?.open).toBe(false)
    fireEvent.click(screen.getByText('中文解析'))
    expect(zh?.open).toBe(true)
    fireEvent.click(screen.getByRole('button', { name: '技术会，日语还说不清' }))
    expect(props.act).toHaveBeenCalledWith({ type: 'markExpression', sessionId: 'current' })
  })

  it('shows the failed attempt and requests a fresh session on retry', () => {
    const props = panel({ ...answer, correct: false, optionId: 'both' })
    render(<Panel {...props} />)
    expect(screen.getByText('回答有误')).toBeTruthy()
    expect(screen.getByText('已加入待复习')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: '重新挑战' }))
    expect(props.act).toHaveBeenCalledWith({ type: 'retry', sessionId: 'current' })
  })

  it('opens the review list from an answer without another attempt or closing the panel', () => {
    const result = panel(answer)
    const { rerender } = render(<Panel {...result} />)
    fireEvent.click(screen.getByRole('button', { name: '待复习' }))
    expect(result.onReview).toHaveBeenCalledOnce()
    expect(result.act).not.toHaveBeenCalled()
    expect(result.close).not.toHaveBeenCalled()
    rerender(<Panel {...result} busy />)
    fireEvent.click(screen.getByRole('button', { name: '待复习' }))
    expect(result.onReview).toHaveBeenCalledOnce()
  })

  it('moves option focus without submitting and leaves modifier shortcuts alone', () => {
    const props = panel()
    render(<Panel {...props} />)
    const choices = within(screen.getByRole('group', { name: '选项' })).getAllByRole('button')
    choices[0].focus()
    fireEvent.keyDown(choices[0], { key: 'ArrowDown' })
    expect(document.activeElement).toBe(choices[1])
    fireEvent.keyDown(choices[1], { key: 'ArrowUp', altKey: true })
    expect(document.activeElement).toBe(choices[1])
    fireEvent.keyDown(choices[1], { key: 'End' })
    expect(document.activeElement).toBe(choices[3])
    fireEvent.keyDown(choices[3], { key: 'ArrowDown' })
    expect(document.activeElement).toBe(choices[0])
    expect(props.act).not.toHaveBeenCalled()
  })

  it('prevents a second click from activating the next screen under the pointer', () => {
    const props = panel()
    const { rerender } = render(<Panel {...props} />)
    const point = { detail: 1, clientX: 100, clientY: 460 }
    fireEvent.click(screen.getByRole('button', { name: 'B 2' }), point)
    const result = panel(answer)
    rerender(<Panel {...result} />)
    const mark = screen.getByRole('button', { name: '技术会，日语还说不清' })
    fireEvent.click(mark, { ...point, detail: 2 })
    expect(result.act).not.toHaveBeenCalled()
    fireEvent.click(mark, { ...point, clientX: 160 })
    expect(result.act).toHaveBeenCalledOnce()
  })

  it('supports independent expression review, manual mastery and retained history after restart', () => {
    const props = panel(answer)
    props.snapshot.session = null
    props.snapshot.review.pending = true
    props.snapshot.review.expression = true
    const record = { question, answer, review: props.snapshot.review, stats: props.snapshot.stats }
    props.snapshot.records = [record]
    const { rerender } = render(<Panel {...props} page="review" />)
    expect(screen.getByText('表达待练', { selector: '.ev-reasons span' })).toBeTruthy()
    expect(screen.queryByText('错题')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: '开始复习' }))
    expect(props.act).toHaveBeenCalledWith({ type: 'challenge', questionId: question.id })
    fireEvent.click(screen.getByText(question.title))
    fireEvent.click(screen.getByRole('button', { name: '标记已掌握' }))
    expect(props.act).toHaveBeenCalledWith({ type: 'master', questionId: question.id })
    const mastered = {
      ...props.snapshot,
      review: { pending: false, incorrect: false, expression: false, masteredAt: answer.answeredAt + 1 },
    }
    mastered.records = [{ ...record, review: mastered.review }]
    rerender(<Panel {...props} snapshot={mastered} page="review" />)
    expect(screen.queryByText('标记已掌握')).toBeNull()
    expect(screen.getByText('已掌握')).toBeTruthy()
    expect(screen.getByText('累计作答')).toBeTruthy()
    fireEvent.click(screen.getByText('返回列表'))
    expect(screen.getByText('暂无待复习的题')).toBeTruthy()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /全部待复习/ }))
    fireEvent.click(screen.getByRole('button', { name: /已掌握/ }))
    expect(screen.getByText(question.title)).toBeTruthy()
  })

  it('allows mastering a correct record without having to queue it as an expression first', () => {
    const props = panel(answer)
    const record = { question, answer, review: props.snapshot.review, stats: props.snapshot.stats }
    props.snapshot.records = [record]
    render(<Panel {...props} page="review" />)
    fireEvent.click(screen.getByRole('button', { name: /历史/ }))
    fireEvent.click(screen.getByText(question.title))
    fireEvent.click(screen.getByRole('button', { name: '标记已掌握' }))
    expect(props.act.mock.calls).toEqual([[{ type: 'master', questionId: question.id }]])
  })

  it('keeps technical mastery separate from expression practice in the current data model', () => {
    const props = panel({ ...answer, sessionId: 'current', reasons: ['expression'] })
    const review = { ...props.snapshot.review, pending: true, expression: true,
      knowledgeMasteredAt: null, expressionMasteredAt: null }
    const record = { question, answer: props.snapshot.session!.answer!, review, stats: props.snapshot.stats }
    props.snapshot.records = [record]
    const { rerender } = render(<Panel {...props} page="review" />)
    fireEvent.click(screen.getByText(question.title))
    fireEvent.click(screen.getByRole('button', { name: '标记技术已掌握' }))
    expect(props.act).toHaveBeenLastCalledWith({ type: 'setKnowledge', questionId: question.id, mastered: true })
    props.snapshot.records = [{ ...record, review: { ...review, knowledgeMasteredAt: answer.answeredAt } }]
    rerender(<Panel {...props} page="review" />)
    expect(screen.getByText('技术已掌握')).toBeTruthy()
    expect(screen.getByText('表达待练')).toBeTruthy()
    expect(screen.queryByRole('button', { name: '标记技术已掌握' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: '已能说明' }))
    expect(props.act).toHaveBeenLastCalledWith({ type: 'setExpression', questionId: question.id, mastered: true })
    props.snapshot.review = {
      ...review, pending: false, expression: false, knowledgeMasteredAt: answer.answeredAt,
      expressionMasteredAt: answer.answeredAt,
    }
    rerender(<Panel {...props} />)
    expect((screen.getByRole('button', { name: '已能说明' }) as HTMLButtonElement).disabled).toBe(true)
    fireEvent.click(screen.getByRole('button', { name: '技术会，日语还说不清' }))
    expect(props.act).toHaveBeenLastCalledWith({ type: 'setExpression', questionId: question.id, mastered: false })
  })

  it('filters history by current reason and lets a correct answer return to expression practice', () => {
    const props = panel(answer)
    const first: ReviewRecord = {
      question, answer,
      review: props.snapshot.review,
      stats: props.snapshot.stats,
    }
    const failed = {
      ...first,
      question: { ...question, title: '外部結合', id: 'sql-2' },
      answer: { ...answer, correct: false, optionId: 'both' },
      stats: { ...first.stats, attempts: 5, correct: 2 },
      review: { ...first.review, pending: true, incorrect: true },
    }
    props.snapshot.records = [first, failed]
    render(<Panel {...props} page="review" />)
    expect(screen.queryByText(question.title)).toBeNull()
    const filters = within(screen.getByRole('group', { name: '复习筛选' }))
    fireEvent.click(filters.getByRole('button', { name: /答错/ }))
    expect(screen.getByText('错 3 次')).toBeTruthy()
    fireEvent.click(filters.getByRole('button', { name: /表达待练/ }))
    expect(screen.getByText('暂无待练的表达')).toBeTruthy()
    fireEvent.click(filters.getByRole('button', { name: /历史/ }))
    fireEvent.click(screen.getByText(question.title))
    expect(screen.getByText(answer.explanationJa).closest('details')?.open).toBe(false)
    fireEvent.click(screen.getByText('日文解析'))
    expect(screen.getByText(answer.explanationJa).closest('details')?.open).toBe(true)
    expect(screen.getByText(answer.explanationZh).closest('details')?.open).toBe(false)
    fireEvent.click(screen.getByText('中文解析'))
    expect(screen.getByText(/大于不包含边界/).closest('details')?.open).toBe(true)
    fireEvent.click(screen.getByText('日语参考说法'))
    expect(screen.getByText(answer.referenceJa).closest('details')?.open).toBe(true)
    fireEvent.click(screen.getByText('标记表达待练'))
    expect(props.act).toHaveBeenCalledWith({ type: 'flagExpression', questionId: question.id })
    fireEvent.click(screen.getByText('返回列表'))
    expect(document.activeElement).toBe(screen.getByText(question.title).closest('button'))
    fireEvent.keyDown(screen.getByText(question.title), { key: 'ArrowDown' })
    expect(document.activeElement).toBe(screen.getByText(failed.question.title).closest('button'))
    fireEvent.click(screen.getByText(failed.question.title))
    fireEvent.click(screen.getByText('重新挑战'))
    expect(props.act).toHaveBeenLastCalledWith({ type: 'challenge', questionId: failed.question.id })
  })

  it('can start a question from empty review or move to the next question after answering', () => {
    const props = panel()
    const { rerender } = render(<Panel {...props} page="review" />)
    fireEvent.click(screen.getByRole('button', { name: '来一题' }))
    expect(props.act).toHaveBeenCalledWith({ type: 'begin' })
    const result = panel(answer)
    rerender(<Panel {...result} />)
    fireEvent.click(screen.getByRole('button', { name: '下一题' }))
    expect(result.act).toHaveBeenCalledWith({ type: 'begin' })
  })

  it('preserves code and choice text without rendering a phantom inventory table', () => {
    const props = panel()
    const code = 'while l < r:\n    if a[m] < x: l = m + 1\n    else:        r = m'
    props.snapshot.question = { ...question, sql: code, rows: [] }
    const { rerender } = render(<Panel {...props} />)
    expect(screen.queryByRole('table')).toBeNull()
    expect(screen.getByLabelText('题目资料').textContent).toBe(code)
    fireEvent.click(screen.getByText('中文提示'))
    expect(screen.getByText('中文提示').closest('details')?.open).toBe(true)
    props.snapshot.session = { sessionId: 'next', answer: null }
    props.snapshot.question = { ...question, sql: '', rows: [] }
    rerender(<Panel {...props} />)
    expect(screen.queryByLabelText('题目资料')).toBeNull()
    expect(screen.getByText('中文提示').closest('details')?.open).toBe(false)
  })

  it('preserves the original ten IDs and renders every prompt with unchanged option IDs', async () => {
    type Item = Omit<Snapshot['question'], 'knowledge' | 'source'> & {
      knowledgePoints: string[]
      source: { number: string }
      explanationJa: string
      referenceJa: string
    }
    // 题包只在测试进程中读取，开发服务器不暴露 assets 目录。
    const { readdirSync, readFileSync } = await vi.importActual<{
      readdirSync(path: string): string[]
      readFileSync(path: string, encoding: 'utf8'): string
    }>('node:fs')
    const directory = 'assets/question_banks'
    const items = readdirSync(directory).filter(name => name.endsWith('.json'))
      .map(name => JSON.parse(readFileSync(`${directory}/${name}`, 'utf8')) as Item)
    expect(items).toHaveLength(50)
    const original = [
      'sql.stock.boundary', 'sql.null.predicate', 'sql.join.paid-count', 'sql.having.net-quantity',
      'db.savepoint.stock', 'http.conditional.not-modified', 'network.tcp.framing',
      'cache.aside.stale-write', 'algorithm.binary.lower-bound', 'test.boundary.mutants',
    ]
    expect(items.map(item => item.id).filter(id => original.includes(id)).sort()).toEqual(original.sort())
    for (const item of items) {
      const props = panel()
      props.snapshot.question = {
        ...item, knowledge: item.knowledgePoints[0], source: `EvaMate 原创 · ${item.source.number}`,
      }
      const { unmount } = render(<Panel {...props} />)
      expect(screen.getByText(item.title).lang).toBe('ja')
      expect(screen.getByText(item.prompt).lang).toBe('ja')
      expect(screen.queryByText(item.explanationJa)).toBeNull()
      expect(screen.queryByText(item.referenceJa)).toBeNull()
      if (item.sql) expect(document.querySelector('pre')?.textContent).toBe(item.sql)
      const choices = within(screen.getByRole('group', { name: '选项' })).getAllByRole('button')
      expect(choices).toHaveLength(4)
      for (const [i, choice] of choices.entries()) {
        expect(choice.textContent).toContain(item.options[i].text)
        fireEvent.click(choice)
        expect(props.act).toHaveBeenLastCalledWith({
          type: 'submit', sessionId: 'current', optionId: item.options[i].id,
        })
      }
      unmount()
    }
  }, 15_000)

  it('routes sleep, wake and settings and wraps keyboard focus in both directions', () => {
    const select = vi.fn()
    const { rerender } = render(<Menu select={select} />)
    fireEvent.keyDown(window, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(screen.getByText('来一题'))
    fireEvent.keyDown(window, { key: 'ArrowUp' })
    expect(document.activeElement).toBe(screen.getByText('退出'))
    fireEvent.click(screen.getByText('睡眠'))
    rerender(<Menu select={select} sleeping />)
    fireEvent.click(screen.getByText('唤醒'))
    fireEvent.click(screen.getByText('设置'))
    fireEvent.click(screen.getByText('恢复默认位置'))
    expect(select.mock.calls).toEqual([['sleep'], ['wake'], ['settings'], ['resetPosition']])
  })
})
