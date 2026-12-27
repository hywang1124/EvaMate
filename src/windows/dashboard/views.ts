import type { Card, Hub, Mode, Phase } from '../../types/learning'

export const pages = {
  today: '今日学习', bank: '题库', review: '复习中心', words: '技术日语', metrics: '学习记录', settings: '设置',
}

export const phases: Record<Phase, string> = {
  new: '未学习', learning: '学习中', reviewing: '复习中', relearning: '重新学习', mastered: '已掌握',
}

export const levels = ['', '基础', '进阶', '挑战']
export const modes: Record<Mode, string> = { mixed: '综合练习', new: '只做新题', review: '只复习' }

export type Page = keyof typeof pages
export type Group = 'due' | 'all' | 'missed' | 'speak' | 'favorite' | 'mastered' | 'history'
export type Plan =
  | { kind: 'queue'; mode: Mode; category?: string }
  | { kind: 'pick' | 'speak'; ids: string[]; title: string; step?: number }

export interface Desk {
  data: Hub
  go: (page: Page, group?: Group, sessionId?: string) => void
  open: (plan: Plan) => void
}

export function questionIds(cards: Card[]) {
  return cards.map(card => card.question.id)
}

export function byDue(a: Card, b: Card) {
  return (a.due ?? '9999-12-31').localeCompare(b.due ?? '9999-12-31')
}

export function isDue(card: Card, today: string) {
  return !!card.due && card.due <= today
}

export function norm(text: string) {
  // 匹配时忽略全半角与假名书写差异，原文仍按词库显示。
  return text.normalize('NFKC').trim().toLowerCase()
    .replace(/[ァ-ヶ]/g, char => String.fromCharCode(char.charCodeAt(0) - 96))
}

export function dateLabel(date: string) {
  const day = new Date(date + 'T12:00:00')
  const weekday = new Intl.DateTimeFormat('zh-CN', { weekday: 'short' }).format(day)
  return `${day.getFullYear()} 年 ${day.getMonth() + 1} 月 ${day.getDate()} 日 · ${weekday}`
}

const shortDate = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit',
})

export function timestamp(at: number | null) {
  return at == null ? '暂无' : shortDate.format(at)
}

export function countdown(days: number | null) {
  if (days === null) return '设置考试日期'
  if (days < 0) return '考试已结束'
  if (days === 0) return '今天考试'
  if (days === 1) return '明天考试'
  return `还有 ${days} 天`
}
