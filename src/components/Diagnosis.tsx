import { Check } from 'lucide-react'
import type { Action, Answer, Snapshot } from '../types/study'
import type { Origin, Reason } from '../types/learning'

export const origins: Record<Origin, string> = {
  new: '新题', due: '到期复习', relearn: '错题重练', practice: '主动练习',
}

export const reasons: Record<Reason, string> = {
  concept: '概念不熟', misread: '题意误读', term: '术语陌生', guess: '猜对了', expression: '日语还说不清',
}

export function knowledgeDone(review: Snapshot['review']) {
  return (review.knowledgeMasteredAt ?? review.masteredAt) != null
}

export function Diagnosis({ answer, act, busy }: {
  answer: Answer
  act: (action: Action) => Promise<void>
  busy: boolean
}) {
  const { sessionId, reasons: chosen = [] } = answer
  if (!sessionId) return null
  return (
    <section className="ev-diagnosis">
      <h2>这次作答<span>可多选 · 自动保存</span></h2>
      <div role="group" aria-label="作答自评">
        {(Object.keys(reasons) as Reason[]).map(key => {
          if (key === 'guess' && !answer.correct) return null
          const active = chosen.includes(key)
          return (
            <button type="button" key={key} aria-pressed={active} disabled={busy}
              onClick={() => act({
                type: 'diagnose', sessionId,
                reasons: active ? chosen.filter(value => value !== key) : [...chosen, key],
              })}>
              {active && <Check />}{reasons[key]}
            </button>
          )
        })}
      </div>
    </section>
  )
}
