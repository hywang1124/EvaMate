import { Bookmark, BookmarkCheck, Check, Repeat2 } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Term, TermState } from '../types/learning'
import { Speech } from './Speech'

export type SaveTerm = (id: string, favorite: boolean, state: TermState) => Promise<void>

export function TermCard({ term, busy, save, children }: {
  term: Term
  busy: boolean
  save: SaveTerm
  children?: ReactNode
}) {
  return (
    <article className="ev-word">
      <div className="ev-word-head">
        <div lang="ja">
          <span>{term.kana}</span>
          <h2>{term.ja}</h2>
        </div>
        <Speech label="朗读术语" text={term.kana} />
      </div>
      <div className="ev-gloss"><span lang="en">{term.en}</span>{term.zh}</div>
      <div role="group" aria-label="术语学习" className="ev-word-actions">
        <button type="button" disabled={busy} aria-pressed={term.favorite}
          onClick={() => save(term.id, !term.favorite, term.state)}>
          {term.favorite ? <BookmarkCheck /> : <Bookmark />}{term.favorite ? '已收藏' : '收藏术语'}
        </button>
        <button type="button" disabled={busy} aria-pressed={term.state === 'pending'}
          onClick={() => save(term.id, term.favorite, term.state === 'pending' ? 'none' : 'pending')}>
          <Repeat2 />待复习
        </button>
        <button type="button" disabled={busy} aria-pressed={term.state === 'mastered'}
          onClick={() => save(term.id, term.favorite, term.state === 'mastered' ? 'none' : 'mastered')}>
          <Check />已掌握
        </button>
      </div>
      <p lang="ja">{term.definitionJa}</p>
      <div className="ev-example">
        <p lang="ja">{term.exampleJa}</p>
        <p>{term.exampleZh}</p>
      </div>
      {children}
    </article>
  )
}
