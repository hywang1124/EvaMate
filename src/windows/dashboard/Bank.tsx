import { ArrowRight, ChevronRight } from 'lucide-react'
import { useState } from 'react'
import { moveButtonFocus } from '../../components/focusButtons'
import useHub from '../../core/hub'
import { Categories, Empty, SearchBox, Select } from './Controls'
import { isDue, levels, norm, phases, questionIds, type Desk } from './views'

export function Bank({ data: { cards, metrics, snapshot }, open }: Desk) {
  const [query, search] = useState('')
  const [category, filter] = useState('')
  const [phase, select] = useState('')
  const [level, choose] = useState('')
  const busy = useHub(state => state.busy)
  const key = norm(query)
  const visible = cards.filter(card => {
    const q = card.question
    if ((category && q.category !== category) || (phase && card.phase !== phase) ||
        (level && q.difficulty !== Number(level))) return false
    return !key || [q.title, q.category, q.knowledge, q.prompt, q.source].some(text => norm(text).includes(key))
  })
  function reset() {
    search('')
    filter('')
    select('')
    choose('')
  }

  return (
    <>
      <div className="hub-tools">
        <SearchBox label="搜索标题、题干或知识点" value={query} change={search} />
        <Categories value={category} change={filter} categories={metrics.categories.map(c => c.category)} />
        <Select label="学习状态" value={phase} change={select}>
          <option value="">全部状态</option>
          {Object.entries(phases).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
        </Select>
        <Select label="难度" value={level} change={choose}>
          <option value="">全部难度</option>
          {levels.map((name, level) => name && <option key={level} value={level}>{name}</option>)}
        </Select>
      </div>
      <div className="hub-heading">
        <span>{visible.length === cards.length ? `共 ${cards.length} 题` : `筛选出 ${visible.length} / ${cards.length} 题`}</span>
        <div>
          {(query || category || phase || level) && <button type="button" className="hub-link" onClick={reset}>清除筛选</button>}
          <button type="button" className="hub-primary" disabled={busy || !visible.length}
            onClick={() => open({ kind: 'pick', ids: questionIds(visible), title: '题库练习' })}>
            练习这一组<ArrowRight />
          </button>
        </div>
      </div>
      {visible.length ? (
        <div className="hub-table" role="group" aria-label="题目列表"
          onKeyDown={event => moveButtonFocus(event.currentTarget, event.nativeEvent)}>
          <div className="hub-table-head">
            <span>题目与知识点</span><span>分类</span><span>难度</span><span>作答</span><span>学习状态</span>
          </div>
          {visible.map(card => {
            const { question: q } = card
            const current = snapshot.session && !snapshot.session.answer && q.id === snapshot.question.id
            return (
              <button type="button" key={q.id} disabled={busy} title={current ? '继续作答' : '挑战此题'}
                onClick={() => open({ kind: 'pick', ids: [q.id], title: '指定练习' })}>
                <div lang="ja"><strong>{q.title}</strong><small>{q.knowledge}</small></div>
                <span>{q.category}</span>
                <span>{levels[q.difficulty]}</span>
                <span>{card.attempts} 次</span>
                <span data-phase={card.phase}>
                  {current ? '作答中' : isDue(card, metrics.today) ? '已到期' : phases[card.phase]}
                </span>
                <ChevronRight />
              </button>
            )
          })}
        </div>
      ) : <Empty title="没有匹配的题目" text="换一个关键词，或清除筛选条件。" />}
    </>
  )
}
