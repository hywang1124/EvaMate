import {
  ArrowRight, BookOpenText, CalendarDays, ChartNoAxesCombined, CircleAlert, Languages,
  RefreshCw, RotateCw, Settings2, Sun, type LucideIcon,
} from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Brand } from '../components/Brand'
import { moveButtonFocus } from '../components/focusButtons'
import { stopSpeech } from '../components/Speech'
import { useClickGuard } from '../components/useClickGuard'
import useHub from '../core/hub'
import type { Hub } from '../types/learning'
import { Bank } from './dashboard/Bank'
import { Glossary } from './dashboard/Glossary'
import { Practice, type Running } from './dashboard/Practice'
import { Progress } from './dashboard/Progress'
import { ReviewCenter } from './dashboard/ReviewCenter'
import { SettingsPage } from './dashboard/SettingsPage'
import { Today } from './dashboard/Today'
import { dateLabel, isDue, pages, type Group, type Page, type Plan } from './dashboard/views'
import './panel.css'
import './dashboard/dashboard.css'
import './dashboard/today.css'
import './dashboard/library.css'
import './dashboard/settings.css'

const icons: Record<Page, LucideIcon> = {
  today: Sun, bank: BookOpenText, review: RefreshCw, words: Languages,
  metrics: ChartNoAxesCombined, settings: Settings2,
}

function ReplaceQuestion({ data, change, resume, cancel }: {
  data: Hub
  change: () => void
  resume: () => void
  cancel: () => void
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const node = ref.current
    if (!node) return
    if (node.showModal) node.showModal()
    else node.open = true
    return () => node.close?.()
  }, [])
  return (
    <dialog className="hub-confirm" ref={ref} aria-label="有一道题尚未作答"
      onCancel={event => { event.preventDefault(); cancel() }}>
      <h2>有一道题尚未作答</h2>
      <p lang="ja">{data.snapshot.question.title}</p>
      <small>换题会结束当前会话，不计入作答历史。</small>
      <div className="hub-inline">
        <button className="hub-link" type="button" onClick={cancel}>取消</button>
        <button className="hub-alt" type="button" onClick={resume}>继续原题</button>
        <button className="hub-primary" type="button" onClick={change}>换到这题</button>
      </div>
    </dialog>
  )
}

function DashboardContent({ data }: { data: Hub }) {
  const { busy, act } = useHub()
  const [{ page, group, sessionId }, select] = useState<{ page: Page; group: Group; sessionId?: string }>({
    page: 'today', group: 'due',
  })
  const [run, show] = useState<Running>()
  const [replace, confirm] = useState<Plan>()
  const scroll = useRef<HTMLDivElement>(null)
  const previous = useRef<HTMLElement | null>(null)
  const { metrics, snapshot, prefs } = data
  const active = snapshot.session && !snapshot.session.answer
  const due = data.cards.filter(card => isDue(card, metrics.today)).length

  function go(next: Page, group: Group = 'due', sessionId?: string) {
    void stopSpeech()
    select({ page: next, group, sessionId })
    show(undefined)
    confirm(undefined)
    previous.current = null
  }

  function back() {
    void stopSpeech()
    show(undefined)
  }

  useLayoutEffect(() => {
    if (scroll.current) scroll.current.scrollTop = 0
  }, [page])

  useLayoutEffect(() => {
    if (!run && previous.current?.isConnected) {
      previous.current.focus({ preventScroll: true })
      previous.current = null
    }
  }, [run])

  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (event.key !== 'Escape' || event.defaultPrevented || event.repeat || event.isComposing) return
      if (replace) confirm(undefined)
      else if (run) back()
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [run, replace])

  async function start(plan: Plan, retry?: string, confirmed = false) {
    if (useHub.getState().busy) return
    if (!run && !replace && document.activeElement instanceof HTMLElement) previous.current = document.activeElement
    confirmed && confirm(undefined)
    if (plan.kind === 'speak') {
      void stopSpeech()
      show({ plan })
      return
    }
    const id = plan.kind === 'pick' ? plan.ids[plan.step ?? 0] : undefined
    if (active && !retry && !confirmed) {
      if (id && id !== snapshot.question.id) {
        confirm(plan)
        return
      }
      show({ plan, sessionId: snapshot.session?.sessionId })
      return
    }
    if (retry) await act({ type: 'retry', sessionId: retry })
    else if (plan.kind === 'queue') await act({ type: 'studyNext', mode: plan.mode, category: plan.category })
    else if (id) await act({ type: 'pick', questionId: id })
    const { data: next, error } = useHub.getState()
    const sessionId = next?.snapshot.session?.sessionId
    if (!error && sessionId && (!id || next?.snapshot.question.id === id)) show({ plan, sessionId })
  }

  function resume() {
    confirm(undefined)
    void start({ kind: 'queue', mode: prefs.mode })
  }

  const props = { data, go, open: (plan: Plan) => void start(plan) }
  return (
    <div className="hub-layout">
      <aside className="hub-rail">
        <Brand />
        <nav aria-label="学习中心" onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
          {(Object.keys(pages) as Page[]).map(tab => {
            const Icon = icons[tab]
            return (
              <button type="button" key={tab} title={pages[tab]} aria-label={pages[tab]}
                aria-current={page === tab ? 'page' : undefined} onClick={() => go(tab)}>
                <Icon /><span>{pages[tab]}</span>{tab === 'review' && due > 0 && <small>{due}</small>}
              </button>
            )
          })}
        </nav>
        <div className="hub-local"><i />本地学习<span>v{data.versionName}</span></div>
      </aside>
      <main className="hub-main" aria-busy={busy}>
        <div className="hub-page" hidden={!!run}>
          <div className="hub-page-head">
            <h1>{pages[page]}</h1>
            {page === 'today' ? <span><CalendarDays />{dateLabel(metrics.today)}</span> :
              <span>今日完成 <b>{metrics.completed} / {prefs.goal}</b></span>}
            {active && page !== 'today' && <button type="button" className="hub-link" disabled={busy}
              onClick={resume}>继续作答<ArrowRight /></button>}
          </div>
          <div className="hub-scroll" ref={scroll}>
            <div className="hub-content" key={page}>
              {page === 'today' && <Today {...props} />}
              {page === 'bank' && <Bank {...props} />}
              {page === 'review' && <ReviewCenter {...props} initial={group} sessionId={sessionId} key={sessionId ?? group} />}
              {page === 'words' && <Glossary {...props} initial={group === 'mastered' ? 'mastered' : 'all'} key={group} />}
              {page === 'metrics' && <Progress {...props} />}
              {page === 'settings' && <SettingsPage data={data} />}
            </div>
          </div>
        </div>
        {run && <Practice {...run} data={data} close={back} start={start} />}
        {replace && <ReplaceQuestion data={data} change={() => void start(replace, undefined, true)}
          resume={resume} cancel={() => confirm(undefined)} />}
      </main>
    </div>
  )
}

export default function Dashboard() {
  const { data, error, refresh, busy } = useHub()
  const guard = useClickGuard()
  return (
    <div className="hub" onClickCapture={guard}>
      {data ? <DashboardContent data={data} /> :
        <div className="hub-loading" role="status"><Brand />{error ? '学习记录暂时无法载入' : '正在载入学习中心…'}</div>}
      {error && (
        <div className="hub-error" role="alert">
          <CircleAlert /><span>{error}</span>
          <button type="button" className="hub-alt" disabled={busy} onClick={refresh}><RotateCw />重新加载</button>
        </div>
      )}
    </div>
  )
}
