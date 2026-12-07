import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { routes } from '../src/router/routes.js'

function readSource(path) {
  return readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8')
}

test('registers the public install guide route without primary desktop navigation exposure', function () {
  const route = routes.find(function (item) { return item.path === '/install' })
  assert.ok(route)
  assert.equal(route.name, 'install')
  assert.equal(route.display, false)
  assert.match(route.meta.title, /添加到桌面/)
})

test('keeps a stable manual install entry in site navigation', function () {
  assert.match(readSource('../src/components/IslandSidebar.vue'), /to="\/install"/)
})

test('uses a stable manifest identity for the installed YuanHub app', function () {
  const viteConfig = readSource('../vite.config.js')
  assert.match(viteConfig, /manifest:\s*\{[\s\S]*?id:\s*'\/'/)
  assert.match(viteConfig, /display:\s*'standalone'/)
})
