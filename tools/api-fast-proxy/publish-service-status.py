import http.client
import json
import os
import time
from pathlib import Path


def read_pool():
    connection = http.client.HTTPConnection('127.0.0.1', 18786, timeout=2)
    try:
        connection.request('GET', '/health')
        response = connection.getresponse()
        if response.status not in (200, 503):
            return 'unknown'
        payload = json.loads(response.read(16_384))
        ready = payload.get('ready') if isinstance(payload, dict) else None
        # The health endpoint deliberately returns 503 for a confirmed empty pool.
        if type(ready) is int:
            if ready > 0 and response.status == 200:
                return 'ready'
            if ready == 0 and response.status == 503:
                return 'empty'
    except (OSError, http.client.HTTPException, ValueError):
        pass
    finally:
        connection.close()
    return 'unknown'


def main():
    directory = Path(os.environ['RUNTIME_DIRECTORY'])
    output = directory / 'status.json'
    temporary = directory / 'status.json.tmp'
    status = previous = 'unknown'
    since = time.monotonic()

    while True:
        sample = read_pool()
        now = time.monotonic()
        if sample != previous:
            previous, since = sample, now

        if sample == 'unknown':
            status = 'unknown'
        elif sample == 'empty' and now - since >= 30:
            status = 'degraded'
        elif sample == 'ready' and (status != 'degraded' or now - since >= 60):
            status = 'normal'

        temporary.write_text(json.dumps({
            'status': status,
            'checkedAt': int(time.time() * 1000),
        }) + '\n', encoding='utf-8')
        temporary.replace(output)
        time.sleep(10)


if __name__ == '__main__':
    main()
