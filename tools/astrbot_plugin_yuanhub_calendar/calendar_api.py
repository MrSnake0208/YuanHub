import os
from datetime import datetime
from urllib.parse import urlsplit

import aiohttp

from .schedule import ZONE, parse_snapshot


async def fetch(base):
    url = urlsplit(base)
    if url.scheme != "https" or not url.hostname or url.username or url.password or url.query or url.fragment:
        raise ValueError("请设置 HTTPS API 基址")
    token = os.getenv("YUANHUB_CALENDAR_BROADCAST_KEY", "")
    if not token.strip():
        raise ValueError("未配置活动播报密钥")
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=12), trust_env=False) as session:
        async with session.get(base.rstrip("/") + "/open-api/calendar/broadcast",
                               headers={"Authorization": "Bearer " + token}, allow_redirects=False) as response:
            if response.status != 200:
                raise RuntimeError(f"HTTP {response.status}")
            return parse_snapshot(await response.json(), datetime.now(ZONE))
