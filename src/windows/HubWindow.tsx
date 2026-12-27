import { useEffect, useLayoutEffect } from 'react'
import { MotionConfig } from 'framer-motion'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import useHub from '../core/hub'
import { applyAppearance } from '../core/desktop'
import Dashboard from './Dashboard'

export default function HubWindow() {
  const settings = useHub(state => state.data?.settings)
  const refresh = useHub(state => state.refresh)
  useLayoutEffect(() => {
    if (settings) applyAppearance(settings)
  }, [settings])
  useEffect(() => {
    let live = true
    const subscription = listen('hub-changed', refresh)
    void subscription.catch(console.error).then(refresh).finally(() => {
      if (live) void invoke('dashboard_ready').catch(console.error)
    })
    return () => {
      live = false
      void subscription.then(off => off()).catch(console.error)
    }
  }, [refresh])

  return (
    <MotionConfig reducedMotion={settings?.reducedMotion ? 'always' : 'user'}>
      <Dashboard />
    </MotionConfig>
  )
}
