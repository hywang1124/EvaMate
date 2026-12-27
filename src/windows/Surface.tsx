import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useCallback, useEffect, useLayoutEffect, useRef } from 'react'
import { navigate, useDesktop, type Intent } from '../core/desktop'
import Menu from './Menu'
import Panel from './Panel'
import Preferences from './Preferences'

function report(error: unknown) {
  useDesktop.setState({ error: String(error) })
}

function open(intent: Intent) {
  void navigate(intent).catch(report)
}

export default function Surface() {
  const { view, refresh, act, busy, error } = useDesktop()
  const surface = useRef<HTMLDivElement>(null)
  const closing = useRef<Animation | null>(null)
  const generation = view?.generation
  const close = useCallback(() => {
    if (closing.current) return
    const current = useDesktop.getState().view
    const node = surface.current
    if (!node?.animate || current?.settings.reducedMotion ||
        window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
      open('close')
      return
    }
    const fade = node.animate([{ opacity: 1 }, { opacity: .45, transform: 'translateY(3px)' }],
      { duration: 78, easing: 'ease-in', fill: 'forwards' })
    closing.current = fade
    fade.onfinish = () => {
      if (useDesktop.getState().view?.generation === current?.generation) {
        void navigate('close').catch(error => {
          fade.cancel()
          closing.current = null
          report(error)
        })
      }
    }
  }, [])

  useEffect(() => {
    // 短时间内继续复用同一 WebView，闲置后释放。会话和设置始终保留在 Rust。
    if (view?.page !== null) return
    const timer = window.setTimeout(() => {
      void invoke('release_panel', { generation }).catch(console.error)
    }, 60_000)
    return () => window.clearTimeout(timer)
  }, [generation, view?.page])

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.repeat && !event.defaultPrevented) close()
    }
    window.addEventListener('keydown', onKey)
    const subscription = listen('view-changed', refresh)
    void subscription.then(refresh).catch(report)
    return () => {
      window.removeEventListener('keydown', onKey)
      void subscription.then(off => off()).catch(console.error)
    }
  }, [close, refresh])

  // 原生菜单与 WebView 切换焦点时会短暂失焦，等焦点稳定后再决定是否关闭。
  useEffect(() => {
    if (view?.page !== 'menu') return
    let timer: number | undefined
    const blur = () => {
      window.clearTimeout(timer)
      timer = window.setTimeout(() => {
        if (!document.hasFocus() && useDesktop.getState().view === view) close()
      }, 180)
    }
    window.addEventListener('blur', blur)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener('blur', blur)
    }
  }, [view, close])

  useLayoutEffect(() => {
    closing.current?.cancel()
    closing.current = null
    if (generation !== undefined) void invoke('present', { generation }).catch(report)
  }, [generation])

  return (
    <div className="ev-surface" ref={surface}>
      {view?.page === 'menu' ? (
        <Menu select={open} sleeping={view.sleeping} />
      ) : view?.page === 'settings' ? (
        <Preferences settings={view.settings} close={close} busy={busy} resetPosition={() => open('resetPosition')} />
      ) : view?.page && view.snapshot && (
        <Panel page={view.page} snapshot={view.snapshot} act={act} close={close} busy={busy}
          onReview={() => open('review')} />
      )}
      {error && (
        <button type="button" role="alert" className="ev-error" onClick={() => void refresh()}>
          {error} · 点击刷新
        </button>
      )}
    </div>
  )
}
