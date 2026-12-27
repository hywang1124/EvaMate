export const AUTO_SLEEP_MINUTES = 15

export type Phase = 'idle' | 'hover' | 'petting' | 'tapped' | 'dragging'
  | 'sleeping' | 'waking' | 'happy' | 'thinking'

export interface PetState {
  phase: Phase
  visible: boolean
  sleeping: boolean
  hovered: boolean
  line?: string
}

export const initialPet: PetState = {
  phase: 'idle', visible: false, sleeping: false, hovered: false,
}

type PetEvent =
  | { type: 'sync'; sleeping: boolean; visible: boolean }
  | { type: 'enter' | 'leave' | 'dragStart' | 'dragEnd' }
  | { type: 'touch'; head: boolean; line?: string }
  | { type: 'feedback'; correct: boolean }
  | { type: 'settled'; phase: Phase }

export const durations: Partial<Record<Phase, number>> = {
  tapped: 480, petting: 1400, waking: 880, happy: 1900, thinking: 1900,
}

function resting(state: PetState): PetState {
  const phase = state.sleeping ? 'sleeping' : state.hovered ? 'hover' : 'idle'
  return { ...state, phase, line: undefined }
}

// 隐藏清空临时反馈；拖动优先且保留睡意。学习反馈可以打断触碰，反之不能。
// 每次只有一个阶段拥有计时器，旧阶段的结束事件不允许取消新动作。
export function transition(state: PetState, event: PetEvent): PetState {
  if (event.type === 'sync') {
    const { visible, sleeping } = event
    if (!visible) return resting({ ...initialPet, sleeping })
    if (!state.visible) return resting({ ...state, visible, sleeping })
    if (sleeping === state.sleeping) return state
    if (state.phase === 'dragging') return { ...state, sleeping }
    return { ...state, sleeping, phase: sleeping ? 'sleeping' : 'waking', line: undefined }
  }
  if (!state.visible) return state
  switch (event.type) {
    case 'dragStart':
      return { ...state, phase: 'dragging', line: undefined }
    case 'dragEnd':
      return state.phase === 'dragging' ? resting(state) : state
    case 'enter':
    case 'leave': {
      const next = { ...state, hovered: event.type === 'enter' }
      return state.phase === 'idle' || state.phase === 'hover' ? resting(next) : next
    }
    case 'touch':
      if (state.phase !== 'idle' && state.phase !== 'hover') return state
      return { ...state, phase: event.head ? 'petting' : 'tapped', line: event.line }
    case 'feedback':
      if (state.phase === 'dragging' || state.sleeping) return state
      return { ...state, phase: event.correct ? 'happy' : 'thinking', line: undefined }
    case 'settled':
      return event.phase === state.phase && durations[state.phase] ? resting(state) : state
  }
}

// Windows 已按不透明轮廓过滤横向空白。只把头顶、额发作为摸头区。
export function touchesHead(y: number, height: number, headBottom: number) {
  return height > 0 && y >= 0 && y < height * headBottom
}

const shortGreetings = ['お疲れさま。', '少し休む？', 'のんびりね。']

export function companionLines(ja?: Record<string, string>) {
  const options = [ja?.petting, ja?.rest, ja?.greeting]
    .filter((text): text is string => !!text?.trim() && [...text].length <= 6)
  return [...new Set([...options, ...shortGreetings])]
}

export function makeLinePicker() {
  let lastTime = -Infinity
  let lastLine = ''
  let touches = 0
  return (choices: string[], now: number) => {
    if (++touches % 3 !== 1 || now - lastTime < 90_000) return undefined
    const next = choices[(choices.indexOf(lastLine) + 1) % choices.length]
    if (!next || next === lastLine) return undefined
    lastTime = now
    lastLine = next
    return next
  }
}
