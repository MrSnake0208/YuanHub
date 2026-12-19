import { vi } from 'vitest'
import { mount } from '@vue/test-utils'
import CartPage from '../src/pages/tools/cart.vue'

export function renderDesktopCart({ stubTeleport = true } = {}) {
  vi.stubGlobal('innerWidth', 1440)
  vi.stubGlobal('scrollTo', vi.fn())
  return mount(CartPage, { attachTo: document.body, global: {
    stubs: { IslandSidebar: true, SiteFooter: true, DataAccountContextBar: true, Teleport: stubTeleport },
    directives: { reveal: () => {} },
  } })
}

export const addFirst = w => w.get('.crow-stepper [aria-label^="增加"]').trigger('click')
export const total = w => w.get('.wb-total-amount').text()
export const switchGame = (w, name) => w.findAll('.ver-btn').find(button => button.text().startsWith(name)).trigger('click')

export async function openPricing(w) {
  if (!w.find('.pricing-pop').exists()) await w.get('.pricing-trigger').trigger('click')
}

export function rateInput(w, code) {
  return w.findAll('.pricing-rates-grid label').find(label => label.text().startsWith(code)).get('input')
}
