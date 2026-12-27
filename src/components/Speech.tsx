import { invoke } from '@tauri-apps/api/core'
import { Square, Volume2 } from 'lucide-react'
import { useEffect, useId, useState } from 'react'
import { create } from 'zustand'
import { useDesktop } from '../core/desktop'
import useHub from '../core/hub'

const playback = create<{ current: string | null }>(() => ({ current: null }))

export async function stopSpeech() {
  const { current } = playback.getState()
  if (!current) return
  playback.setState({ current: null })
  await invoke('stop_speech', { token: current }).catch(console.error)
}

export function Speech({ text, label }: { text: string; label: string }) {
  const id = useId()
  const [error, setError] = useState('')
  const panel = useDesktop(s => s.view?.prefs?.voiceEnabled)
  const hub = useHub(s => s.data?.prefs.voiceEnabled)
  const active = playback(s => s.current?.startsWith(id + '/') === true)
  const enabled = hub ?? panel ?? false
  useEffect(() => () => {
    if (playback.getState().current?.startsWith(id + '/')) void stopSpeech()
  }, [id, text, enabled])

  if (!enabled) return null

  async function speak() {
    if (playback.getState().current?.startsWith(id + '/')) {
      await stopSpeech()
      return
    }
    setError('')
    const token = id + '/' + crypto.randomUUID()
    playback.setState({ current: token })
    try {
      await invoke('speak', { text, token })
    } catch (cause) {
      if (playback.getState().current === token) setError(String(cause))
    } finally {
      if (playback.getState().current === token) playback.setState({ current: null })
    }
  }

  return (
    <span className="ev-speech">
      <button type="button" aria-label={active ? '停止朗读' : label} title={active ? '停止朗读' : label}
        aria-pressed={active} disabled={!text.trim()} onClick={() => void speak()}>
        {active ? <Square /> : <Volume2 />}{active ? '停止' : label}
      </button>
      {error && <span role="alert">{error}</span>}
    </span>
  )
}
