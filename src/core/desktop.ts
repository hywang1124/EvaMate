import { invoke } from '@tauri-apps/api/core'
import { emitTo } from '@tauri-apps/api/event'
import { create } from 'zustand'
import type { Action, Settings, Snapshot } from '../types/study'
import type { Preferences, Term, TermState } from '../types/learning'

export const defaultSettings: Settings = {
  size: 220, theme: 'terminal', idleAnimation: true, reducedMotion: false,
  autoSleep: true, companionLines: true,
}
export type Intent = 'menu' | 'quiz' | 'review' | 'settings' | 'dashboard' | 'close' | 'hide' | 'exit'
  | 'sleep' | 'wake' | 'autoSleep' | 'resetPosition'
interface View {
  prefs?: Preferences
  terms?: Term[]
  generation: number
  page: 'menu' | 'quiz' | 'review' | 'settings' | null
  snapshot: Snapshot | null
  settings: Settings
  sleeping: boolean
}
export interface Feedback { sessionId: string; correct: boolean }

interface Desktop {
  view: View | null
  busy: boolean
  error: string
  refresh: () => Promise<void>
  act: (action: Action) => Promise<void>
}

// 桌宠不持有面板快照。面板的失焦、关闭动画和菜单点击则绑定到当前代次。
export function navigate(intent: Intent) {
  const generation = useDesktop.getState().view?.generation
  return invoke<void>('navigate', generation === undefined ? { intent } : { intent, generation })
}

export function applyAppearance(settings: Settings) {
  const root = document.documentElement
  root.dataset.theme = settings.theme
  root.dataset.reduced = String(settings.reducedMotion)
}

export async function setPanelTerm(id: string, favorite: boolean, state: TermState) {
  const { view, busy } = useDesktop.getState()
  if (!view || busy) return
  useDesktop.setState({ busy: true, error: '' })
  try {
    const next = await invoke<View>('panel_term', { id, favorite, state, generation: view.generation })
    if (useDesktop.getState().view === view) useDesktop.setState({ view: next, busy: false })
  } catch (error) {
    if (useDesktop.getState().view === view) useDesktop.setState({ error: String(error), busy: false })
  }
}

export async function saveSettings(settings: Settings) {
  const { view, busy } = useDesktop.getState()
  if (!view || busy || view.page !== 'settings') return
  useDesktop.setState({ busy: true, error: '' })
  try {
    const next = await invoke<View>('save_settings', { settings, generation: view.generation })
    if (useDesktop.getState().view === view) useDesktop.setState({ view: next, busy: false })
  } catch (error) {
    if (useDesktop.getState().view === view) useDesktop.setState({ busy: false, error: String(error) })
  }
}

export const useDesktop = create<Desktop>((set, get) => ({
  view: null,
  busy: false,
  error: '',
  async refresh() {
    const before = get().view
    try {
      const view = await invoke<View>('current_view')
      const current = get().view
      if (!current || view.generation > current.generation ||
          (view.generation === current.generation && current === before && !get().busy)) {
        set({ view, error: '', busy: false })
      }
    } catch (error) {
      if (get().view === before && !get().busy) set({ error: String(error) })
    }
  },
  async act(action) {
    const { view: current, busy } = get()
    if (!current || busy) return
    set({ busy: true, error: '' })
    try {
      const view = await invoke<View>('act', { action, generation: current.generation })
      if (get().view !== current) return
      set({ view, busy: false })
      const session = view.snapshot?.session
      if (action.type === 'submit' && session?.answer && action.sessionId === session.sessionId) {
        const feedback: Feedback = { sessionId: session.sessionId, correct: session.answer.correct }
        // 先显示解析，再让角色反馈。新窗口不继承上一次的反馈。
        window.setTimeout(() => {
          const latest = get().view
          if (latest?.generation === view.generation && latest.snapshot?.session?.sessionId === session.sessionId) {
            void emitTo('pet', 'answer-feedback', feedback).catch(console.error)
          }
        }, 350)
      }
    } catch (error) {
      if (get().view === current) set({ busy: false, error: String(error) })
    }
  },
}))
