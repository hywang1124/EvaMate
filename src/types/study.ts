import type { Mode, Origin, Reason } from './learning'

// 与 Rust 线协议一致，未答题的快照不携带答案。
export interface Settings {
  size: 160 | 220 | 280
  theme: 'terminal' | 'night'
  idleAnimation: boolean
  reducedMotion: boolean
  autoSleep: boolean
  companionLines: boolean
}

export interface PetStatus {
  settings: Settings
  sleeping: boolean
  visible: boolean
  studying: boolean
}

export interface Question {
  id: string
  category?: string
  difficulty?: number
  termIds?: string[]
  knowledge: string
  source: string
  title: string
  prompt: string
  sql: string
  rows: { id: string; stock: number }[]
  options: { id: string; text: string }[]
  hintZh: string
}

export interface Answer {
  sessionId?: string
  reasons?: Reason[]
  optionId: string
  correct: boolean
  correctOptionId: string
  answeredAt: number
  explanationJa: string
  explanationZh: string
  misconceptionZh: string
  reviewPromptJa: string
  terms: { ja: string; sql: string; zh: string }[]
  referenceJa: string
  referenceZh?: string
  expressionMarked: boolean
}

export interface Snapshot {
  records: ReviewRecord[]
  question: Question
  session: { sessionId: string; answer: Answer | null; origin?: Origin } | null
  review: {
    pending: boolean
    incorrect: boolean
    expression: boolean
    expressionMasteredAt?: number | null
    knowledgeMasteredAt?: number | null
    masteredAt: number | null
  }
  stats: {
    attempts: number
    correct: number
    lastAnsweredAt: number | null
  }
}

export interface ReviewRecord {
  question: Question
  answer: Answer
  review: Snapshot['review']
  stats: Snapshot['stats']
}

export type Action =
  | { type: 'begin' }
  | { type: 'studyNext'; mode: Mode; category?: string | null }
  | { type: 'pick'; questionId: string }
  | { type: 'diagnose'; sessionId: string; reasons: Reason[] }
  | { type: 'setExpression' | 'setKnowledge'; questionId: string; mastered: boolean }
  | { type: 'challenge'; questionId: string }
  | { type: 'flagExpression'; questionId: string }
  | { type: 'submit'; sessionId: string; optionId: string }
  | { type: 'retry'; sessionId: string }
  | { type: 'markExpression'; sessionId: string }
  | { type: 'master'; questionId: string }
