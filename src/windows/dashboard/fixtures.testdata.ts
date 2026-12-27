import { defaultSettings } from '../../core/desktop'
import type { Card, Entry, Hub, Term } from '../../types/learning'

export const word: Term = {
  id: 'boundary', ja: '境界値', kana: 'きょうかいち', zh: '边界值', en: 'boundary value',
  definitionJa: '条件が切り替わる値です。', exampleJa: '境界値も確認しましょう。',
  exampleZh: '也确认一下边界值。', favorite: false, state: 'none',
}

export const example: Card['question'] = {
  id: 'compare', knowledge: '比較演算子', source: '演示题', title: '条件の確認',
  prompt: '境界値を含む条件はどれか。', hintZh: '检查边界', category: '数据库与 SQL',
  difficulty: 2, termIds: [word.id], rows: [], sql: 'SELECT 境界値 FROM cases;',
  options: [
    { id: 'eq', text: '数量 > 5' }, { id: 'gte', text: '数量 >= 5' },
    { id: 'lt', text: '数量 < 5' }, { id: 'none', text: '該当なし' },
  ],
}

export const answer: Entry['answer'] = {
  sessionId: 'test-1', reasons: [], optionId: 'gte', correct: true, correctOptionId: 'gte',
  answeredAt: 1843430400000, explanationJa: '境界値も含まれます。', explanationZh: '条件包含边界。',
  misconceptionZh: '留意等号。', reviewPromptJa: 'どう説明しますか。', terms: [],
  referenceJa: '境界値もテストの対象にしましょう。', referenceZh: '把边界值也加入测试。', expressionMarked: false,
}

const card: Card = {
  question: example, phase: 'new', stage: 0, due: null, masteredAt: null, attempts: 0, correct: 0,
  streak: 0, firstAt: null, lastAt: null, lastCorrect: null, incorrect: false, reasons: [],
  expressionDue: null, expressionMasteredAt: null,
}

export function fixture(): Hub {
  return {
    version: 1, versionName: '0.2.0', unavailable: 0,
    prefs: {
      goal: 5, mode: 'mixed', furigana: false, examName: '基本情報技術者試験', examDate: null,
      showCountdown: true, voiceEnabled: false, voice: '', rate: 0,
      reminder: { enabled: false, start: '09:00', end: '21:00', quietStart: '12:00', quietEnd: '13:00',
        interval: 10, limit: 2, paused: false, skipDate: null },
    },
    examDays: null, settings: { ...defaultSettings }, terms: [{ ...word }], voices: [],
    cards: [{ ...card }, { ...card, question: {
      ...example, title: 'データの送信', knowledge: '通信', difficulty: 1, id: 'tcp', category: '网络与 HTTP',
      prompt: '受信したデータをどう処理するか。', sql: '', termIds: [],
    } }],
    history: [],
    metrics: {
      today: '2028-02-29', completed: 0, newToday: 0, streak: 0, attempts: 0, learned: 0, firstCorrect: 0,
      dueCorrect: 0, dueAttempts: 0,
      trend: Array.from({ length: 30 }, (_, i) => ({
        date: new Date(Date.UTC(2028, 1, i)).toISOString().slice(0, 10), count: 0,
      })),
      reasons: { misread: 0, term: 0, guess: 0, expression: 0, concept: 0 },
      weak: [], categories: [
        { category: '数据库与 SQL', total: 1, learned: 0, mastered: 0 },
        { category: '网络与 HTTP', total: 1, learned: 0, mastered: 0 },
      ],
    },
    snapshot: {
      question: example, session: null, records: [],
      review: { pending: false, incorrect: false, expression: false, masteredAt: null },
      stats: { attempts: 0, correct: 0, lastAnsweredAt: null },
    },
  }
}

export function answered(): Hub {
  const data = fixture()
  const { snapshot, cards, metrics } = data
  const latest = { ...answer }
  snapshot.session = { sessionId: latest.sessionId, origin: 'new', answer: latest }
  snapshot.stats = { attempts: 1, correct: 1, lastAnsweredAt: latest.answeredAt }
  snapshot.records = [{ question: example, answer: latest, review: snapshot.review, stats: snapshot.stats }]
  data.history = [{ questionId: example.id, revision: 1, origin: 'new', answer: latest }]
  cards[0] = {
    ...cards[0], attempts: 1, correct: 1, streak: 1, firstAt: latest.answeredAt, lastAt: latest.answeredAt,
    lastCorrect: true, phase: 'learning', due: '2028-03-01',
  }
  Object.assign(metrics, { attempts: 1, completed: 1, learned: 1, firstCorrect: 1, newToday: 1, streak: 1 })
  metrics.trend[29].count = 1
  metrics.categories[0].learned = 1
  return data
}
