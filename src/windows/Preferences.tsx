import { Check, LocateFixed, Moon, RotateCcw, SquareTerminal } from 'lucide-react'
import { PanelHeader } from '../components/PanelHeader'
import { defaultSettings, saveSettings } from '../core/desktop'
import { AUTO_SLEEP_MINUTES } from '../core/petState'
import type { Settings } from '../types/study'

const sizes = [[160, '小型'], [220, '标准'], [280, '大型']] as const
const themes = [
  { id: 'terminal', name: '作战终端', icon: SquareTerminal },
  { id: 'night', name: '静谧夜间', icon: Moon },
] as const
const switches = [
  ['idleAnimation', '待机动画', '空闲时轻轻呼吸'],
  ['reducedMotion', '减少动效', '简化角色动作和界面过渡'],
  ['autoSleep', '自动睡眠', `闲置 ${AUTO_SLEEP_MINUTES} 分钟后休息，点击唤醒`],
  ['companionLines', '陪伴台词', '摸头时偶尔显示一句日语'],
] as const

interface PreferencesProps {
  settings: Settings
  busy: boolean
  resetPosition: () => void
  close: () => void
}

export default function Preferences({ settings, busy, resetPosition, close }: PreferencesProps) {
  const change = (patch: Partial<Settings>) => saveSettings({ ...settings, ...patch })
  const resetAppearance = () => saveSettings({
    ...defaultSettings, autoSleep: settings.autoSleep, companionLines: settings.companionLines,
  })

  return (
    <main className="ev-panel" aria-busy={busy}>
      <PanelHeader title="设置" close={close} />
      <div className="ev-screen">
        <div className="ev-scroll ev-settings">
          <div className="ev-setting-head">
            <h2>角色尺寸</h2>
            <span>{busy ? '正在保存…' : '在本机自动保存'}</span>
          </div>
          <div className="ev-sizes" role="group" aria-label="角色尺寸">
            {sizes.map(([size, name]) => (
              <button type="button" key={size} disabled={busy}
                aria-pressed={settings.size === size} onClick={() => change({ size })}>
                {name}<span>{size} px</span>
              </button>
            ))}
          </div>
          <h2>界面主题</h2>
          <div className="ev-themes" role="group" aria-label="界面主题">
            {themes.map(({ id, name, icon: Icon }) => (
              <button type="button" key={id} data-palette={id} disabled={busy}
                aria-pressed={settings.theme === id} onClick={() => change({ theme: id })}>
                <Icon />{name}{settings.theme === id && <Check />}
              </button>
            ))}
          </div>
          <section className="ev-switches" aria-label="动作和陪伴">
            {switches.map(([key, label, description]) => (
              <button type="button" role="switch" key={key} disabled={busy}
                aria-label={label} aria-checked={settings[key]} aria-describedby={key}
                onClick={() => change({ [key]: !settings[key] })}>
                <span>{label}<small id={key}>{description}</small></span>
                <span className="ev-track" />
              </button>
            ))}
          </section>
        </div>
        <footer className="ev-reset">
          <button type="button" disabled={busy} onClick={resetPosition}><LocateFixed />恢复默认位置</button>
          <button type="button" disabled={busy} onClick={resetAppearance}><RotateCcw />恢复默认外观设置</button>
        </footer>
      </div>
    </main>
  )
}
