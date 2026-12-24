import asyncio
import base64
import json
import os
import re
import time
from datetime import datetime
from urllib.parse import urlsplit

import aiohttp

from .pools import active_pools
from .schedule import ZONE, parse_snapshot


def api_base(base):
    url = urlsplit(base)
    if url.scheme != "https" or not url.hostname or url.username or url.password or url.query or url.fragment:
        raise ValueError("请设置 HTTPS API 基址")
    return base.rstrip("/")


async def fetch(base):
    base = api_base(base)
    token = os.getenv("YUANHUB_CALENDAR_BROADCAST_KEY", "")
    if not token.strip():
        raise ValueError("未配置活动播报密钥")
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=12), trust_env=False) as session:
        async with session.get(base + "/open-api/calendar/broadcast",
                               headers={"Authorization": "Bearer " + token}, allow_redirects=False) as response:
            if response.status != 200:
                raise RuntimeError(f"HTTP {response.status}")
            return parse_snapshot(await response.json(), datetime.now(ZONE))


async def fetch_pools(base, games, today):
    url = api_base(base) + "/v1/recruitment/catalog"
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=8), trust_env=False) as session:
        async def catalog(game):
            async with session.get(url, params={"game": game}, allow_redirects=False) as response:
                if response.status != 200:
                    raise RuntimeError(f"HTTP {response.status}")
                return active_pools(await response.json(), game, today)

        sections = await asyncio.gather(*(catalog(game) for game in games))
        return [row for section in sections for row in section]


def cached_avatar(path, base):
    try:
        cached = json.loads(path.read_text(encoding="utf-8"))
        if cached["base"] != base or not isinstance(cached["checked"], (int, float)):
            return None
        if cached["modified"] is not None and not isinstance(cached["modified"], str):
            return None
        data = base64.b64decode(cached["image"], validate=True)
        if data[:4] == b"RIFF" and data[8:12] == b"WEBP" and len(data) <= 96 * 1024:
            return cached
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return None


async def fetch_avatars(base, rows, directory):
    base = api_base(base)
    ids = dict.fromkeys(agent["id"] for row in rows for agent in row["agents"]
                        if re.fullmatch(r"char_[a-zA-Z0-9_]{1,80}", agent["id"] or ""))
    avatars = {}
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=4), trust_env=False,
                                     connector=aiohttp.TCPConnector(limit=4)) as session:
        async def avatar(key):
            path = directory / f"{key}.json"
            cached = cached_avatar(path, base)
            headers = {}
            if cached:
                avatars[key] = cached["image"]
                if 0 <= time.time() - cached["checked"] < 86400:
                    return
                if cached.get("modified"):
                    headers["If-Modified-Since"] = cached["modified"]
            try:
                async with session.get(f"{base}/avatar/{key}.webp", headers=headers, allow_redirects=False) as response:
                    if response.status == 200:
                        data = bytearray()
                        async for chunk in response.content.iter_chunked(16384):
                            data.extend(chunk)
                            if len(data) > 96 * 1024:
                                return
                        if data[:4] != b"RIFF" or data[8:12] != b"WEBP":
                            return
                        avatars[key] = base64.b64encode(data).decode("ascii")
                        cached = {"base": base, "image": avatars[key], "modified": response.headers.get("Last-Modified")}
                    elif response.status != 304 or not headers:
                        return
                cached["checked"] = time.time()
                directory.mkdir(exist_ok=True)
                temp = path.with_suffix(".tmp")
                temp.write_text(json.dumps(cached), encoding="utf-8")
                temp.replace(path)
            except (aiohttp.ClientError, asyncio.TimeoutError, OSError):
                pass  # Keep the last usable portrait if refresh or storage fails.

        await asyncio.gather(*(avatar(key) for key in list(ids)[:20]))
    return avatars
