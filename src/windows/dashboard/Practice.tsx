import { ArrowLeft, ArrowRight, Check, Languages, MessagesSquare, RotateCcw } from 'lucide-react'
import { useLayoutEffect, useRef } from 'react'
import { QuestionBody } from '../../components/QuestionBody'
import { Reading } from '../../components/Reading'
import { Prompt, Reference } from '../../components/StudyContent'
import useHub from '../../core/hub'
import type { Hub } from '../../types/learning'
import { AnswerContent } from './AnswerContent'
import { Empty } from './Controls'
import { modes, type Plan } from './views'

export interface Running {
  plan: Plan
  sessionId?: string
}

interface PracticeProps extends Running {
  data: Hub
  close: () => void
  start: (plan: Plan, retry?: string) => void
}

function ExpressionPractice({ data, id }: { data: Hub; id: string }) {
  const { busy, act, term: save } = useHub()
  const card = data.cards.find(c => c.question.id === id)
  const latest = data.snapshot.records.find(record => record.question.id === id)
  if (!latest || !card) return <Empty title="缺少表达练习资料" text="请先完成这道技术题。" />
  const { question, answer } = latest
  const mastered = card.expressionMasteredAt != null
  return (
    <div className="hub-expression">
      <Reading terms={data.terms.filter(t => card.question.termIds.includes(t.id))}
        busy={busy} save={save} furigana={data.prefs.furigana}>
        <Prompt question={question} />
        <section>
          <div className="hub-heading"><h2><MessagesSquare />表达复习</h2><span>不改变技术作答记录</span></div>
          <p lang="ja">{answer.reviewPromptJa}</p>
          <small>先试着口头说明，再展开参考说法。</small>
          <Reference answer={answer} />
          <div className="hub-inline">
            <button type="button" className="hub-alt" disabled={busy || !!card.expressionDue}
              onClick={() => act({ type: 'setExpression', questionId: id, mastered: false })}>
              {card.expressionDue ? '已加入表达复习' : '标记表达待练'}
            </button>
            <button type="button" className="hub-primary" disabled={busy || mastered}
              onClick={() => act({ type: 'setExpression', questionId: id, mastered: true })}>
              <Check />已能说明
            </button>
          </div>
        </section>
      </Reading>
    </div>
  )
}

export function Practice({ plan, sessionId, data, close, start }: PracticeProps) {
  const { busy, act, term: save, save: savePrefs } = useHub()
  const { snapshot, prefs } = data
  const { session, question } = snapshot
  const card = data.cards.find(c => c.question.id === question.id)
  const answer = session?.answer
  const current = session && session.sessionId === sessionId
  const step = plan.kind === 'queue' ? 0 : (plan.step ?? 0)
  const next = plan.kind === 'queue' ? plan :
    step + 1 < plan.ids.length ? { ...plan, step: step + 1 } : null
  const showNext = next && (plan.kind !== 'queue' || plan.mode !== 'new' || data.cards.some(c => !c.attempts))
  const root = useRef<HTMLDivElement>(null)
  const screen = `${sessionId}-${step}-${!!answer}`
  useLayoutEffect(() => {
    if (!root.current) return
    root.current.scrollTop = 0
    root.current.focus({ preventScroll: true })
  }, [screen])

  return (
    <section className="hub-practice">
      <div className="hub-practice-head">
        <button type="button" className="hub-link" onClick={close} title="返回（Esc）"><ArrowLeft />返回</button>
        <div>{plan.kind === 'queue' ? modes[plan.mode] : <>{plan.title}<small>{step + 1} / {plan.ids.length}</small></>}</div>
        <button type="button" className="hub-alt" aria-pressed={prefs.furigana} disabled={busy}
          onClick={() => savePrefs({ ...prefs, furigana: !prefs.furigana })}>
          <Languages />{prefs.furigana ? '关闭假名' : '显示假名'}
        </button>
      </div>
      <div className="hub-scroll" ref={root} tabIndex={-1}>
        <div className="hub-reading" key={screen}>
          {plan.kind === 'speak' ? <ExpressionPractice data={data} id={plan.ids[step]} /> :
            !card || !current ? (
              <Empty title="题目已在另一窗口切换" text="可以继续当前题目，或返回列表。">
                <button type="button" className="hub-primary" disabled={busy}
                  onClick={() => start({ kind: 'queue', mode: 'mixed' })}>继续当前题目</button>
              </Empty>
            ) : answer ?
              <AnswerContent data={data} card={card} answer={answer} origin={session.origin} /> : (
                <div className="hub-quiz">
                  <Reading terms={data.terms.filter(term => card.question.termIds.includes(term.id))}
                    busy={busy} save={save} furigana={prefs.furigana}>
                    <QuestionBody snapshot={snapshot} busy={busy} act={act} />
                  </Reading>
                </div>
              )}
        </div>
      </div>
      {(plan.kind === 'speak' || (current && answer)) && (
        <div className="hub-practice-foot">
          {plan.kind !== 'speak' && (
            <button type="button" className="hub-alt" disabled={busy} onClick={() => start(plan, sessionId)}>
              <RotateCcw />重新挑战
            </button>
          )}
          <button type="button" className={showNext ? 'hub-alt' : 'hub-primary'} onClick={close}>
            <Check />完成
          </button>
          {next && showNext && (
            <button type="button" className="hub-primary" disabled={busy} onClick={() => start(next)}>
              {plan.kind === 'speak' ? '下一条表达' : '下一题'}<ArrowRight />
            </button>
          )}
        </div>
      )}
    </section>
  )
}
