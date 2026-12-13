import { execFileSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import dotenv from 'dotenv'

export const TOOL_ROOT = fileURLToPath(new URL('../', import.meta.url))
export const REPO_ROOT = resolve(TOOL_ROOT, '../..')
dotenv.config({ path: resolve(TOOL_ROOT, '.env') })

export const ARTIFACT_ROOT = resolve(REPO_ROOT, '.test-artifacts/web-test')
export const AUTH_STATE_PATH = resolve(ARTIFACT_ROOT, 'auth-state.json')
export const MIDSCENE_RUN_DIR = resolve(TOOL_ROOT,
  process.env.MIDSCENE_RUN_DIR?.trim() || resolve(ARTIFACT_ROOT, 'midscene'))

export function resolveBaseUrl() {
  let value = process.env.BASE_URL?.trim()
  if (!value) {
    try {
      const output = execFileSync(resolve(REPO_ROOT, 'dev.sh'), ['--print-env'], {
        cwd: REPO_ROOT, encoding: 'utf8', timeout: 5000, stdio: ['ignore', 'pipe', 'pipe'],
      })
      value = output.match(/^Frontend:[ \t]+(https?:\/\/\S+)/m)?.[1]
    } catch {
      // dev.sh 不可用时使用本地默认端口。
    }
  }

  const address = value || 'http://127.0.0.1:5173'
  const url = URL.canParse(address) ? new URL(address) : null
  if (!url || !['http:', 'https:'].includes(url.protocol) || url.username ||
    url.password || url.search || url.hash || url.pathname !== '/') {
    throw new Error('BASE_URL 必须是无凭据、路径、查询参数或片段的 HTTP(S) 站点地址')
  }
  return url.origin
}

export function resolveStorageStatePath() {
  if (demoEnabled) return null
  const configured = process.env.STORAGE_STATE?.trim()
  if (configured) {
    const path = resolve(TOOL_ROOT, configured)
    if (!existsSync(path)) throw new Error('STORAGE_STATE 指定的登录态文件不存在')
    return path
  }
  return existsSync(AUTH_STATE_PATH) ? AUTH_STATE_PATH : null
}

export function resolveBrowserChannel() {
  return (process.env.BROWSER_CHANNEL ?? 'chrome').trim() || undefined
}

export function hasMidsceneAuthConfig() {
  const env = process.env
  return env.MIDSCENE_MODEL_AUTH_MODE?.trim() === 'siwc' ||
    Boolean(env.MIDSCENE_MODEL_BASE_URL?.trim() || env.MIDSCENE_MODEL_API_KEY?.trim() || env.OPENAI_API_KEY?.trim())
}

const demoMode = process.env.WEB_TEST_DEMO?.trim()
export const demoEnabled = ['1', 'local'].includes(demoMode) && !process.env.STORAGE_STATE?.trim()

export function demoStorageState() {
  if (!demoEnabled) throw new Error('未启用演示登录')
  const origin = resolveBaseUrl()
  const script = resolve(REPO_ROOT, 'scripts/agent-test/web_state.py')
  try {
    return JSON.parse(execFileSync('python3', ['-B', script, demoMode, origin], {
      encoding: 'utf8', timeout: 20000, stdio: ['ignore', 'pipe', 'pipe'],
    }))
  } catch {
    if (demoMode === 'local') throw new Error('演示登录失败，请检查当前工作树开发服务、地址和本机演示账号配置')
    throw new Error('演示登录失败，请确认默认沙箱已就绪。启动命令为 python3 scripts/agent-test/agent.py start')
  }
}
