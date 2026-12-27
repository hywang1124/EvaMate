import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, type PointerEvent } from 'react'

interface Handlers {
  enabled?: boolean
  touch?: (y: number) => void
  dragStart?: () => void
  dragEnd?: () => void
}

interface Grip {
  x: number
  y: number
  id: number
  moving: boolean
  pending: boolean
}

export function dragThreshold(dx: number, dy: number) {
  return dx * dx + dy * dy >= 16
}

// 抓取点用逻辑像素，跨屏后由 Rust 按指针所在屏幕的 DPI 计算物理位置。
export function useDrag(handlers: Handlers = {}) {
  const grip = useRef<Grip | null>(null)
  const callbacks = useRef(handlers)
  const enabled = handlers.enabled ?? true
  useEffect(() => { callbacks.current = handlers })

  function release(id: number, completed: boolean) {
    const point = grip.current
    if (point?.id !== id) return
    grip.current = null
    if (point.moving) {
      callbacks.current.dragEnd?.()
      // 松手不经过 move 的限流。Rust 在同一次调用里取最后落点并保存，
      // 取消、失焦和隐藏时则只保存已经到达的位置。
      const final = completed
        ? invoke('finish_drag', { x: point.x, y: point.y })
        : invoke('finish_drag')
      void final.catch(console.error)
    } else if (completed) callbacks.current.touch?.(point.y)
  }

  useEffect(() => {
    if (!enabled) return
    function cancel() {
      if (grip.current) release(grip.current.id, false)
    }
    window.addEventListener('blur', cancel)
    return () => {
      window.removeEventListener('blur', cancel)
      cancel()
    }
  }, [enabled])

  function move(point: Grip) {
    if (point.pending) return
    point.pending = true
    void invoke('drag_window', { x: point.x, y: point.y })
      .catch(console.error)
      .finally(() => { point.pending = false })
  }

  return {
    onPointerDown(event: PointerEvent<HTMLElement>) {
      if (!enabled || event.button !== 0 || !event.isPrimary || grip.current ||
          (event.target as Element).closest('button, input, select, textarea, a, summary')) return
      event.currentTarget.setPointerCapture(event.pointerId)
      grip.current = { x: event.clientX, y: event.clientY, id: event.pointerId, moving: false, pending: false }
    },
    onPointerMove(event: PointerEvent<HTMLElement>) {
      const point = grip.current
      if (point?.id !== event.pointerId) return
      if (!(event.buttons & 1)) return release(event.pointerId, false)
      if (!point.moving) {
        if (!dragThreshold(event.clientX - point.x, event.clientY - point.y)) return
        point.moving = true
        callbacks.current.dragStart?.()
      }
      move(point)
    },
    onPointerUp(event: PointerEvent<HTMLElement>) {
      const point = grip.current
      if (point?.id !== event.pointerId || event.button !== 0) return
      // 很快的甩动有可能把多个 move 合并到一次 up，不能当作摸头。
      point.moving ||= dragThreshold(event.clientX - point.x, event.clientY - point.y)
      release(event.pointerId, true)
    },
    onPointerCancel(event: PointerEvent<HTMLElement>) {
      release(event.pointerId, false)
    },
    onLostPointerCapture(event: PointerEvent<HTMLElement>) {
      release(event.pointerId, false)
    },
  }
}
