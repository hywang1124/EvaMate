import {
  ArrowUpRight, BookMarked, EyeOff, LayoutDashboard, LocateFixed, Moon, Power, Settings2, SquareTerminal, Sun,
} from 'lucide-react'
import { useEffect, useRef } from 'react'
import { Brand } from '../components/Brand'
import { moveButtonFocus } from '../components/focusButtons'
import './panel.css'

interface MenuProps {
  sleeping?: boolean
  select: (item: 'quiz' | 'dashboard' | 'review' | 'sleep' | 'wake' | 'settings' | 'resetPosition' | 'hide' | 'exit') => void
}

export default function Menu({ select, sleeping = false }: MenuProps) {
  const menu = useRef<HTMLElement>(null)
  useEffect(() => {
    // 刚打开窗口时焦点通常在 body，方向键可直接定位首项。
    const moveFocus = (event: KeyboardEvent) => {
      if (menu.current) moveButtonFocus(menu.current, event)
    }
    window.addEventListener('keydown', moveFocus)
    return () => window.removeEventListener('keydown', moveFocus)
  }, [])
  return (
    <nav className="ev-menu" aria-label="桌宠菜单" ref={menu}>
      <div className="ev-menu-head">
        <Brand />
        <span className="ev-menu-state">{sleeping ? '休息中' : '陪伴中'}</span>
      </div>
      <button type="button" onClick={() => select('quiz')}>
        <SquareTerminal />来一题<ArrowUpRight className="ev-menu-launch" />
      </button>
      <button type="button" onClick={() => select('dashboard')}>
        <LayoutDashboard />学习中心
      </button>
      <button type="button" onClick={() => select('review')}>
        <BookMarked />待复习
      </button>
      <hr />
      <button type="button" onClick={() => select(sleeping ? 'wake' : 'sleep')}>
        {sleeping ? <Sun /> : <Moon />}{sleeping ? '唤醒' : '睡眠'}
      </button>
      <button type="button" onClick={() => select('settings')}>
        <Settings2 />设置
      </button>
      <button type="button" onClick={() => select('resetPosition')}>
        <LocateFixed />恢复默认位置
      </button>
      <button type="button" onClick={() => select('hide')}>
        <EyeOff />隐藏桌宠
      </button>
      <hr />
      <button type="button" onClick={() => select('exit')}>
        <Power />退出
      </button>
    </nav>
  )
}
