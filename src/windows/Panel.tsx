import { ArrowRight, BookMarked, Check, CircleAlert, CircleCheck, RotateCcw } from 'lucide-react'
import { PanelHeader } from '../components/PanelHeader'
import { setPanelTerm, useDesktop } from '../core/desktop'
import { Disclosure, Explanation, Prompt } from '../components/StudyContent'
import { QuestionBody } from '../components/QuestionBody'
import { Reading } from '../components/Reading'
import { useClickGuard } from '../components/useClickGuard'
import { knowledgeDone } from '../components/Diagnosis'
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

function Result({ snapshot: { question, review }, act, close, busy, answer, sessionId }:
  PanelProps & { answer: Answer; sessionId: string }) {
  const canMaster = answer.correct && review.incorrect && !knowledgeDone(review)
  return (
    <>
      <div className="ev-scroll ev-result">
        <div className={answer.correct ? 'ev-pass' : 'ev-miss'} role="status">
          {answer.correct ? <CircleCheck /> : <CircleAlert />}
          <h1>{answer.correct ? '回答正确' : '回答有误'}</h1>
          {knowledgeDone(review) ? <span>{review.expression ? '技术已掌握 · 表达待练' : '技术已掌握'}</span> :
            review.pending && <span>{canMaster ? '仍待复习' : '已加入待复习'}</span>}
        </div>
        <Disclosure label="回看题目"><Prompt question={question} /></Disclosure>
        <Explanation question={question} answer={answer} busy={busy} pendingExpression={review.expression} act={act}
          masteredExpression={review.expressionMasteredAt != null}
          mark={() => act(review.expressionMasteredAt != null || answer.expressionMarked
            ? { type: 'setExpression', questionId: question.id, mastered: false }
            : { type: 'markExpression', sessionId })} />
      </div>
      <footer>
        <button type="button" disabled={busy} onClick={() => act({ type: 'retry', sessionId })}>
          <RotateCcw />重新挑战
        </button>
        {canMaster && (
          <button type="button" disabled={busy} onClick={() => act({ type: 'setKnowledge', questionId: question.id, mastered: true })}>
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
  const preventClickThrough = useClickGuard()
  const prefs = useDesktop(state => state.view?.prefs)
  const terms = useDesktop(state => state.view?.terms)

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
        {page === 'review' ? <Review records={records} act={act} busy={busy} /> : (
          <Reading terms={terms ?? []} furigana={!!prefs?.furigana} busy={busy} save={setPanelTerm}>
            {session?.answer ? (
              <Result {...props} sessionId={session.sessionId} answer={session.answer} />
            ) : <div className="ev-scroll ev-quiz"><QuestionBody {...props} /></div>}
          </Reading>
        )}
      </div>
    </main>
  )
}
