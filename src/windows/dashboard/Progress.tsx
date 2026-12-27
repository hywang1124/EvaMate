import { ChevronRight } from 'lucide-react'
import { useState } from 'react'
import { reasons } from '../../components/Diagnosis'
import type { Reason } from '../../types/learning'
import { Choices } from './Controls'
import { Trend } from './Trend'
import type { Desk } from './views'

function ratio(count: number, total: number) {
  return total ? `${Math.round(100 * count / total)}%` : '暂无样本'
}

export function Progress({ data, go, open }: Desk) {
  const { metrics, cards, terms } = data
  const [days, change] = useState<'7' | '30'>('7')
  const [expanded, expand] = useState(false)
  const practiced = cards.filter(c => c.expressionMasteredAt != null).length
  const waiting = cards.filter(c => c.expressionDue).length
  const knownTerms = terms.filter(t => t.state === 'mastered').length
  const tagged = (Object.keys(reasons) as Reason[]).filter(reason => metrics.reasons[reason] > 0)
    .sort((a, b) => metrics.reasons[b] - metrics.reasons[a])
  return (
    <>
      <dl className="hub-summary">
        <div><dt>累计学习</dt><dd>{metrics.learned} <small>题</small></dd><small>共作答 {metrics.attempts} 次</small></div>
        <div>
          <dt>首次正确率</dt>
          <dd>{ratio(metrics.firstCorrect, metrics.learned)}</dd>
          <small>{metrics.learned ? `首次答对 ${metrics.firstCorrect} / ${metrics.learned} 题` : '完成第一题后统计'}</small>
        </div>
        <div>
          <dt>到期复习正确率</dt>
          <dd>{ratio(metrics.dueCorrect, metrics.dueAttempts)}</dd>
          <small>{metrics.dueAttempts ? `到期答对 ${metrics.dueCorrect} / ${metrics.dueAttempts} 次` : '到期作答后统计'}</small>
        </div>
        <div><dt>连续学习</dt><dd>{metrics.streak} <small>天</small></dd><small>按本地日期统计</small></div>
      </dl>
      <div className="hub-split hub-insights">
        <section>
          <div className="hub-heading">
            <h2>学习趋势</h2>
            <Choices label="统计区间" options={{ '7': '7 天', '30': '30 天' }} value={days} change={change} />
          </div>
          <Trend trend={metrics.trend} days={days === '7' ? 7 : 30} />
          <small>每天完成的不同题数，重复作答不累加。</small>
        </section>
        <section>
          <div className="hub-heading"><h2>技术日语</h2></div>
          <button type="button" className="hub-counter" onClick={() => go('review', 'favorite')}>
            <span>收藏术语</span><b>{terms.filter(t => t.favorite).length} 个</b><ChevronRight />
          </button>
          <button type="button" className="hub-counter" onClick={() => go('words', 'mastered')}>
            <span>已掌握术语</span><b>{knownTerms} / {terms.length} 个</b><ChevronRight />
          </button>
          <div className="hub-counter">
            <span>已能说明</span><b>{practiced + waiting ? `${practiced} / ${practiced + waiting} 题` : '尚未标记'}</b>
          </div>
          <small>表达只计已标记的题。
            <button type="button" className="hub-link" onClick={() => go('review', 'speak')}>
              表达待练 {waiting} 题<ChevronRight />
            </button>
          </small>
        </section>
        <section>
          <div className="hub-heading"><h2>分类掌握情况</h2><span>掌握 / 已做 / 总数</span></div>
          {metrics.categories.map(c => (
            <div key={c.category} className="hub-meter">
              <div>{c.category}<b>{c.mastered} / {c.learned} / {c.total}</b></div>
              <div className="hub-track">
                <span style={{ width: ratio(c.learned, c.total) }} />
                <i style={{ width: ratio(c.mastered, c.total) }} />
              </div>
            </div>
          ))}
          <div className="hub-legend"><i />已掌握<span />已做，尚未掌握</div>
        </section>
        <section>
          <div className="hub-heading"><h2>薄弱知识点</h2><span>累计答错次数</span></div>
          {metrics.weak.length ? metrics.weak.slice(0, expanded ? undefined : 4).map(item => {
            const ids = cards.filter(c => c.question.knowledge === item.knowledge).map(c => c.question.id)
            return (
              <button type="button" className="hub-weak" key={item.knowledge} title="练习相关题目"
                disabled={!ids.length} onClick={() => open({ kind: 'pick', title: '薄弱知识点', ids })}>
                <span lang="ja">{item.knowledge}</span><b>{item.errors} 次</b><ChevronRight />
              </button>
            )
          }) : <p className="hub-none">答错后，这里会列出相关知识点。</p>}
          {metrics.weak.length > 4 && (
            <button type="button" className="hub-link" aria-expanded={expanded} onClick={() => expand(!expanded)}>
              {expanded ? '收起' : `查看全部 ${metrics.weak.length} 个知识点`}
            </button>
          )}
          <div className="hub-heading"><h2>常见自评</h2><span>标记次数</span></div>
          {tagged.length ? <>
            {tagged.map(key => (
              <div key={key} className="hub-meter">
                <div>{reasons[key]}<b>{metrics.reasons[key]} 次</b></div>
                <div className="hub-track"><i style={{ width: ratio(metrics.reasons[key], metrics.attempts) }} /></div>
              </div>
            ))}
            <small>占全部 {metrics.attempts} 次作答的比例。一次可以选多项。</small>
          </> : <p className="hub-none">作答后可以标记读错题意、猜对等原因。</p>}
        </section>
      </div>
      <button type="button" className="hub-link" onClick={() => go('review', 'history')}>
        查看逐次作答和自评<ChevronRight />
      </button>
    </>
  )
}
