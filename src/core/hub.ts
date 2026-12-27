import { invoke } from '@tauri-apps/api/core'
import { emitTo } from '@tauri-apps/api/event'
import { create } from 'zustand'
import type { Entry, Hub, Preferences, TermState } from '../types/learning'
import type { Action, Settings } from '../types/study'

interface HubStore {
  data: Hub | null
  busy: boolean
  error: string
  refresh: () => Promise<void>
  more: () => Promise<void>
  act: (action: Action) => Promise<void>
  save: (prefs: Preferences) => Promise<void>
  appearance: (settings: Settings) => Promise<void>
  term: (id: string, favorite: boolean, state: TermState) => Promise<void>
}

// 只保存正在显示的快照。变更发生在另一个窗口时，旧回包不能覆盖已确认的版本。
const useHub = create<HubStore>((set, get) => {
  let serial = 0
  let dirty = false

  // 仅在用户已经展开旧历史后补齐可见页，普通刷新始终只读首屏。
  async function keepPages(next: Hub, count: number) {
    while (next.history.length < Math.min(count, next.metrics.attempts)) {
      const page = await invoke<Entry[]>('hub_history', { version: next.version, offset: next.history.length })
      if (!page.length) break
      next.history.push(...page)
    }
  }

  async function refresh(failure = '') {
    if (get().busy) {
      dirty = true
      return
    }
    const ticket = ++serial
    try {
      const data = await invoke<Hub>('hub_view')
      const current = get().data
      if (ticket !== serial || (current && current.version > data.version)) return
      if (current?.version === data.version && current.history.length > data.history.length) {
        data.history = current.history
      } else if (current) {
        await keepPages(data, current.history.length)
        if (ticket !== serial) return
      }
      set({ data, error: failure })
    } catch (error) {
      if (ticket === serial) set({ error: failure || String(error) })
    }
  }

  async function write(command: string, payload: Record<string, unknown>) {
    const { data, busy } = get()
    if (!data || busy) return
    ++serial
    set({ busy: true, error: '' })
    let failure = ''
    try {
      if (command === 'hub_history') {
        const entries = await invoke<Entry[]>(command, { version: data.version, offset: data.history.length })
        set({ data: { ...data, history: [...data.history, ...entries] } })
      } else {
        const next = await invoke<Hub>(command, { ...payload, version: data.version })
        await keepPages(next, data.history.length)
        if (next.version >= data.version) {
          set({ data: next })
          return next
        }
      }
    } catch (error) {
      failure = String(error)
      dirty = true
    } finally {
      set({ busy: false })
      if (dirty) {
        dirty = false
        // 失败提示和补读快照属于同一请求，后续成功的操作会同时使它们失效。
        await refresh(failure)
      }
    }
  }

  return {
    data: null, busy: false, error: '', refresh: () => refresh(),
    more: async () => { await write('hub_history', {}) },
    act: async action => {
      const next = await write('hub_act', { action })
      const session = next?.snapshot.session
      if (action.type === 'submit' && session?.answer && session.sessionId === action.sessionId) {
        const feedback = { sessionId: session.sessionId, correct: session.answer.correct }
        window.setTimeout(() => {
          if (get().data?.snapshot.session?.sessionId === feedback.sessionId) {
            void emitTo('pet', 'answer-feedback', feedback).catch(console.error)
          }
        }, 350)
      }
    },
    save: async prefs => { await write('hub_save', { prefs }) },
    appearance: async settings => { await write('hub_appearance', { settings }) },
    term: async (id, favorite, state) => { await write('hub_term', { id, favorite, state }) },
  }
})

export default useHub
