import { CalendarClock, Check, CircleAlert, CircleCheck, RotateCcw } from 'lucide-react'
import { origins } from '../../components/Diagnosis'
import { Reading } from '../../components/Reading'
import { Disclosure, Explanation, Prompt } from '../../components/StudyContent'
import useHub from '../../core/hub'
import type { Card, Hub, Origin } from '../../types/learning'
import type { Answer } from '../../types/study'
import { isDue, phases, timestamp } from './views'

export function KnowledgeButton({ card }: { card: Card }) {
  const { busy, act } = useHub()
  const mastered = card.phase === 'mastered'
  return (
    <button type="button" className="hub-alt" disabled={busy} onClick={() => act({
      type: 'setKnowledge', questionId: card.question.id, mastered: !mastered,
    })}>
      {mastered ? <><RotateCcw />重新加入复习</> : <><Check />标记已掌握</>}
    </button>
  )
}

export function AnswerContent({ data, card, answer, origin, detail = false }: {
  data: Hub
  card: Card
  answer: Answer
  origin?: Origin
  detail?: boolean
}) {
  const { busy, act, term: save } = useHub()
  const { question } = card
  const terms = data.terms.filter(term => question.termIds.includes(term.id))
  return (
    <Reading terms={terms} furigana={data.prefs.furigana} busy={busy} save={save}>
      <div className="hub-answer">
        <div className="hub-answer-main">
          <div role="status" className={answer.correct ? 'ev-pass' : 'ev-miss'}>
            {answer.correct ? <CircleCheck /> : <CircleAlert />}
            <h2>{answer.correct ? '回答正确' : '回答有误'}</h2>
            <span>{origin && `${origins[origin]} · `}{timestamp(answer.answeredAt)}</span>
          </div>
          <Explanation question={question} answer={answer} busy={busy} act={act}
            pendingExpression={!!card.expressionDue} masteredExpression={card.expressionMasteredAt != null}
            mark={() => act({ type: 'setExpression', questionId: question.id, mastered: false })} />
          <Disclosure label="回看题目"><Prompt question={question} /></Disclosure>
        </div>
        <aside>
          <h3 lang="ja">{question.title}</h3>
          <small lang="ja">{question.knowledge}</small>
          <div className="hub-due">
            <CalendarClock />
            <div>
              <b>{card.due ? (isDue(card, data.metrics.today) ? '已到期' : '下次复习') : phases[card.phase]}</b>
              <span>{card.due ?? (card.masteredAt != null ? timestamp(card.masteredAt) : '暂无安排')}</span>
            </div>
          </div>
          <dl>
            <div><dt>技术状态</dt><dd data-phase={card.phase}>{phases[card.phase]}</dd></div>
            {card.due && <div><dt>复习阶段</dt><dd>第 {card.stage + 1} 轮</dd></div>}
            <div><dt>累计作答</dt><dd>{card.attempts} 次</dd></div>
            <div><dt>答错</dt><dd>{card.attempts - card.correct} 次</dd></div>
            <div><dt>连续答对</dt><dd>{card.streak} 次</dd></div>
            {detail && <>
              <div><dt>最近结果</dt><dd>{card.lastCorrect ? '答对' : '答错'}</dd></div>
              <div><dt>最近作答</dt><dd>{timestamp(card.lastAt)}</dd></div>
            </>}
            <div><dt>表达</dt><dd>{card.expressionDue ? '待练' : card.expressionMasteredAt != null ? '已能说明' : '未标记'}</dd></div>
            {card.expressionDue && <div><dt>表达复习</dt><dd>{card.expressionDue}</dd></div>}
          </dl>
          <KnowledgeButton card={card} />
          <small>技术掌握和日语表达分别记录。</small>
        </aside>
      </div>
    </Reading>
  )
}
