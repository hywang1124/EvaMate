import { ArrowRight, CalendarDays, ChevronRight, Clock3, MessagesSquare, PlusCircle, RefreshCw, type LucideIcon } from 'lucide-react'
import { useState } from 'react'
import useHub from '../../core/hub'
import type { Mode } from '../../types/learning'
import { Select } from './Controls'
import { Trend } from './Trend'
import { byDue, countdown, isDue, modes, questionIds, timestamp, type Desk } from './views'

function Gauge({ goal, count }: { goal: number; count: number }) {
  const progress = Math.min(count / goal, 1)
  return (
    <div className="hub-gauge" data-done={count >= goal} role="img" aria-label={`今日已完成 ${count} 题，目标 ${goal} 题`}>
      <svg viewBox="0 0 120 120" aria-hidden>
        <circle cx="60" cy="60" r="52" pathLength={100} />
        <circle cx="60" cy="60" r="52" pathLength={100} strokeDasharray={`${progress * 100} 100`} />
      </svg>
      <div><strong>{count}</strong><span> / {goal}</span></div>
      <small>今日完成</small>
    </div>
  )
}

function Task({ icon: Icon, title, note, amount, choose }: {
  icon: LucideIcon
  title: string
  note: string
  amount: number
  choose: () => void
}) {
  return (
    <button type="button" onClick={choose} className="hub-task">
      <Icon />
      <div><strong>{title}</strong><small>{note}</small></div>
      <b>{amount}</b>
      <ChevronRight />
    </button>
  )
}

export function Today({ data, go, open }: Desk) {
  const { cards, snapshot, prefs, metrics, history, examDays } = data
  const busy = useHub(s => s.busy)
  const [choice, choose] = useState<Mode>()
  const mode = choice ?? prefs.mode
  const due = cards.filter(card => isDue(card, metrics.today)).sort(byDue)
  const pending = cards.filter(card => card.due).sort(byDue)
  const remaining = cards.filter(card => !card.attempts).length
  const expression = cards.filter(card => card.expressionDue)
  const latest = history[0]
  const recent = latest && cards.find(card => card.question.id === latest.questionId)
  const active = snapshot.session && !snapshot.session.answer
  const done = metrics.completed >= prefs.goal
  const empty = !active && (mode === 'review' && !pending.length || mode === 'new' && !remaining)
  const greeting = done ? '今日の目標を達成しました。' : active ? '続きから始めましょう。' :
    due.length && mode !== 'new' ? '前回の内容を振り返りましょう。' :
      metrics.completed ? 'もう一問、解いてみましょう。' : 'まずは一問、解いてみましょう。'
  const note = active ? snapshot.question.title :
    mode === 'new' ? `还有 ${remaining} 道新题可练` :
    mode === 'review' ? due.length ? `先复习今天到期的 ${due.length} 题` :
      pending.length ? '今天没有到期题，可以提前练习' : '暂时没有待复习的题' :
        done ? '还可以继续练习，进度会保留。' : '优先复习到期题，再穿插新题。'

  function start() {
    if (empty) return go('bank')
    if (mode === 'review' && !active) {
      return open({ kind: 'pick', ids: questionIds(due.length ? due : pending), title: due.length ? '今日到期' : '提前复习' })
    }
    open({ kind: 'queue', mode })
  }

  return (
    <div className="hub-today">
      <section className="hub-goal">
        <Gauge goal={prefs.goal} count={metrics.completed} />
        <div className="hub-intro">
          <h2 lang="ja">{greeting}</h2>
          <p lang={active ? 'ja' : 'zh-CN'}>{note}</p>
          <div>
            <button type="button" className="hub-primary" disabled={busy} onClick={start}>
              {empty ? '浏览题库' : metrics.attempts || active ? '继续学习' : '开始学习'}<ArrowRight />
            </button>
            {!active && <Select label="本次学习模式" value={mode} change={next => choose(next as Mode)}>
              {Object.entries(modes).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
            </Select>}
          </div>
        </div>
        <button type="button" className="hub-countdown" onClick={() => go('settings')}>
          <span><CalendarDays />考试目标<ChevronRight /></span>
          <strong>{prefs.showCountdown ? countdown(examDays) : '倒计时已隐藏'}</strong>
          <small>{prefs.examName}</small>
          {prefs.examDate && prefs.showCountdown && <small>{prefs.examDate}</small>}
        </button>
      </section>
      <div className="hub-split">
        <section>
          <div className="hub-heading">
            <h2>学习安排</h2>
            <button type="button" className="hub-link" onClick={() => go('bank')}>浏览题库<ChevronRight /></button>
          </div>
          <Task icon={RefreshCw} title="今日到期" amount={due.length} note={due.length ? '包含之前未完成的复习' : '到期后在这里复习'}
            choose={() => go('review', 'due')} />
          <Task icon={PlusCircle} title="今日新题" amount={metrics.newToday}
            note={remaining ? `今日首次作答数 · 还有 ${remaining} 题未学` : '所有题目都已尝试'}
            choose={() => remaining ? open({ kind: 'queue', mode: 'new' }) : go('bank')} />
          <Task icon={MessagesSquare} title="表达待练" amount={expression.length} note="用日语解释技术判断"
            choose={() => go('review', 'speak')} />
        </section>
        <section>
          <div className="hub-heading">
            <h2>近 7 天</h2>
            <button type="button" className="hub-link" onClick={() => go('metrics')}>查看记录<ChevronRight /></button>
          </div>
          <Trend trend={metrics.trend} days={7} />
          <div className="hub-streak">连续学习<strong>{metrics.streak} 天</strong><small>同一题每天只计一次</small></div>
        </section>
      </div>
      <div className="hub-heading">
        <h2>最近作答</h2>
        <button type="button" className="hub-link" onClick={() => go('review', 'history')}>全部历史<ChevronRight /></button>
      </div>
      {recent ? (
        <button type="button" className="hub-recent" onClick={() => go('review', 'history', latest.answer.sessionId)}>
          <span data-right={latest.answer.correct}>{latest.answer.correct ? '答对' : '答错'}</span>
          <b lang="ja">{recent.question.title}</b>
          <small>{timestamp(latest.answer.answeredAt)}</small><ChevronRight />
        </button>
      ) : <p className="hub-none"><Clock3 />完成第一题后，可以在这里回看解析与自评。</p>}
    </div>
  )
}
