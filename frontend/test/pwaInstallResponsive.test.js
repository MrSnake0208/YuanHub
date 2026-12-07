import test from 'node:test'
import assert from 'node:assert/strict'

function createStorage() {
  const values = new Map()
  return {
    getItem(key) { return values.has(key) ? values.get(key) : null },
    setItem(key, value) { values.set(key, String(value)) },
    removeItem(key) { values.delete(key) }
  }
}

function installFakeBrowser(mobileQuery) {
  const originalDescriptors = new Map()
  const windowListeners = new Map()

  class FakeMediaQueryList {
    constructor(media, matches = false) {
      this.media = media
      this.matches = matches
      this.listeners = new Set()
    }

    addEventListener(type, handler) {
      if (type === 'change') this.listeners.add(handler)
    }

    removeEventListener(type, handler) {
      if (type === 'change') this.listeners.delete(handler)
    }

    setMatches(matches) {
      if (this.matches === matches) return
      this.matches = matches
      for (const handler of this.listeners) handler({ matches, media: this.media })
    }
  }

  const media = new Map([
    [mobileQuery, new FakeMediaQueryList(mobileQuery, false)],
    ['(display-mode: standalone)', new FakeMediaQueryList('(display-mode: standalone)', false)]
  ])
  const navigatorLike = {
    userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/140 Safari/537.36',
    platform: 'MacIntel',
    maxTouchPoints: 0,
    standalone: false
  }
  const windowLike = {
    navigator: navigatorLike,
    matchMedia(query) {
      if (!media.has(query)) media.set(query, new FakeMediaQueryList(query, false))
      return media.get(query)
    },
    addEventListener(type, handler) {
      if (!windowListeners.has(type)) windowListeners.set(type, new Set())
      windowListeners.get(type).add(handler)
    },
    removeEventListener(type, handler) {
      windowListeners.get(type)?.delete(handler)
    }
  }

  for (const [name, value] of [
    ['window', windowLike],
    ['navigator', navigatorLike],
    ['localStorage', createStorage()],
    ['sessionStorage', createStorage()]
  ]) {
    originalDescriptors.set(name, Object.getOwnPropertyDescriptor(globalThis, name))
    Object.defineProperty(globalThis, name, { configurable: true, writable: true, value })
  }

  return {
    mobileMedia: media.get(mobileQuery),
    fireWindow(type, event) {
      for (const handler of windowListeners.get(type) || []) handler(event)
    },
    restore() {
      for (const [name, descriptor] of originalDescriptors) {
        if (descriptor) Object.defineProperty(globalThis, name, descriptor)
        else delete globalThis[name]
      }
    }
  }
}

test('keeps native installation available across viewport changes', async function () {
  const mobileQuery = '(max-width: 1080px)'
  const browser = installFakeBrowser(mobileQuery)
  try {
    const install = await import(`../src/utils/pwaInstall.js?responsive=${Date.now()}`)
    install.initPwaInstall()
    install.initPwaInstall()

    assert.equal(browser.mobileMedia.listeners.size, 0)
    browser.fireWindow('beforeinstallprompt', { preventDefault() {}, async prompt() {}, userChoice: Promise.resolve({ outcome: 'accepted' }) })
    for (const mobile of [false, true, false]) {
      browser.mobileMedia.setMatches(mobile)
      assert.equal(install.pwaInstallState.installable, true)
    }
    assert.equal((await install.requestPwaInstall()).outcome, 'accepted')
  } finally {
    browser.restore()
  }
})

test('reports native permission failure without claiming installation', async function () {
  const mobileQuery = '(max-width: 1080px)'
  const browser = installFakeBrowser(mobileQuery)
  try {
    const install = await import(`../src/utils/pwaInstall.js?permission-failure=${Date.now()}`)
    install.initPwaInstall()
    browser.mobileMedia.setMatches(true)
    browser.fireWindow('beforeinstallprompt', {
      preventDefault() {},
      async prompt() { throw new Error('shortcut permission denied') },
      userChoice: Promise.resolve({ outcome: 'dismissed' })
    })

    const result = await install.requestPwaInstall()
    assert.equal(result.outcome, 'failed')
    assert.match(result.error.message, /permission denied/)
    assert.equal(install.pwaInstallState.phase, 'failed')
    assert.equal(install.pwaInstallState.installed, false)
  } finally {
    browser.restore()
  }
})
