import { ArrowRight, Bookmark, BookmarkCheck, ChevronRight } from 'lucide-react'
import { useState } from 'react'
import { TermCard } from '../../components/TermCard'
import { moveButtonFocus } from '../../components/focusButtons'
import useHub from '../../core/hub'
import { Categories, Choices, Empty, SearchBox } from './Controls'
import { norm, type Desk } from './views'

const filters = { all: '全部术语', favorite: '已收藏', pending: '待复习', mastered: '已掌握' }

export function Glossary({ data, go, open, initial = 'all' }: Desk & { initial?: keyof typeof filters }) {
  const favorites = initial === 'favorite'
  const [selected, select] = useState('')
  const [query, search] = useState('')
  const [category, setCategory] = useState('')
  const [filter, change] = useState<keyof typeof filters>(initial)
  const { busy, term: save } = useHub()
  const key = norm(query)
  const ids = new Set(data.cards.filter(card => !category || card.question.category === category)
    .flatMap(card => card.question.termIds))
  const visible = data.terms.filter(t => {
    if (filter === 'favorite' && !t.favorite) return false
    if (filter !== 'all' && filter !== 'favorite' && t.state !== filter) return false
    return (!category || ids.has(t.id)) && (!key || [t.ja, t.kana, t.en, t.zh].some(text => norm(text).includes(key)))
  })
  const current = visible.find(t => t.id === selected) ?? visible[0]
  const related = current && data.cards.filter(card => card.question.termIds.includes(current.id))
  return (
    <div className="hub-dictionary">
      <div className="hub-tools">
        <SearchBox value={query} change={search} label="搜索日语、假名、英文或中文" />
        <Categories value={category} change={setCategory} categories={data.metrics.categories.map(c => c.category)} />
      </div>
      <div className="hub-heading">
        {favorites ? <span>已收藏的术语</span> :
          <Choices label="术语筛选" value={filter} options={filters} change={change} />}
        <span>共 {visible.length} 个</span>
      </div>
      {current ? (
        <div className="hub-dictionary-content">
          <div className="hub-word-list" role="group" aria-label="术语列表"
            aria-description="用上下方向键切换术语，Home 和 End 跳到首尾。"
            onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
            {visible.map(t => (
              <button type="button" key={t.id} tabIndex={current.id === t.id ? 0 : -1}
                onFocus={() => select(t.id)} onClick={() => select(t.id)} aria-pressed={current.id === t.id}>
                <div><strong lang="ja">{t.ja}</strong><small>{t.zh}</small></div>
                {t.favorite ? <BookmarkCheck aria-label="已收藏" /> : <ChevronRight />}
              </button>
            ))}
          </div>
          <div className="hub-definition" key={current.id}>
            <TermCard term={current} busy={busy} save={save}>
              <section className="hub-linked">
                <h3>关联题目</h3>
                {related.map(({ question }) => (
                  <button type="button" key={question.id} lang="ja" disabled={busy}
                    onClick={() => open({ kind: 'pick', ids: [question.id], title: '关联练习' })}>
                    {question.title}<ArrowRight />
                  </button>
                ))}
              </section>
            </TermCard>
          </div>
        </div>
      ) : query || category ? (
        <Empty title="没有匹配的术语" text="试试其他读音，或放宽分类限制。">
          <button type="button" className="hub-alt" onClick={() => { search(''); setCategory('') }}>清除筛选</button>
        </Empty>
      ) : (
        <Empty icon={Bookmark} title={filter === 'favorite' ? '还没有收藏术语' : '这里暂时没有术语'}
          text="在术语卡片上收藏、加入复习或标记掌握。">
          <button type="button" className="hub-alt" onClick={() => favorites ? go('words') : change('all')}>浏览术语</button>
        </Empty>
      )}
    </div>
  )
}
