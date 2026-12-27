import { Check, LocateFixed, Moon, RotateCcw, SquareTerminal } from 'lucide-react'
import { useState } from 'react'
import { defaultSettings, navigate } from '../../core/desktop'
import useHub from '../../core/hub'
import { AUTO_SLEEP_MINUTES } from '../../core/petState'
import type { Settings } from '../../types/study'
import { Choices } from './Controls'
import { Field, Toggle } from './Fields'

export function Appearance({ settings }: { settings: Settings }) {
  const { busy, appearance } = useHub()
  const [error, report] = useState('')
  const apply = (patch: Partial<Settings>) => appearance({ ...settings, ...patch })
  const switches = [
    ['idleAnimation', '待机动画', '桌宠待机时轻轻呼吸'],
    ['reducedMotion', '减少动效', '简化桌宠和学习界面中的动画'],
    ['autoSleep', '自动睡眠', `闲置 ${AUTO_SLEEP_MINUTES} 分钟后休息，轻点唤醒`],
    ['companionLines', '陪伴台词', '互动时偶尔出现短句'],
  ] as const
  return (
    <>
      <div className="hub-heading"><h2>外观与桌宠</h2><span>{busy ? '正在保存…' : '外观修改自动保存'}</span></div>
      <div className="hub-themes" role="group" aria-label="界面主题">
        {(['terminal', 'night'] as const).map(theme => (
          <button type="button" key={theme} data-theme={theme}
            aria-pressed={theme === settings.theme} disabled={busy} onClick={() => apply({ theme })}>
            {theme === 'terminal' ? <><SquareTerminal />作战终端</> : <><Moon />静谧夜间</>}
            {theme === settings.theme && <Check />}
          </button>
        ))}
      </div>
      <Field label="角色尺寸" description="按逻辑像素设置高度">
        <Choices label="角色尺寸" value={String(settings.size)} options={{
          '160': '小型 160', '220': '标准 220', '280': '大型 280',
        }} change={size => apply({ size: Number(size) as Settings['size'] })} disabled={busy} />
      </Field>
      {switches.map(([key, label, description]) => (
        <Toggle key={key} label={label} description={description} disabled={busy}
          value={settings[key]} change={next => apply({ [key]: next })} />
      ))}
      <div className="hub-inline">
        <button type="button" className="hub-alt" disabled={busy}
          onClick={() => { report(''); void navigate('resetPosition').catch(error => report(String(error))) }}>
          <LocateFixed />恢复默认位置
        </button>
        <button type="button" className="hub-alt" disabled={busy} onClick={() => appearance({
          ...defaultSettings, autoSleep: settings.autoSleep, companionLines: settings.companionLines,
        })}>
          <RotateCcw />恢复默认外观
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
    </>
  )
}
