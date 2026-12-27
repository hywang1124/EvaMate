import { ArrowRight, BookMarked, Check, CircleAlert, CircleCheck, RotateCcw } from 'lucide-react'
import { useRef, type MouseEvent } from 'react'
import { PanelHeader } from '../components/PanelHeader'
import { moveButtonFocus } from '../components/focusButtons'
import { ChoiceText, choiceLabel, Disclosure, Explanation, Prompt } from '../components/StudyContent'
import type { Action, Answer, Snapshot } from '../types/study'
import Review from './Review'
import './panel.css'

interface PanelProps {
  snapshot: Snapshot
  page: 'quiz' | 'review'
  act: (action: Action) => Promise<void>
  onReview: () => void
  close: () => void
  busy: boolean
}

function Quiz({ snapshot: { question, session }, act, busy }: PanelProps) {
  return (
    <div className="ev-scroll ev-quiz">
      <Prompt question={question} />
      <div className="ev-instructions">
        <span>单选 · 点击作答</span>
        <Disclosure label="中文提示"><p>{question.hintZh}</p></Disclosure>
      </div>
      <div className="ev-options" role="group" aria-label="选项"
        onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
        {question.options.map((option, i) => (
          <button
            type="button"
            lang="ja"
            key={option.id}
            aria-label={`${choiceLabel(i)} ${option.text}`}
            disabled={busy || !session}
            onClick={() => session && act({ type: 'submit', sessionId: session.sessionId, optionId: option.id })}
          >
            <span>{choiceLabel(i)}</span>
            <ChoiceText text={option.text} />
            <ArrowRight />
          </button>
        ))}
      </div>
    </div>
  )
}

function Result({ snapshot: { question, review }, act, close, busy, answer, sessionId }:
  PanelProps & { answer: Answer; sessionId: string }) {
  const canMaster = answer.correct && review.pending && !answer.expressionMarked
  return (
    <>
      <div className="ev-scroll ev-result">
        <div className={answer.correct ? 'ev-pass' : 'ev-miss'} role="status">
          {answer.correct ? <CircleCheck /> : <CircleAlert />}
          <h1>{answer.correct ? '回答正确' : '回答有误'}</h1>
          {review.pending && <span>{canMaster ? '仍待复习' : '已加入待复习'}</span>}
          {review.masteredAt !== null && <span>已掌握</span>}
        </div>
        <Explanation question={question} answer={answer} busy={busy} pendingExpression={review.expression}
          mark={() => act({ type: 'markExpression', sessionId })} />
      </div>
      <footer>
        <button type="button" disabled={busy} onClick={() => act({ type: 'retry', sessionId })}>
          <RotateCcw />重新挑战
        </button>
        {canMaster && (
          <button type="button" disabled={busy} onClick={() => act({ type: 'master', questionId: question.id })}>
            标记已掌握
          </button>
        )}
        <button type="button" className="ev-finish" onClick={close}>完成<Check /></button>
        <button type="button" className="ev-primary" disabled={busy} onClick={() => act({ type: 'begin' })}>
          下一题<ArrowRight />
        </button>
      </footer>
    </>
  )
}

export default function Panel(props: PanelProps) {
  const { snapshot: { session, records }, page, close, busy, act } = props
  const view = page === 'review' ? 'review' : session?.answer ? 'result' : 'question'
  const screenKey = `${view}-${session?.sessionId ?? ''}`
  const lastClick = useRef<{ target: EventTarget; x: number; y: number; time: number } | null>(null)

  // 双击后原控件可能被新题或详情替换，避免第二击误操作新画面。
  function preventClickThrough(event: MouseEvent) {
    if (!event.detail) return
    const { clientX: x, clientY: y, timeStamp: time, target } = event
    const last = lastClick.current
    if (last && last.target instanceof Element && !last.target.isConnected &&
        time - last.time < 450 && Math.hypot(x - last.x, y - last.y) < 5) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    lastClick.current = { target, x, y, time }
  }

  return (
    <main className="ev-panel" aria-busy={busy} onClickCapture={preventClickThrough}>
      <PanelHeader title={page === 'review' ? '待复习' : '技术日语'} close={close}>
        {view === 'result' && (
          <button type="button" disabled={busy} className="ev-shortcut" onClick={props.onReview}>
            <BookMarked />待复习
          </button>
        )}
      </PanelHeader>
      <div className="ev-screen" key={screenKey}>
        {page === 'review' ? <Review records={records} act={act} busy={busy} /> : session?.answer ? (
          <Result {...props} sessionId={session.sessionId} answer={session.answer} />
        ) : <Quiz {...props} />}
      </div>
    </main>
  )
}
