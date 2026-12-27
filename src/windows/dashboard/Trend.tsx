import { useState, type KeyboardEvent } from 'react'
import { moveButtonFocus } from '../../components/focusButtons'
import type { Metrics } from '../../types/learning'

function move(event: KeyboardEvent<HTMLDivElement>) {
  if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') {
    return moveButtonFocus(event.currentTarget, event.nativeEvent)
  }
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.nativeEvent.isComposing) return
  const { target, currentTarget } = event
  if (!(target instanceof HTMLButtonElement)) return
  const next = event.key === 'ArrowLeft' ? target.previousElementSibling ?? currentTarget.lastElementChild :
    target.nextElementSibling ?? currentTarget.firstElementChild
  if (next instanceof HTMLButtonElement) {
    event.preventDefault()
    next.focus()
  }
}

export function Trend({ trend, days }: { trend: Metrics['trend']; days: 7 | 30 }) {
  const points = trend.slice(-days)
  const max = Math.max(0, ...points.map(point => point.count))
  const [selected, select] = useState<string>()
  const [hovered, hover] = useState<string>()
  if (!max) return <div className="hub-chart-empty">近 {days} 天还没有作答记录</div>
  const active = points.find(point => point.date === selected) ?? points[points.length - 1]
  const current = points.find(point => point.date === hovered) ?? active
  return (
    <div className="hub-trend" role="group" aria-label={`近 ${days} 天每日完成题数`}
      aria-description="用左右方向键切换日期，Home 和 End 跳到首尾。">
      <div className="hub-trend-value">
        <span>{current.date}</span>
        <strong>{current.count} 题</strong>
      </div>
      <div className="hub-bars" onMouseLeave={() => hover(undefined)} onKeyDown={move}>
        {points.map(({ date, count }, index) => (
          <button type="button" key={date} aria-label={`${date} 完成 ${count} 题`}
            tabIndex={active.date === date ? 0 : -1} aria-pressed={current.date === date}
            onClick={() => select(date)} onFocus={() => { hover(undefined); select(date) }} onMouseEnter={() => hover(date)}>
            <span><i style={{ height: `${count / max * 100}%` }} /></span>
            <small>{(days === 7 || index % 5 === 0 || index === points.length - 1) && date.slice(8)}</small>
          </button>
        ))}
      </div>
    </div>
  )
}
