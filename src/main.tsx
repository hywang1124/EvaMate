import { createRoot } from 'react-dom/client'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { MotionConfig } from 'framer-motion'
import { useLayoutEffect } from 'react'
import { applyAppearance, defaultSettings, useDesktop } from './core/desktop'
import './style.css'
import Pet from './windows/Pet'
import Surface from './windows/Surface'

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
  createRoot(container).render(getCurrentWindow().label === 'pet'
    ? <MotionConfig reducedMotion="user"><Pet /></MotionConfig>
    : <PanelWindow />)
}
