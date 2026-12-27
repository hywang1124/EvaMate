import { X } from 'lucide-react'
import type { ReactNode } from 'react'
import { useDrag } from '../core/useDrag'
import { Brand } from './Brand'

export function PanelHeader({ title, close, children }: { title: string; close: () => void; children?: ReactNode }) {
  const drag = useDrag()
  return (
    <header {...drag}>
      <Brand />
      <span>{title}</span>
      {children}
      <button type="button" onClick={close} aria-label="关闭" title="关闭（Esc）"><X /></button>
    </header>
  )
}
