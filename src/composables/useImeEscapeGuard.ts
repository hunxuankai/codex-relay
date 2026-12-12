import { onBeforeUnmount, onMounted } from 'vue'

/** 让取消组合输入的 Esc 留给输入法，避免触发弹窗关闭。 */
export function useImeEscapeGuard() {
  let composingTarget: EventTarget | null = null
  let imeEscapePressed = false

  function onCompositionStart(event: CompositionEvent) {
    composingTarget = event.target
  }

  function onCompositionEnd() {
    composingTarget = null
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' && event.code !== 'Escape') return
    const composing = event.isComposing || event.keyCode === 229 || composingTarget === event.target
    if (composing || (imeEscapePressed && event.repeat)) {
      imeEscapePressed = true
      // 保留输入法默认取消行为，只阻止应用快捷键继续处理。
      event.stopPropagation()
    } else {
      imeEscapePressed = false
    }
  }

  function onKeyup(event: KeyboardEvent) {
    if (event.key === 'Escape' || event.code === 'Escape') imeEscapePressed = false
  }

  function reset() {
    composingTarget = null
    imeEscapePressed = false
  }

  onMounted(() => {
    document.addEventListener('compositionstart', onCompositionStart, true)
    document.addEventListener('compositionend', onCompositionEnd, true)
    document.addEventListener('keydown', onKeydown, true)
    document.addEventListener('keyup', onKeyup, true)
    document.addEventListener('focusout', reset, true)
    window.addEventListener('blur', reset)
  })

  onBeforeUnmount(() => {
    document.removeEventListener('compositionstart', onCompositionStart, true)
    document.removeEventListener('compositionend', onCompositionEnd, true)
    document.removeEventListener('keydown', onKeydown, true)
    document.removeEventListener('keyup', onKeyup, true)
    document.removeEventListener('focusout', reset, true)
    window.removeEventListener('blur', reset)
    reset()
  })
}
