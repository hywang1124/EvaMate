import { X } from 'lucide-react'
import { createContext, useContext, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { Term } from '../types/learning'
import { TermCard, type SaveTerm } from './TermCard'

interface ReadingOptions {
  terms: Term[]
  furigana: boolean
  open: (id: string) => void
}

const ReadingContext = createContext<ReadingOptions | null>(null)

// 只匹配当前题明确关联的词条。重叠时优先匹配长词，不切分代码和变量。
function segments(text: string, terms: Term[]) {
  const result: (string | Term)[] = []
  const sorted = [...terms].filter(t => t.ja && /[一-龯ぁ-ヿ々]/u.test(t.ja))
    .sort((a, b) => b.ja.length - a.ja.length)
  let cursor = 0
  for (let i = 0; i < text.length; i++) {
    const match = sorted.find(t => text.startsWith(t.ja, i))
    if (!match || /[\w`]/.test(text[i - 1] ?? '') || /[\w`]/.test(text[i + match.ja.length] ?? '')) continue
    if (i > cursor) result.push(text.slice(cursor, i))
    result.push(match)
    cursor = i + match.ja.length
    i = cursor - 1
  }
  if (text.length > cursor) result.push(text.slice(cursor))
  return result
}

function Word({ term, options }: { term: Term; options: ReadingOptions }) {
  const annotate = options.furigana && term.kana && term.kana !== term.ja
  return (
    <button type="button" className="ev-keyword" lang="ja" aria-label={`查看术语 ${term.ja}`}
      onClick={() => options.open(term.id)}>
      {annotate ? <ruby>{term.ja}<rt>{term.kana}</rt></ruby> : term.ja}
    </button>
  )
}

export function Japanese({ text }: { text: string }) {
  const options = useContext(ReadingContext)
  if (!options?.terms.length) return text
  return segments(text, options.terms).map((part, i) => typeof part === 'string' ? part :
    <Word key={i} term={part} options={options} />)
}

export function KeyTerms() {
  const options = useContext(ReadingContext)
  if (!options?.terms.length) return null
  return (
    <div className="ev-keywords" aria-label="本题术语">
      <span>重点术语</span>
      {options.terms.map(term => <Word key={term.id} term={term} options={options} />)}
    </div>
  )
}

function Definition({ term, busy, save, close }: {
  term: Term
  busy: boolean
  save: SaveTerm
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const node = dialog.current
    if (!node) return
    if (node.showModal) node.showModal()
    else node.open = true
    return () => node.close?.()
  }, [])

  return (
    <dialog ref={dialog} className="ev-term-dialog" aria-label="术语卡片"
      onCancel={event => { event.preventDefault(); close() }}
      onKeyDown={event => {
        if (event.key === 'Escape') {
          event.preventDefault()
          event.stopPropagation()
          close()
        }
      }}
      onClick={event => { if (event.target === dialog.current) close() }}>
      <div>
        <button type="button" className="ev-dismiss" onClick={close} aria-label="关闭术语卡片"><X /></button>
        <TermCard term={term} busy={busy} save={save} />
      </div>
    </dialog>
  )
}

export function Reading({ terms, furigana, busy, save, children }: {
  terms: Term[]
  furigana: boolean
  busy: boolean
  save: SaveTerm
  children: ReactNode
}) {
  const [selected, select] = useState<string>()
  const term = terms.find(t => t.id === selected)
  return (
    <ReadingContext.Provider value={{ terms, furigana, open: select }}>
      {children}
      {term && <Definition term={term} busy={busy} save={save} close={() => select(undefined)} />}
    </ReadingContext.Provider>
  )
}
