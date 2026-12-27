import { ArrowRight } from 'lucide-react'
import type { Action, Snapshot } from '../types/study'
import { origins } from './Diagnosis'
import { moveButtonFocus } from './focusButtons'
import { KeyTerms } from './Reading'
import { ChoiceText, choiceLabel, Disclosure, Prompt } from './StudyContent'

export function QuestionBody({ snapshot: { question, session }, act, busy }: {
  snapshot: Snapshot
  act: (action: Action) => Promise<void>
  busy: boolean
}) {
  return (
    <>
      <Prompt question={question} />
      <div className="ev-instructions">
        <span>{session?.origin && `${origins[session.origin]} · `}单选 · 点击作答</span>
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
      <KeyTerms />
    </>
  )
}
