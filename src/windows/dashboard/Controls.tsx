import { ChevronDown, Search, SearchX, X, type LucideIcon } from 'lucide-react'
import type { KeyboardEvent, ReactNode } from 'react'

export function SearchBox({ label, value, change }: {
  label: string
  value: string
  change: (query: string) => void
}) {
  return (
    <div className="hub-search">
      <Search />
      <input aria-label={label} type="text" placeholder={label} spellCheck={false} value={value}
        onChange={event => change(event.target.value)}
        onKeyDown={event => {
          if (event.key === 'Escape' && !event.nativeEvent.isComposing && value) {
            event.preventDefault()
            change('')
          }
        }} />
      {value && <button type="button" aria-label="清空搜索" onClick={() => change('')}><X /></button>}
    </div>
  )
}

export function Select({ value, change, label, children, disabled }: {
  value: string
  change: (next: string) => void
  label: string
  children: ReactNode
  disabled?: boolean
}) {
  return (
    <span className="hub-select">
      <select aria-label={label} value={value} disabled={disabled} onChange={event => change(event.target.value)}>
        {children}
      </select>
      <ChevronDown />
    </span>
  )
}

export function Categories({ value, change, categories }: {
  value: string
  change: (next: string) => void
  categories: string[]
}) {
  return (
    <Select label="分类" value={value} change={change}>
      <option value="">全部分类</option>
      {categories.map(category => <option key={category} value={category}>{category}</option>)}
    </Select>
  )
}

function move(event: KeyboardEvent<HTMLDivElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
  const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled')]
  const current = buttons.findIndex(button => button === document.activeElement)
  if (current < 0) return
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  const step = event.key === 'ArrowRight' ? 1 : -1
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? -1 : (current + step) % buttons.length
  buttons.at(next)?.focus()
}

export function Choices<T extends string>({ label, options, value, change, disabled }: {
  label: string
  options: Record<T, ReactNode>
  value: T
  change: (value: T) => void
  disabled?: boolean
}) {
  return (
    <div className="hub-choices" role="group" aria-label={label} onKeyDown={move}>
      {(Object.keys(options) as T[]).map(id => (
        <button type="button" key={id} aria-pressed={value === id} disabled={disabled} onClick={() => change(id)}>
          {options[id]}
        </button>
      ))}
    </div>
  )
}

export function Empty({ title, text, icon: Icon = SearchX, children }: {
  title: string
  text: string
  icon?: LucideIcon
  children?: ReactNode
}) {
  return (
    <div className="hub-empty">
      <Icon />
      <h2>{title}</h2>
      <p>{text}</p>
      {children}
    </div>
  )
}
