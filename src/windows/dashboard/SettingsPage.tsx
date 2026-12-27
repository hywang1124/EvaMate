import { invoke } from '@tauri-apps/api/core'
import { Check, ExternalLink, Save, Square } from 'lucide-react'
import { useState } from 'react'
import { Speech, stopSpeech } from '../../components/Speech'
import useHub from '../../core/hub'
import { AUTO_SLEEP_MINUTES } from '../../core/petState'
import type { Hub, Preferences, Reminder } from '../../types/learning'
import { Appearance } from './Appearance'
import { Choices, Select } from './Controls'
import { Field, Toggle } from './Fields'
import { modes } from './views'

const sections = {
  goals: '学习目标', appearance: '外观与桌宠', reminder: '学习提醒', voice: '本地朗读', about: '数据与关于',
}

type Section = keyof typeof sections
type Form = { prefs: Preferences; update: (patch: Partial<Preferences>) => void }

function Goals({ prefs, update }: Form) {
  return (
    <>
      <h2>学习计划</h2>
      <Field label="每日目标" description="每天完成的不同题数，范围 1–50">
        <input aria-label="每日目标" type="number" value={prefs.goal || ''} min="1" max="50" required
          onChange={event => update({ goal: Number(event.target.value) })} />题
      </Field>
      <Field label="默认学习模式">
        <Choices label="默认学习模式" options={modes} value={prefs.mode} change={mode => update({ mode })} />
      </Field>
      <Toggle label="重点术语假名" description="在题干、解析和参考说法中显示经核对的读音"
        value={prefs.furigana} change={furigana => update({ furigana })} />
      <h2>考试目标</h2>
      <Field label="考试名称" description="可填写其他考试名称，题库保持不变">
        <input type="text" aria-label="考试名称" value={prefs.examName} required maxLength={60}
          onChange={event => update({ examName: event.target.value })} />
      </Field>
      <Field label="考试日期" description="不填日期也可以正常学习">
        <input type="date" aria-label="考试日期" value={prefs.examDate ?? ''} min="0001-01-01" max="9999-12-31"
          onChange={event => update({ examDate: event.target.value || null })} />
        <button type="button" className="hub-link" disabled={!prefs.examDate}
          onClick={() => update({ examDate: null })}>清除日期</button>
      </Field>
      <Toggle label="显示倒计时" description="按本机日期计算剩余天数" value={prefs.showCountdown}
        change={showCountdown => update({ showCountdown })} />
    </>
  )
}

function Reminders({ prefs: { reminder: r }, update, today, autoSleep }: Form & { today: string; autoSleep: boolean }) {
  const edit = (patch: Partial<Reminder>) => update({ reminder: { ...r, ...patch } })
  const range = (label: string, start: 'start' | 'quietStart', end: 'end' | 'quietEnd') => (
    <>
      <input type="time" aria-label={label + '开始'} value={r[start]} required
        onChange={event => edit({ [start]: event.target.value })} />
      至
      <input type="time" aria-label={label + '结束'} value={r[end]} required
        onChange={event => edit({ [end]: event.target.value })} />
    </>
  )

  return (
    <>
      <h2>学习提醒</h2>
      <Toggle label="启用弱提醒" description="睡眠、隐藏、学习期间暂停，今日目标完成后停止"
        value={r.enabled} change={enabled => edit({ enabled })} />
      <small>启用后会等待一个完整间隔，再发出第一次邀请。</small>
      {r.enabled && autoSleep && r.interval >= AUTO_SLEEP_MINUTES && (
        <p className="hub-notice">桌宠闲置 {AUTO_SLEEP_MINUTES} 分钟后会自动睡眠，可能在提醒前就已休息。可以缩短间隔，或在「外观与桌宠」中关闭自动睡眠。</p>
      )}
      <Field label="提醒时段" description="支持跨午夜，起止相同表示全天">{range('提醒', 'start', 'end')}</Field>
      <Field label="免打扰时段" description="优先于提醒时段，起止相同表示不启用">
        {range('免打扰', 'quietStart', 'quietEnd')}
      </Field>
      <Field label="提醒间隔" description="5–360 分钟，连续忽略后会降低频率">
        <input type="number" aria-label="提醒间隔" value={r.interval || ''} min="5" max="360" required
          onChange={event => edit({ interval: Number(event.target.value) })} />分钟
      </Field>
      <Field label="每日上限" description="每天最多邀请 1–10 次">
        <input type="number" aria-label="每日上限" value={r.limit || ''} min="1" max="10" required
          onChange={event => edit({ limit: Number(event.target.value) })} />次
      </Field>
      <Toggle label="暂停提醒" value={r.paused} description="手动恢复前保持暂停" change={paused => edit({ paused })} />
      <Toggle label="今日不再提醒" value={r.skipDate === today}
        change={skip => edit({ skipDate: skip ? today : null })} />
    </>
  )
}

