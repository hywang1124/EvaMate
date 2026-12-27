import { SquareTerminal, Table2 } from 'lucide-react'
import type { Question } from '../types/study'

const keywords = /(\b(?:WITH|SELECT|AS|FROM|LEFT|JOIN|ON|AND|WHERE|IS|NOT|NULL|GROUP|BY|ORDER|HAVING|COUNT|SUM|BEGIN|UPDATE|SET|INSERT|INTO|VALUES|SAVEPOINT|ROLLBACK|TO|COMMIT|GET|if|else|while|for|return)\b|\b\d+\b|[<>=]+)/g

function Code({ value }: { value: string }) {
  const name = /\b(?:SELECT|INSERT|UPDATE|ROLLBACK|COMMIT)\b/i.test(value) ? 'SQL' : '题目资料'
  return (
    <div className="ev-code">
      <div><SquareTerminal />{name}</div>
      <pre aria-label={name} lang="ja">
        <code>{value.split(keywords).map((part, i) => {
          if (i % 2 === 0) return part
          const type = /^[A-Za-z]/.test(part) ? 'keyword' : 'value'
          return <span className={`ev-code-${type}`} key={i}>{part}</span>
        })}</code>
      </pre>
    </div>
  )
}

export function QuestionData({ question: { sql, rows } }: { question: Question }) {
  if (!rows.length && !sql) return null
  return (
    <div className="ev-query">
      {rows.length > 0 && (
        <table aria-label="products">
          <caption><span><Table2 />products</span></caption>
          <thead>
            <tr><th scope="col">id</th><th scope="col">stock</th></tr>
          </thead>
          <tbody>
            {rows.map(({ id, stock }) => (
              <tr key={id}><td>{id}</td><td>{stock}</td></tr>
            ))}
          </tbody>
        </table>
      )}
      {sql && <Code value={sql} />}
    </div>
  )
}
