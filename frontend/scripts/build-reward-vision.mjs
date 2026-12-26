// 需要 Python、numpy 和 opencv。两个索引按顺序去重，样图坐标按宽 720 计。
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { ITEM_CATALOG } from '../src/data/inventory/catalog.js'
import { TEMPLATE_VERSION } from '../src/utils/rewardScreenshot/version.js'

const inputs = ['REWARD_ICONS', 'REWARD_ITEMS', 'REWARD_DIGITS', 'REWARD_STAMINA_BOWL', 'REWARD_STAMINA_DIGITS', 'REWARD_YUJIN', 'REWARD_YUJIN_ALT', 'REWARD_LIUYE']
const missing = inputs.filter(key => !process.env[key])
if (missing.length) throw new Error('缺少输入路径环境变量 ' + missing.join(', '))

const binary = execFileSync(process.env.PYTHON || 'python3', ['-c', String.raw`
import os, sys, json, cv2, numpy as np
from pathlib import Path

def path(key):
    p = Path(os.environ['REWARD_' + key])
    if not p.exists():
        raise FileNotFoundError('找不到 REWARD_' + key)
    return p

def variants(rgb):
    return [cv2.resize(rgb, size, interpolation=cv2.INTER_AREA)
            for size in [(62,52), (63,52), (64,53)]]

def portrait(key, x, y):
    im = cv2.imread(str(path(key)))
    scale = 720 / im.shape[1]
    im = cv2.resize(im, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
    crop = im[y-31:y+21, x-31:x+32]
    if crop.shape != (52,63,3):
        raise ValueError('样图尺寸不符 ' + key)
    return crop

icons = {}
names = {}
for key in ['ICONS','ITEMS']:
    data = np.load(path(key))
    arrays = [data['templates_' + s] for s in ['089','090','091']] if key == 'ICONS' else None
    items = data['templates_100'] if key == 'ITEMS' else None
    for i, ident in enumerate(data['agent_ids']):
        if ident not in icons:
            names[ident] = str(data["operator_names"][i])
            icons[ident] = [a[i] for a in arrays] if arrays else variants(items[i])
if len(icons) != 187:
    raise ValueError('图标目录数量不符')
icons['char_138_yujin'] = variants(cv2.addWeighted(portrait('YUJIN',360,1155), .5,
                                                  portrait('YUJIN_ALT',491,1023), .5, 0))
icons['char_137_liuye'] = variants(portrait('LIUYE',604,802))

# 每行交错保留三分之一的 RGB 采样点。
chunks = []
for group in icons.values():
    for im in group:
        y,x = np.indices(im.shape[:2])
        chunks.append(im[(x+y)%3 == 0, ::-1].tobytes())

def digit_images(key, caps):
    root = path(key)
    for cap in caps:
        for d in range(10):
            t = cv2.imread(str(root / ('h%d' % cap) / ('%d.png' % d)), cv2.IMREAD_GRAYSCALE)
            if t is None:
                raise ValueError('数字模板不完整，请检查 REWARD_' + key)
            yield t

digits = []
for t in digit_images('DIGITS', range(13,21)):
    digits.append(t.shape)
    chunks.append(t.tobytes())

# 保留原段，追加碗的灰度和逐个带尺寸的体力数字。
bowl = cv2.imread(str(path('STAMINA_BOWL')), cv2.IMREAD_UNCHANGED)
if bowl is None or bowl.shape != (28,36) or bowl.dtype != np.uint8:
    raise ValueError('REWARD_STAMINA_BOWL 须为 36×28 的 8 位灰度 PNG')
chunks.append(bowl.tobytes())
for t in digit_images('STAMINA_DIGITS', range(19,23)):
    chunks.extend([bytes(t.shape), t.tobytes()])
print(json.dumps([list(icons), digits, names]), flush=True)
sys.stdout.buffer.write(b''.join(chunks))
`], { maxBuffer: 3_000_000 })

const end = binary.indexOf(10)
const [ids, digits, names] = JSON.parse(binary.subarray(0, end))
const items = new Map(ITEM_CATALOG.map(item => [item.id, item.name]))
names.char_138_yujin = '于禁'
names.char_137_liuye = '刘晔'
const icons = ids.map(id => {
  const entityType = id.startsWith('char_') ? 'agent' : 'item'
  const name = entityType === 'item' ? items.get(id) : names[id]
  if (entityType === 'item' && !name) throw new Error('库存目录缺少 ' + id)
  return { id, entityType, name }
})
const dir = new URL('../public/reward-vision/', import.meta.url)
mkdirSync(dir, { recursive: true })
writeFileSync(new URL(`${TEMPLATE_VERSION}.bin`, dir), Buffer.concat([
  Buffer.from(JSON.stringify({ icons, digits }) + '\n'),
  binary.subarray(end + 1)
]))
