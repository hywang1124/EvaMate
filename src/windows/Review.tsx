import { ArrowLeft, ArrowRight, BookMarked, Check, ChevronRight, CircleCheck, RotateCcw } from 'lucide-react'
import { useRef, useState } from 'react'
import { Explanation, Prompt } from '../components/StudyContent'
import { moveButtonFocus } from '../components/focusButtons'
import { Reading } from '../components/Reading'
import { knowledgeDone } from '../components/Diagnosis'
import { setPanelTerm, useDesktop } from '../core/desktop'
import type { Action, ReviewRecord, Snapshot } from '../types/study'

interface ReviewProps {
  records: ReviewRecord[]
  busy: boolean
  act: (action: Action) => Promise<void>
}

const timeFormat = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit',
})

const filters = [
  {
    title: '全部待复习', empty: '暂无待复习的题', match: (r: ReviewRecord) => r.review.pending,
    hint: '答错的题或标记的表达会加入待复习。',
  },
  {
    title: '答错', empty: '暂无待复习的错题', match: (r: ReviewRecord) => r.review.incorrect,
    hint: '到期复习答对或手动标记技术已掌握后，错题会移出这里。',
  },
  {
    title: '表达待练', empty: '暂无待练的表达', match: (r: ReviewRecord) => r.review.expression,
    hint: '答对了也可以标记日语表达待练。',
  },
  {
    title: '已掌握', empty: '暂无已掌握的题', match: (r: ReviewRecord) => knowledgeDone(r.review),
    hint: '完成间隔复习或手动标记技术已掌握后，可以在这里回看。',
  },
  {
    title: '历史', empty: '暂无作答记录', match: () => true,
    hint: '每道题的最近作答和累计次数会保存在这里。',
  },
]

function Reasons({ review }: { review: Snapshot['review'] }) {
  return (
    <div className="ev-reasons">
      {review.incorrect && <span>错题</span>}
      {review.expression && <span>表达待练</span>}
      {knowledgeDone(review) && <span className="ev-mastered"><Check />{review.knowledgeMasteredAt != null ? '技术已掌握' : '已掌握'}</span>}
      {review.expressionMasteredAt != null && <span className="ev-mastered"><Check />已能说明</span>}
    </div>
  )
}

function Stats({ record: { answer, stats } }: { record: ReviewRecord }) {
  return (
    <dl className="ev-stats">
      <div><dt>累计作答</dt><dd>{stats.attempts} 次</dd></div>
      <div><dt>答错</dt><dd>{stats.attempts - stats.correct} 次</dd></div>
      <div><dt>最近作答</dt><dd>{timeFormat.format(answer.answeredAt)} · {answer.correct ? '答对' : '答错'}</dd></div>
    </dl>
  )
}

function Detail({ record, back, busy, act }: Omit<ReviewProps, 'records'> & {
  record: ReviewRecord
  back: () => void
}) {
  const { question, answer, review } = record
  const questionId = question.id
  const prefs = useDesktop(state => state.view?.prefs)
  const terms = useDesktop(state => state.view?.terms)
  return (
    <Reading furigana={!!prefs?.furigana} busy={busy} save={setPanelTerm}
      terms={terms?.filter(term => question.termIds?.includes(term.id)) ?? []}>
      <div className="ev-scroll ev-detail">
        <div className="ev-detail-nav">
          <button type="button" onClick={back}><ArrowLeft />返回列表</button>
          <Reasons review={review} />
        </div>
        <Prompt question={question} />
        <Stats record={record} />
        <Explanation inReview question={question} answer={answer} act={act}
          busy={busy} pendingExpression={review.expression}
          masteredExpression={review.expressionMasteredAt != null}
          mark={() => act({ type: 'flagExpression', questionId })} />
      </div>
      <footer>
        {!knowledgeDone(review) && (
          <button type="button" disabled={busy} onClick={() => act(review.knowledgeMasteredAt === undefined
            ? { type: 'master', questionId }
            : { type: 'setKnowledge', questionId, mastered: true })}>
            <Check />{review.knowledgeMasteredAt === undefined ? '标记已掌握' : '标记技术已掌握'}
          </button>
        )}
        <button type="button" className="ev-primary" disabled={busy}
          onClick={() => act({ type: 'challenge', questionId })}>
          <RotateCcw />重新挑战
        </button>
      </footer>
    </Reading>
  )
}

export default function Review({ records, act, busy }: ReviewProps) {
  const [filter, setFilter] = useState(filters[0])
  const [selected, setSelected] = useState('')
  const previous = useRef<string | null>(null)
  const record = records.find(r => r.question.id === selected)
  const visible = records.filter(filter.match)
  const first = visible[0]
  if (record) {
    return <Detail record={record} act={act} busy={busy} back={() => {
      previous.current = selected
      setSelected('')
    }} />
  }

  return (
    <>
      <div className="ev-filters" role="group" aria-label="复习筛选">
        {filters.map(item => (
          <button type="button" key={item.title} aria-pressed={item === filter}
            ref={button => {
              if (button && item === filter && previous.current && !visible.some(r => r.question.id === previous.current)) {
                previous.current = null
                button.focus({ preventScroll: true })
              }
            }}
            onClick={() => { previous.current = null; setFilter(item) }}>
            {item.title}<span>{records.filter(item.match).length}</span>
          </button>
        ))}
      </div>
      <div className="ev-scroll ev-review" key={filter.title}
        onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
        {first ? visible.map(({ question, answer, stats, review }) => (
          <button type="button" className="ev-record" key={question.id} onClick={() => setSelected(question.id)}
            ref={button => {
              if (button && question.id === previous.current) {
                previous.current = null
                button.focus({ preventScroll: true })
                button.scrollIntoView?.({ block: 'nearest' })
              }
            }}>
            <div className="ev-record-body">
              <div className="ev-record-head">
                <span lang="ja">{question.knowledge}</span>
                <Reasons review={review} />
              </div>
              <strong lang="ja">{question.title}</strong>
              <div className="ev-record-facts">
                <span>{timeFormat.format(answer.answeredAt)}</span>
                <span>{answer.correct ? '最近答对' : '最近答错'}</span>
                <span>错 {stats.attempts - stats.correct} 次</span>
              </div>
            </div>
            <ChevronRight />
          </button>
        )) : (
          <div className="ev-empty" role="status">
            {records.length ? <CircleCheck /> : <BookMarked />}
            <h1>{filter.empty}</h1>
            <p>{filter.hint}</p>
          </div>
        )}
      </div>
      <footer className="ev-review-footer">
        <span>{filter.title} · {visible.length} 题</span>
        {first ? (
          <button type="button" className="ev-primary" disabled={busy}
            onClick={() => act({ type: 'challenge', questionId: first.question.id })}>
            {first.review.pending ? '开始复习' : '重新挑战'}<ArrowRight />
          </button>
        ) : (
          <button type="button" className="ev-primary" disabled={busy} onClick={() => act({ type: 'begin' })}>
            来一题<ArrowRight />
          </button>
        )}
      </footer>
    </>
  )
}
