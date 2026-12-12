import { flushPromises, mount } from '@vue/test-utils'
import { ElDialog, ElInput } from 'element-plus'
import { defineComponent, h, shallowRef } from 'vue'
import { afterEach, describe, expect, it } from 'vitest'
import { useImeEscapeGuard } from './useImeEscapeGuard'

const GuardHost = defineComponent({
  setup() {
    useImeEscapeGuard()
    const open = shallowRef(true)
    return () => h(ElDialog, {
      modelValue: open.value,
      'onUpdate:modelValue': (value: boolean) => { open.value = value },
      title: '输入法测试',
    }, () =>
      h(ElInput, { modelValue: '已填写的内容', name: 'draft' }),
    )
  },
})

const mounted: Array<{ unmount(): void }> = []

afterEach(() => {
  mounted.splice(0).forEach((wrapper) => wrapper.unmount())
})

async function mountDialog() {
  const wrapper = mount(GuardHost, {
    attachTo: document.body,
    global: { stubs: { transition: false } },
  })
  mounted.push(wrapper)
  await flushPromises()
  const input = wrapper.get<HTMLInputElement>('[name="draft"]')
  input.element.focus()
  return { wrapper, input, dialog: wrapper.getComponent(ElDialog) }
}

function escape(target: EventTarget, init: KeyboardEventInit = {}) {
  const event = new KeyboardEvent('keydown', {
    key: 'Escape', code: 'Escape', bubbles: true, cancelable: true, ...init,
  })
  target.dispatchEvent(event)
  return event
}

describe('useImeEscapeGuard', () => {
  it.each([
    { key: 'Escape', code: '' },
    { key: '', code: 'Escape' },
  ])('lets ordinary Escape close the dialog with key=$key and code=$code', async (init) => {
    const { input, dialog } = await mountDialog()
    const event = escape(input.element, init)
    await flushPromises()
    expect(event.defaultPrevented).toBe(false)
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('keeps the real dialog open during composition without cancelling the IME default action', async () => {
    const { input, dialog } = await mountDialog()
    const event = escape(input.element, { isComposing: true })
    await flushPromises()

    expect(event.defaultPrevented).toBe(false)
    expect(dialog.emitted('close')).toBeUndefined()
    expect(input.element.value).toBe('已填写的内容')

    await input.trigger('compositionend')
    await input.trigger('keyup', { key: 'Escape', code: 'Escape' })
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('uses composition events when the keyboard event omits isComposing', async () => {
    const { input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toBeUndefined()

    await input.trigger('compositionend')
    await input.trigger('keyup', { key: 'Escape', code: 'Escape' })
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('honors the IME compatibility keyCode when composition events and isComposing are absent', async () => {
    const { input, dialog } = await mountDialog()
    const event = escape(input.element, { key: 'Process', keyCode: 229 })
    await flushPromises()
    expect(event.defaultPrevented).toBe(false)
    expect(dialog.emitted('close')).toBeUndefined()

    await input.trigger('keyup', { key: 'Escape', code: 'Escape' })
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('ignores repeats of the Escape that cancelled composition until the key is released', async () => {
    const { input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    escape(input.element, { isComposing: true })
    await input.trigger('compositionend')
    escape(input.element, { repeat: true })
    await flushPromises()
    expect(dialog.emitted('close')).toBeUndefined()

    await input.trigger('keyup', { key: 'Escape', code: 'Escape' })
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('clears unfinished composition when focus leaves the input', async () => {
    const { input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    await input.trigger('focusout')
    input.element.focus()
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('clears unfinished composition when the window loses focus', async () => {
    const { input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    window.dispatchEvent(new Event('blur'))
    escape(input.element)
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('keeps other keyboard events available during composition', async () => {
    const { input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    let received = 0
    const onKeydown = () => { received += 1 }
    input.element.addEventListener('keydown', onKeydown)
    try {
      const event = new KeyboardEvent('keydown', {
        key: 'Enter', code: 'Enter', isComposing: true, bubbles: true, cancelable: true,
      })
      input.element.dispatchEvent(event)
      await flushPromises()
      expect(received).toBe(1)
      expect(event.defaultPrevented).toBe(false)
      expect(dialog.emitted('close')).toBeUndefined()
    } finally {
      input.element.removeEventListener('keydown', onKeydown)
    }
  })

  it('still allows the explicit close button during composition', async () => {
    const { wrapper, input, dialog } = await mountDialog()
    await input.trigger('compositionstart')
    await wrapper.get('button[aria-label="Close this dialog"]').trigger('click')
    await flushPromises()
    expect(dialog.emitted('close')).toEqual([[]])
  })

  it('stops intercepting IME Escape after the guard host is unmounted', async () => {
    const { wrapper, input } = await mountDialog()
    await input.trigger('compositionstart')
    wrapper.unmount()
    mounted.splice(mounted.indexOf(wrapper), 1)

    const outside = document.createElement('input')
    document.body.append(outside)
    let received = 0
    const onKeydown = () => { received += 1 }
    document.addEventListener('keydown', onKeydown)
    try {
      escape(outside, { isComposing: true })
      expect(received).toBe(1)
    } finally {
      document.removeEventListener('keydown', onKeydown)
      outside.remove()
    }
  })
})
