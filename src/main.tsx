import { createRoot } from 'react-dom/client'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { MotionConfig } from 'framer-motion'
import { type ReactElement, useLayoutEffect } from 'react'
import { applyAppearance, defaultSettings, useDesktop } from './core/desktop'
import './style.css'
import Pet from './windows/Pet'

document.addEventListener('contextmenu', event => event.preventDefault())
window.addEventListener('keydown', event => {
  if (event.key === 'F10' && event.shiftKey && !event.repeat) {
    event.preventDefault()
    void invoke('tray_menu').catch(console.error)
  }
})
function PanelWindow({ children }: { children: ReactElement }) {
  const settings = useDesktop(state => state.view?.settings ?? defaultSettings)
  useLayoutEffect(() => applyAppearance(settings), [settings])
  return (
    <MotionConfig reducedMotion={settings.reducedMotion ? 'always' : 'user'}>
      {children}
    </MotionConfig>
  )
}

// 原生窗口在第一次就绪通知前不可见。先按需加载对应模块，再挂载一次，
// 避免空的 Suspense 回退界面延迟首次订阅和显示。
async function windowContent(label: string) {
  if (label === 'pet') return <MotionConfig reducedMotion="user"><Pet /></MotionConfig>
  if (label === 'dashboard') {
    const { default: HubWindow } = await import('./windows/HubWindow')
    return <HubWindow />
  }
  if (label === 'invite') {
    const { default: Invitation } = await import('./windows/Invitation')
    return <Invitation />
  }
  const { default: Surface } = await import('./windows/Surface')
  return <PanelWindow><Surface /></PanelWindow>
}

const container = document.getElementById('root')
if (container) {
  void windowContent(getCurrentWindow().label)
    .then(content => createRoot(container).render(content))
    .catch(error => console.error('窗口加载失败', error))
}
