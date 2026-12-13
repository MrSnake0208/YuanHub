"""Issue a single in-memory session for a local demo player."""
import http.client
import json
import sys

import agent


def session(mode, origin):
    if mode == "local":
        directory = agent.ROOT / ".dev"
        instance = json.loads((directory / "instance.json").read_text())
        ports = instance["ports"]
        if instance["root"] != str(agent.ROOT) or origin != f"http://127.0.0.1:{ports['frontend']}":
            raise agent.Refused("演示地址与工作树不匹配")
        user = agent.load(directory / "local-demo" / "credentials.json")
        if user["email"] != "yuanhub-demo@example.test":
            raise agent.Refused("仅支持专用演示账号")
        expected = user["id"]
        port = ports["backend"]
    elif mode == "1" and origin == "http://127.0.0.1:5173":
        directory = agent.ROOT / ".agent-test" / "default"
        data = agent.load(directory / "manifest.json")
        agent.target(data, directory)
        expected = agent.load(directory / "ready.json")["users"]["user"]
        user = data["users"]["user"]
        port = 8080
    else:
        raise agent.Refused("演示配置无效")
    # Direct loopback connection, no proxy or redirect following.
    client = http.client.HTTPConnection("127.0.0.1", port, timeout=5)

    def request(path, body=None, token=None):
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = "Bearer " + token
        client.request("POST" if body else "GET", path, json.dumps(body) if body else None, headers)
        response = client.getresponse()
        result = json.load(response)
        if response.status != 200 or result["status_code"] != 200:
            raise agent.Refused("演示登录或读取子账号失败")
        return result["data"]

    try:
        login = request("/user/login", {"email": user["email"], "password": user["password"]})
        if login["user_info"]["id"] != expected or not login["refresh_token"]:
            raise agent.Refused("演示身份异常")
        accounts = request("/v1/accounts", token=login["token"])
    finally:
        client.close()

    values = {
        "yh_auth": json.dumps(dict(userInfo=login["user_info"], accessToken=login["token"],
                                   refreshToken=login["refresh_token"])),
        "yh_account_games": json.dumps({a["id"]: a["game"] for a in accounts}),
    }
    if accounts:
        values["yh_active_account"] = accounts[0]["id"]
    storage = [{"name": key, "value": value} for key, value in values.items()]
    return {"cookies": [], "origins": [{"origin": origin, "localStorage": storage}]}


if __name__ == "__main__":
    if sys.stdout.isatty():
        sys.exit("请通过 web-test 使用沙箱登录")
    json.dump(session(*sys.argv[1:]), sys.stdout)
