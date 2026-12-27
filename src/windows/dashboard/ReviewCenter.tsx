import { ArrowLeft, ArrowRight, BookOpenCheck, ChevronRight, MessagesSquare, RotateCcw } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { origins, reasons } from '../../components/Diagnosis'
import { moveButtonFocus } from '../../components/focusButtons'
import useHub from '../../core/hub'
import type { Card, Entry } from '../../types/learning'
import { AnswerContent } from './AnswerContent'
import { Choices, Empty } from './Controls'
import { Glossary } from './Glossary'
import { byDue, isDue, phases, questionIds, timestamp, type Desk, type Group } from './views'

const tabs: Record<Group, string> = {
  due: '今日到期', all: '全部待复习', missed: '错题', speak: '表达待练',
  favorite: '收藏术语', mastered: '已掌握', history: '学习历史',
}
const hints: Record<Group, string> = {
  due: '作答后，需要复习的题目会在到期时出现在这里。', all: '已作答、尚未掌握的技术题会排入复习。',
  missed: '还没有需要重新练习的错题。', speak: '答题后标记「日语还说不清」，在这里单独练习表达。',
  favorite: '在技术日语中收藏术语。', mastered: '完成间隔复习或主动标记掌握后，题目会保留在这里。',
  history: '完成第一题后，可以在这里查看每次作答和修正自评。',
}

function filter(cards: Card[], group: Group, today: string) {
  switch (group) {
    case 'due': return cards.filter(card => isDue(card, today)).sort(byDue)
    case 'all': return cards.filter(card => card.due).sort(byDue)
    case 'missed': return cards.filter(card => card.incorrect).sort(byDue)
    case 'mastered': return cards.filter(card => card.phase === 'mastered')
    case 'speak': return cards.filter(card => card.expressionDue)
      .sort((a, b) => (a.expressionDue ?? '').localeCompare(b.expressionDue ?? ''))
    default: return []
  }
}

interface Selection {
  questionId: string
  sessionId?: string
}

function Row({ card, entry, today, speaking, select }: {
  card: Card
  entry?: Entry
  today: string
  speaking: boolean
  select: (selection: Selection) => void
}) {
  const result = entry ? entry.answer.correct : card.lastCorrect
  const labels = entry ? entry.answer.reasons : card.reasons
  const due = speaking ? card.expressionDue : card.due
  return (
    <button type="button" data-review={entry?.answer.sessionId ?? card.question.id} className="hub-review-row"
      onClick={() => select({ questionId: card.question.id, sessionId: entry?.answer.sessionId })}>
      <div>
        <strong lang="ja">{card.question.title}</strong>
        <small lang="ja">{card.question.knowledge}</small>
        {labels.length > 0 && <small>{labels.map(reason => reasons[reason]).join(' · ')}</small>}
      </div>
      <div>
        <span data-right={result}>{entry ? '' : '上次'}{result ? '答对' : '答错'}</span>
        <small>{entry ? origins[entry.origin] : `错 ${card.attempts - card.correct} 次`}</small>
      </div>
      <div>
        <span>{entry ? `题目版本 ${entry.revision}` : speaking ? '表达待练' : phases[card.phase]}</span>
        <small>{entry ? timestamp(entry.answer.answeredAt) : due ?
          `${due <= today ? '已到期' : '复习'} · ${due}` : timestamp(card.lastAt)}</small>
      </div>
      <ChevronRight />
    </button>
  )
}

