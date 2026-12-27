import { createRoot } from 'react-dom/client'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { MotionConfig } from 'framer-motion'
import { lazy, Suspense, useLayoutEffect } from 'react'
import { applyAppearance, defaultSettings, useDesktop } from './core/desktop'
import './style.css'
import Pet from './windows/Pet'

const HubWindow = lazy(() => import('./windows/HubWindow'))
const Invitation = lazy(() => import('./windows/Invitation'))
const Surface = lazy(() => import('./windows/Surface'))

document.addEventListener('contextmenu', event => event.preventDefault())
window.addEventListener('keydown', event => {
  if (event.key === 'F10' && event.shiftKey && !event.repeat) {
    event.preventDefault()
    void invoke('tray_menu').catch(console.error)
  }
})
function PanelWindow() {
  const settings = useDesktop(state => state.view?.settings ?? defaultSettings)
  useLayoutEffect(() => applyAppearance(settings), [settings])
  return (
    <MotionConfig reducedMotion={settings.reducedMotion ? 'always' : 'user'}>
      <Surface />
    </MotionConfig>
  )
}

const container = document.getElementById('root')
if (container) {
  const label = getCurrentWindow().label
  const content = label === 'pet' ? <MotionConfig reducedMotion="user"><Pet /></MotionConfig>
    : label === 'dashboard' ? <HubWindow />
    : label === 'invite' ? <Invitation /> : <PanelWindow />
  createRoot(container).render(<Suspense fallback={null}>{content}</Suspense>)
}
