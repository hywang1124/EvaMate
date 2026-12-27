import { useRef, type MouseEvent } from 'react'

// 双击激活的控件被下一屏替换时，第二次点击不应落到下方的新操作。
export function useClickGuard() {
  const previous = useRef<{ target: EventTarget; x: number; y: number; time: number } | null>(null)
  return (event: MouseEvent) => {
    if (!event.detail) return
    const { clientX: x, clientY: y, timeStamp: time, target } = event
    const last = previous.current
    if (last && last.target instanceof Element && !last.target.isConnected &&
        time - last.time < 450 && Math.hypot(x - last.x, y - last.y) < 5) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    previous.current = { target, x, y, time }
  }
}
