// 方向键只在当前菜单或按钮组内移动焦点，确认仍需 Enter 或空格。
export function moveButtonFocus(container: HTMLElement, event: KeyboardEvent) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing) return
  if (!['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return
  const buttons = Array.from(container.querySelectorAll<HTMLButtonElement>('button:enabled'))
  if (!buttons.length) return
  event.preventDefault()
  const index = buttons.findIndex(button => button === document.activeElement)
  const first = event.key === 'Home' || (event.key === 'ArrowDown' && index === -1)
  const last = event.key === 'End' || (event.key === 'ArrowUp' && index === -1)
  const step = event.key === 'ArrowUp' ? -1 : 1
  buttons.at(first ? 0 : last ? -1 : (index + step) % buttons.length)?.focus()
}
