import type { Answer, Question, Settings, Snapshot } from './study'

export type Reason = 'concept' | 'misread' | 'term' | 'guess' | 'expression'
export type Origin = 'new' | 'due' | 'relearn' | 'practice'
export type Mode = 'mixed' | 'new' | 'review'
export type Phase = 'new' | 'learning' | 'reviewing' | 'mastered' | 'relearning'
export type TermState = 'none' | 'pending' | 'mastered'

export interface Term {
  id: string
  ja: string
  kana: string
  en: string
  zh: string
  definitionJa: string
  exampleJa: string
  exampleZh: string
  favorite: boolean
  state: TermState
}

export interface Card {
  question: Required<Question>
  phase: Phase
  stage: number
  due: string | null
  masteredAt: number | null
  attempts: number
  correct: number
  streak: number
  firstAt: number | null
  lastAt: number | null
  lastCorrect: boolean | null
  incorrect: boolean
  reasons: Reason[]
  expressionDue: string | null
  expressionMasteredAt: number | null
}

export interface Entry {
  questionId: string
  revision: number
  origin: Origin
  answer: Required<Answer>
}

export interface Metrics {
  today: string
  completed: number
  newToday: number
  streak: number
  attempts: number
  learned: number
  firstCorrect: number
  dueCorrect: number
  dueAttempts: number
  trend: { date: string; count: number }[]
  reasons: Record<Reason, number>
  weak: { knowledge: string; errors: number }[]
  categories: { category: string; total: number; learned: number; mastered: number }[]
}

export interface Learning {
  cards: Card[]
  history: Entry[]
  metrics: Metrics
  unavailable: number
}

export interface Reminder {
  enabled: boolean
  start: string
  end: string
  quietStart: string
  quietEnd: string
  interval: number
  limit: number
  paused: boolean
  skipDate: string | null
}

export interface Preferences {
  goal: number
  mode: Mode
  furigana: boolean
  examName: string
  examDate: string | null
  showCountdown: boolean
  voiceEnabled: boolean
  voice: string
  rate: number
  reminder: Reminder
}

export interface Hub extends Learning {
  version: number
  settings: Settings
  prefs: Preferences
  terms: Term[]
  snapshot: Snapshot
  examDays: number | null
  voices: string[]
  versionName: string
}