function Voice({ prefs, update, voices, dirty }: Form & { voices: string[]; dirty: boolean }) {
  const unavailable = !voices.length
  return (
    <>
      <h2>本地朗读</h2>
      <Toggle label="启用本地朗读" description="只在你点击朗读按钮时播放，使用本机日语语音"
        value={prefs.voiceEnabled} disabled={unavailable && !prefs.voiceEnabled}
        change={voiceEnabled => update({ voiceEnabled })} />
      {unavailable ? (
        <p className="hub-notice">本机暂未安装日语语音，或系统语音不可用。可在 Windows 设置的「时间和语言」中检查日语语音，再重启应用。纯文字学习不受影响。</p>
      ) : <>
        <Field label="日语语音">
          <Select value={prefs.voice} label="日语语音" change={voice => update({ voice })}>
            <option value="">自动选择本地语音</option>
            {voices.map(name => <option key={name} value={name}>{name}</option>)}
          </Select>
        </Field>
        <Field label="语速" description="从慢速到快速，0 为标准">
          <input type="range" min="-5" max="5" step="1" aria-label="语速" value={prefs.rate}
            onChange={event => update({ rate: Number(event.target.value) })} />
          <output>{prefs.rate > 0 ? '+' : ''}{prefs.rate}</output>
        </Field>
        <Field label="试听" description={dirty ? '请先保存修改' : '使用已保存的语音设置'}>
          {prefs.voiceEnabled && !dirty ?
            <Speech label="试听" text="境界値を含めて、テストケースを確認しましょう。" /> :
            <span>{dirty ? '保存后可试听' : '朗读已关闭'}</span>}
          <button type="button" className="hub-alt" onClick={() => void stopSpeech()}><Square />停止</button>
        </Field>
      </>}
    </>
  )
}

function About({ version }: { version: string }) {
  const [error, report] = useState('')
  return (
    <article className="hub-about">
      <h2>EvaMate <small>v{version}</small></h2>
      <p>面向开发者的离线桌面学习伴侣。通过原创日语技术题，练习阅读、技术判断与职场表达。</p>
      <h3>数据与隐私</h3>
      <p>学习记录和偏好保存在本机应用数据目录下的 SQLite 数据库。无需账号，不上传学习内容。表达练习不录音、不评分。</p>
      <h3>构建与依赖</h3>
      <p>桌面端使用 Tauri、Rust 与 WebView2，界面使用 React、TypeScript、Tailwind CSS、Framer Motion 和 Zustand。图标来自 Lucide。</p>
      <button className="hub-alt" type="button"
        onClick={() => { report(''); void invoke('open_project').catch(error => report(String(error))) }}>
        GitHub 项目<ExternalLink />
      </button>
      {error && <p role="alert">{error}</p>}
    </article>
  )
}

export function SettingsPage({ data }: { data: Hub }) {
  const { busy, save } = useHub()
  const [section, select] = useState<Section>('goals')
  const [patch, change] = useState<Partial<Preferences>>({})
  const prefs = { ...data.prefs, ...patch }
  const dirty = JSON.stringify(prefs) !== JSON.stringify(data.prefs)
  const form = { prefs, update: (edits: Partial<Preferences>) => change(previous => ({ ...previous, ...edits })) }
  async function submit() {
    if (!dirty || busy) return
    await save({ ...prefs, examName: prefs.examName.trim() })
    if (!useHub.getState().error) change({})
  }
  const basic = section === 'appearance' || section === 'about'
  return (
    <form className="hub-settings" onSubmit={event => { event.preventDefault(); void submit() }}>
      <Choices label="设置分类" options={sections} value={section} change={select} />
      <fieldset disabled={busy}>
        {section === 'goals' && <Goals {...form} />}
        {section === 'appearance' && <Appearance settings={data.settings} />}
        {section === 'reminder' && <Reminders {...form} today={data.metrics.today} autoSleep={data.settings.autoSleep} />}
        {section === 'voice' && <Voice {...form} dirty={dirty} voices={data.voices} />}
        {section === 'about' && <About version={data.versionName} />}
      </fieldset>
      {(!basic || dirty) && (
        <div className="hub-save" role="status">
          <span>{dirty ? '修改尚未保存' : <><Check />已保存在本机</>}</span>
          {dirty && <button type="button" className="hub-link" disabled={busy} onClick={() => change({})}>撤销修改</button>}
          <button type="submit" className="hub-primary" disabled={busy || !dirty}>
            <Save />{busy ? '保存中…' : '保存修改'}
          </button>
        </div>
      )}
    </form>
  )
}
