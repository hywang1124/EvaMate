import { describe, expect, it } from 'vitest'
import { dragThreshold } from './useDrag'
import { companionLines, initialPet, makeLinePicker, touchesHead, transition } from './petState'

const idle = transition(initialPet, { type: 'sync', visible: true, sleeping: false })
const asleep = transition(idle, { type: 'sync', visible: true, sleeping: true })

describe('桌宠状态转换', () => {
  it('悬停后摸头，移开不截断反馈，结束后回到待机', () => {
    const hover = transition(idle, { type: 'enter' })
    expect(hover.phase).toBe('hover')
    const petting = transition(hover, { type: 'touch', head: true, line: '少し休む？' })
    expect(petting.phase).toBe('petting')
    expect(transition(petting, { type: 'touch', head: true })).toBe(petting)
    const away = transition(petting, { type: 'leave' })
    expect(away.phase).toBe('petting')
    expect(transition(away, { type: 'settled', phase: 'petting' })).toEqual(idle)
  })

  it('判题打断摸头，旧计时器不能打断判题，拖动可打断全部短动作', () => {
    const happy = transition(transition(idle, { type: 'touch', head: true }), { type: 'feedback', correct: true })
    expect(happy.phase).toBe('happy')
    expect(transition(happy, { type: 'settled', phase: 'petting' })).toBe(happy)
    expect(transition(happy, { type: 'touch', head: true })).toBe(happy)
    const thinking = transition(happy, { type: 'feedback', correct: false })
    expect(thinking.phase).toBe('thinking')
    const dragging = transition(thinking, { type: 'dragStart' })
    expect(dragging.phase).toBe('dragging')
    expect(transition(dragging, { type: 'feedback', correct: true })).toBe(dragging)
    expect(transition(dragging, { type: 'dragEnd' })).toEqual(idle)
  })

  it('睡眠中移动不唤醒，唤醒后只回到当前指针对应状态', () => {
    expect(asleep.phase).toBe('sleeping')
    const dragging = transition(asleep, { type: 'dragStart' })
    expect(transition(dragging, { type: 'dragEnd' })).toEqual(asleep)
    expect(transition(asleep, { type: 'feedback', correct: false })).toBe(asleep)
    const waking = transition(asleep, { type: 'sync', visible: true, sleeping: false })
    expect(waking.phase).toBe('waking')
    const hover = transition(waking, { type: 'enter' })
    expect(transition(hover, { type: 'settled', phase: 'waking' }).phase).toBe('hover')
  })

  it('拖动中改变睡眠意愿，释放后生效；隐藏清除未完动作和台词', () => {
    const dragging = transition(idle, { type: 'dragStart' })
    const delayed = transition(dragging, { type: 'sync', visible: true, sleeping: true })
    expect(delayed.phase).toBe('dragging')
    expect(transition(delayed, { type: 'dragEnd' })).toEqual(asleep)
    const petting = transition(idle, { type: 'touch', head: true, line: 'お疲れさま。' })
    const hidden = transition(petting, { type: 'sync', visible: false, sleeping: false })
    expect(hidden).toEqual(initialPet)
    expect(transition(hidden, { type: 'feedback', correct: true })).toBe(hidden)
    expect(transition(hidden, { type: 'sync', visible: true, sleeping: false })).toEqual(idle)
  })

  it('4 逻辑像素区分抖动和拖拽，摸头比例随尺寸换算', () => {
    expect(dragThreshold(2, -2)).toBe(false)
    expect(dragThreshold(-4, 0)).toBe(true)
    expect(dragThreshold(3, 3)).toBe(true)
    for (const height of [160, 220, 280]) {
      expect(touchesHead(height * .2, height, .34)).toBe(true)
      expect(touchesHead(height * .5, height, .34)).toBe(false)
    }
    expect(transition(idle, { type: 'touch', head: false }).phase).toBe('tapped')
  })

  it('陪伴台词排重、过滤过长内容，并按次数和时间同时限频', () => {
    const pick = makeLinePicker()
    const choices = companionLines({ petting: '少し休む？', rest: '今日もゆっくり進もう。' })
    expect(choices).not.toContain('今日もゆっくり進もう。')
    expect(new Set(choices).size).toBe(choices.length)
    expect(pick(choices, 0)).toBe('少し休む？')
    for (let i = 1; i <= 5; i++) expect(pick(choices, i * 17_000)).toBeUndefined()
    expect(pick(choices, 90_000)).toBe('お疲れさま。')
  })
})
