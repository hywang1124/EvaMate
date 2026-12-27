import type { ReactNode } from 'react'

interface FieldProps {
  label: string
  description?: string
  children: ReactNode
}

export function Field({ label, description, children }: FieldProps) {
  return (
    <div className="hub-field">
      <div><span>{label}</span>{description && <small>{description}</small>}</div>
      <div className="hub-field-actions">{children}</div>
    </div>
  )
}

export function Toggle({ label, description, value, change, disabled }: Omit<FieldProps, 'children'> & {
  value: boolean
  change: (next: boolean) => void
  disabled?: boolean
}) {
  return (
    <Field label={label} description={description}>
      <button type="button" role="switch" aria-label={label} aria-checked={value} disabled={disabled}
        onClick={() => change(!value)}><span className="ev-track" /></button>
    </Field>
  )
}
