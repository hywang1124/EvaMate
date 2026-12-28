import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useReducedMotion } from 'framer-motion'
import { Heart, Moon, Smile, Sparkles, Sun, MessageCircleQuestion } from 'lucide-react'
import { useEffect, useReducer, useRef, useState, type CSSProperties } from 'react'
import { applyAppearance, navigate, type Feedback } from '../core/desktop'
import { useDrag } from '../core/useDrag'
import {
  AUTO_SLEEP_MINUTES, companionLines, durations, initialPet, makeLinePicker, touchesHead, transition,
} from '../core/petState'
import type { PetStatus } from '../types/study'
import './pet.css'

interface Character {
  image: string
  manifest: {
    name: string
    lines: Record<string, Record<string, string>>
    interaction: { headBottom: number; faceY: number; torsoY: number; speechY: number }
  }
}

const badges = {
  tapped: { icon: Sparkles, label: '轻触' },
  petting: { icon: Heart, label: '摸头' },
  sleeping: { icon: Moon, label: '睡眠中，轻点唤醒' },
  waking: { icon: Sun, label: '醒来了' },
  happy: { icon: Smile, label: '答对了' },
  thinking: { icon: MessageCircleQuestion, label: '再想想' },
}

export default function Pet() {
  const [character, setCharacter] = useState<Character>()
  const [status, setStatus] = useState<PetStatus>()
  const [state, send] = useReducer(transition, initialPet)
  const [pickLine] = useState(makeLinePicker)
  const waking = useRef(false)
  const reduced = useReducedMotion() || status?.settings.reducedMotion
  const { phase, visible } = state
  const feedback = phase in badges ? badges[phase as keyof typeof badges] : undefined

  useEffect(() => {
    let live = true
    let last = ''
    let receivedStatus = false
    function sync(payload: PetStatus) {
      if (!live) return
      receivedStatus = true
      applyAppearance(payload.settings)
      setStatus(payload)
      send({ type: 'sync', sleeping: payload.sleeping, visible: payload.visible })
    }
    const updates = listen<PetStatus>('pet-status', event => sync(event.payload))
    const answers = listen<Feedback>('answer-feedback', ({ payload }) => {
      if (!live || last === payload.sessionId) return
      last = payload.sessionId
      send({ type: 'feedback', correct: payload.correct })
    })
    void updates.then(() => invoke<PetStatus>('pet_status')).then(initial => {
      if (!receivedStatus) sync(initial)
    }).catch(console.error)
    void invoke<Character>('character').then(data => {
      if (live) setCharacter(data)
    }).catch(console.error)
    return () => {
      live = false
      for (const subscription of [answers, updates]) {
        void subscription.then(off => off()).catch(console.error)
      }
    }
  }, [])

  useEffect(() => {
    const duration = durations[phase]
    if (!duration || !visible) return
    const timer = window.setTimeout(() => send({ type: 'settled', phase }), duration)
    return () => window.clearTimeout(timer)
  }, [phase, visible])

  // 跨窗同步可能重发相同的快照，只有交互阶段和休眠条件变化才重新计时。
  const autoSleep = visible && status?.settings.autoSleep && !status.studying
  useEffect(() => {
    if (!autoSleep || (phase !== 'idle' && phase !== 'hover')) return
    const timer = window.setTimeout(() => {
      void navigate('autoSleep').catch(console.error)
    }, AUTO_SLEEP_MINUTES * 60_000)
    return () => window.clearTimeout(timer)
  }, [autoSleep, phase])

  const drag = useDrag({
    enabled: visible,
    dragStart: () => send({ type: 'dragStart' }),
    dragEnd: () => send({ type: 'dragEnd' }),
    touch(y) {
      if (!character || !visible) return
      if (state.sleeping) {
        if (!waking.current) {
          waking.current = true
          void navigate('wake').catch(console.error).finally(() => { waking.current = false })
        }
        return
      }
      if (phase !== 'idle' && phase !== 'hover') return
      const { interaction, lines } = character.manifest
      const head = touchesHead(y, window.innerHeight, interaction.headBottom)
      const line = head && status?.settings.companionLines
        ? pickLine(companionLines(lines.ja), performance.now())
        : undefined
      send({ type: 'touch', head, line })
    },
  })

  if (!character) return null
  const { manifest, image } = character
  const profile = manifest.interaction
  const motion = visible && !reduced && phase !== 'sleeping' && phase !== 'dragging'
  const breathing = motion && status?.settings.idleAnimation && (phase === 'idle' || phase === 'hover')
  const line = status?.settings.companionLines && state.line
  const label = phase === 'happy' ? manifest.lines.ja?.correct
    : phase === 'thinking' ? manifest.lines.ja?.incorrect : undefined
  const placement = {
    '--face-y': `${profile.faceY * 100}%`,
    '--torso-y': `${profile.torsoY * 100}%`,
    '--speech-y': `${profile.speechY * 100}%`,
  } as CSSProperties
  return (
    <div className="pet" data-phase={phase} data-motion={motion} data-visible={visible}
      style={placement} {...drag}
      onPointerEnter={() => send({ type: 'enter' })}
      onPointerLeave={() => send({ type: 'leave' })}
      onContextMenu={event => {
        event.preventDefault()
        void navigate('menu').catch(console.error)
      }}>
      <img src={image} alt={manifest.name} draggable={false}
        onLoad={() => void invoke('pet_ready').catch(console.error)} />
      {breathing && (
        <span className="pet-breath"><img src={image} alt="" draggable={false} /></span>
      )}
      {motion && phase !== 'idle' && (
        <span className="pet-expression"><img src={image} alt="" draggable={false} /></span>
      )}
      {visible && feedback && !line && (phase !== 'tapped' || reduced) && (
        <span className="pet-status" role="status" aria-label={label ?? feedback.label}>
          <feedback.icon aria-hidden="true" strokeWidth={2.25} />
        </span>
      )}
      {visible && line && <span className="pet-line" role="status" lang="ja">{line}</span>}
    </div>
  )
}
