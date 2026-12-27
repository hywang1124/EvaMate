import {
  Bookmark, BookmarkCheck, ChevronDown, Languages, MessageSquareText, NotebookText,
  type LucideIcon,
} from 'lucide-react'
import type { ReactNode } from 'react'
import type { Action, Answer, Question } from '../types/study'
import { QuestionData } from './QuestionData'
import { Diagnosis } from './Diagnosis'
import { Japanese, KeyTerms } from './Reading'
import { Speech } from './Speech'

export function Disclosure({ label, icon: Icon = Languages, children }: {
  label: string
  icon?: LucideIcon
  children: ReactNode
}) {
  return (
    <details className="ev-disclosure" onToggle={({ currentTarget }) => {
      if (currentTarget.open) currentTarget.scrollIntoView?.({ block: 'nearest' })
    }}>
      <summary><Icon />{label}<ChevronDown /></summary>
      {children}
    </details>
  )
}

export function Prompt({ question }: { question: Question }) {
  return (
    <>
      <div className="ev-meta">
        <span lang="ja">{question.knowledge}</span>
        <Speech label="朗读题干" text={question.prompt} />
        <span>{question.source}</span>
      </div>
      <h1 lang="ja"><Japanese text={question.title} /></h1>
      <p className="ev-prompt" lang="ja"><Japanese text={question.prompt} /></p>
      <QuestionData question={question} />
    </>
  )
}

export function choiceLabel(index: number) {
  return index < 0 ? '–' : String.fromCharCode(65 + index)
}

export function ChoiceText({ text }: { text: string }) {
  if (!text) return <span>旧版选项</span>
  // SQL 条件中的两个单引号要能和一个双引号明确区分。
  return /^[\x20-\x7e]+$/.test(text) && /[=<>_]/.test(text)
    ? <code className="ev-condition">{text}</code> : <span lang="ja">{text}</span>
}

function JapaneseAnswer({ question, answer }: { question: Question; answer: Answer }) {
  const selected = question.options.findIndex(({ id }) => id === answer.optionId)
  const right = question.options.findIndex(({ id }) => id === answer.correctOptionId)
  return (
    <>
      <div className="ev-answer-key">
        {!answer.correct && (
          <div>你的选择 <b>{choiceLabel(selected)}</b><ChoiceText text={question.options[selected]?.text} /></div>
        )}
        <div>{answer.correct ? '你的选择 · 正确' : '正确答案'} <b>{choiceLabel(right)}</b><strong><ChoiceText text={question.options[right]?.text} /></strong></div>
      </div>
      <p lang="ja"><Japanese text={answer.explanationJa} /></p>
      <dl className="ev-terms">
        {answer.terms.map(({ ja, sql }) => (
          <div key={ja}><dt lang="ja">{ja}</dt><dd>{sql}</dd></div>
        ))}
      </dl>
    </>
  )
}

interface ExplanationProps {
  question: Question
  answer: Answer
  busy: boolean
  pendingExpression: boolean
  mark: () => void
  inReview?: boolean
  act: (action: Action) => Promise<void>
  masteredExpression?: boolean
}

export function Reference({ answer }: { answer: Answer }) {
  return (
    <Disclosure label="日语参考说法" icon={MessageSquareText}>
      <p lang="ja"><Japanese text={answer.referenceJa} /></p>
      <Speech label="朗读参考说法" text={answer.referenceJa} />
      {answer.referenceZh && <p>{answer.referenceZh}</p>}
    </Disclosure>
  )
}

export function Explanation({ question, answer, busy, pendingExpression, mark, inReview, act, masteredExpression }: ExplanationProps) {
  const ja = <JapaneseAnswer question={question} answer={answer} />
  return (
    <>
      {inReview ? <Disclosure label="日文解析" icon={NotebookText}>{ja}</Disclosure> : ja}
      <Disclosure label="中文解析">
        <p>{answer.explanationZh}</p>
        <p><b>常见误解</b>　{answer.misconceptionZh}</p>
        <dl>
          {answer.terms.map(({ ja, zh }) => (
            <div key={ja}><dt lang="ja">{ja}</dt><dd>{zh}</dd></div>
          ))}
        </dl>
      </Disclosure>
      <KeyTerms />
      <Diagnosis answer={answer} act={act} busy={busy} />
      <section className="ev-expression">
        <h2><MessageSquareText />表达练习</h2>
        <p lang="ja">{answer.reviewPromptJa}</p>
        <Reference answer={answer} />
        <div className="ev-expression-actions">
          <button className="ev-mark" type="button" data-marked={pendingExpression}
            disabled={busy || pendingExpression} onClick={mark}>
            {pendingExpression ? <BookmarkCheck /> : <Bookmark />}
            {pendingExpression ? '已加入表达复习' : inReview ? '标记表达待练' : '技术会，日语还说不清'}
          </button>
          {answer.sessionId && (
            <button className="ev-mark" type="button" data-marked={masteredExpression} disabled={busy || masteredExpression}
              onClick={() => act({ type: 'setExpression', questionId: question.id, mastered: true })}>
              {masteredExpression ? <><BookmarkCheck />已能说明</> : '已能说明'}
            </button>
          )}
        </div>
      </section>
    </>
  )
}