export function ReviewCenter(props: Desk & { initial: Group; sessionId?: string }) {
  const { data, initial, sessionId, open, go } = props
  const { busy, more } = useHub()
  const [group, change] = useState<Group>(initial)
  const [selected, select] = useState<Selection | undefined>(() => {
    if (initial !== 'history' || !sessionId) return
    const match = data.history.find(item => item.answer.sessionId === sessionId)
    return match && { questionId: match.questionId, sessionId }
  })
  const focus = useRef<string | undefined>(undefined)
  const detail = useRef<HTMLElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const visible = filter(data.cards, group, data.metrics.today)
  const history = group === 'history'
  const speaking = group === 'speak'
  const early = group === 'due' && !visible.length && data.cards.some(c => c.due)
  const count = history ? data.metrics.attempts : visible.length
  const card = data.cards.find(c => c.question.id === selected?.questionId)
  const entry = selected?.sessionId && data.history.find(e => e.answer.sessionId === selected.sessionId)
  const latest = card && data.snapshot.records.find(record => record.question.id === card.question.id)
  const answer = entry ? entry.answer : !selected?.sessionId && latest?.answer

  function back() {
    focus.current = selected?.sessionId ?? selected?.questionId
    select(undefined)
  }

  useEffect(() => {
    if (selected) {
      detail.current?.focus({ preventScroll: true })
      detail.current?.scrollIntoView?.({ block: 'start' })
      return
    }
    if (!focus.current) return
    const target = Array.from(list.current?.querySelectorAll<HTMLButtonElement>('[data-review]') ?? [])
      .find(button => button.dataset.review === focus.current)
    const button = target ?? list.current?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')
    button?.focus({ preventScroll: true })
    button?.scrollIntoView?.({ block: 'nearest' })
    focus.current = undefined
  }, [selected])

  if (selected) {
    return (
      <section className="hub-review-detail" tabIndex={-1} ref={detail}
        onKeyDown={event => { if (event.key === 'Escape' && !event.defaultPrevented) back() }}>
        <div className="hub-heading">
          <button type="button" className="hub-link" onClick={back}><ArrowLeft />返回{tabs[group]}</button>
          {card && <div>
            <button type="button" className="hub-alt" disabled={busy}
              onClick={() => open({ kind: 'speak', ids: [card.question.id], title: '表达复习' })}>
              <MessagesSquare />练习表达
            </button>
            <button type="button" className="hub-primary" disabled={busy}
              onClick={() => open({ kind: 'pick', ids: [card.question.id], title: '重新挑战' })}>
              <RotateCcw />重新挑战
            </button>
          </div>}
        </div>
        {card && answer ?
          <AnswerContent data={data} card={card} answer={answer} origin={entry ? entry.origin : undefined} detail /> :
          <Empty title="这条记录暂时无法展示" text="返回列表，刷新后重试。" />}
      </section>
    )
  }

  return (
    <div className="hub-review" ref={list}>
      <Choices label="复习分类" value={group} options={tabs} change={change} />
      {group === 'favorite' ? <Glossary {...props} initial="favorite" /> : <>
        <div className="hub-heading">
          <span>{tabs[group]} · {count} {history ? '次' : '题'}</span>
          {!!visible.length && (
            <button type="button" className="hub-primary" disabled={busy}
              onClick={() => open({ kind: speaking ? 'speak' : 'pick', ids: questionIds(visible), title: tabs[group] })}>
              {speaking ? '开始表达练习' : '开始复习'}<ArrowRight />
            </button>
          )}
        </div>
        {history && data.unavailable > 0 && (
          <p className="hub-notice">{data.unavailable} 条旧记录仍保存在本机，当前题包无法展示。</p>
        )}
        {!count ? (
          <Empty title={group === 'due' ? '今天没有到期题' : `暂无${tabs[group]}`}
            text={early ? '可以在「全部待复习」中提前复习。' : hints[group]} icon={BookOpenCheck}>
            {early ?
              <button type="button" className="hub-alt" onClick={() => change('all')}>查看全部待复习</button> :
              <button type="button" className="hub-alt" onClick={() => go('bank')}>浏览题库</button>}
          </Empty>
        ) : (
          <div className="hub-review-list" role="group" aria-label={tabs[group]}
            onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
            {history ? data.history.map(entry => {
              const item = data.cards.find(c => c.question.id === entry.questionId)
              return item && <Row key={entry.answer.sessionId} card={item} entry={entry}
                today={data.metrics.today} speaking={false} select={select} />
            }) : visible.map(item => <Row key={item.question.id} card={item} today={data.metrics.today}
              speaking={speaking} select={select} />)}
            {history && data.history.length < count &&
              <button type="button" className="hub-alt hub-more" disabled={busy} onClick={more}>加载更多记录</button>}
          </div>
        )}
      </>}
    </div>
  )
}
