import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, Clock3, X } from 'lucide-react'
import { applyAppearance } from '../core/desktop'
import type { Settings } from '../types/study'
import './invitation.css'

export default function Invitation() {
  const [busy, setBusy] = useState(false)
  const submitting = useRef(false)
  const [error, setError] = useState('')
  useEffect(() => {
    void invoke<Settings | null>('invitation').then(prefs => {
      if (prefs) applyAppearance(prefs)
    }).catch(cause => setError(String(cause)))
  }, [])
  const respond = useCallback(async (action: 'start' | 'ignore' | 'later') => {
    if (submitting.current) return
    submitting.current = true
    setBusy(true)
    try {
      await invoke('respond', { action })
    } catch (cause) {
      submitting.current = false
      setError(String(cause))
      setBusy(false)
    }
  }, [])
  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.isComposing) void respond('ignore')
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [respond])
  return (
    <main className="ev-invitation">
      <div><Clock3 />学习提醒</div>
      <button type="button" className="dismiss" aria-label="忽略" disabled={busy}
        onClick={() => void respond('ignore')}><X /></button>
      {error ? <p role="alert">{error}</p> : <p lang="ja">一問だけ、やってみませんか。</p>}
      <footer>
        <button type="button" disabled={busy} onClick={() => void respond('later')}>稍后</button>
        <button type="button" disabled={busy} onClick={() => void respond('start')}>开始学习<ArrowRight /></button>
      </footer>
    </main>
  )
}
