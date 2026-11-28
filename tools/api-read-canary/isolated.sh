#!/usr/bin/env bash
set -euo pipefail
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || :; done
  wait || :
}
trap cleanup EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost -addext subjectAltName=DNS:localhost -keyout key.pem -out cert.pem 2>/dev/null
sed -e '/map "\$request_method:\$request_uri"/a\    ~^GET:/fixture\\? 3;' \
    -e '/map \$host \$yuanhub_read_private_enabled/a\    127.0.0.1 1;' \
    -e '/map "\$yuanhub_read_route\$yuanhub_read_anonymous/a\    ~^3[01]11[01][01]$ 1;' nginx-http.conf > fixture-http.conf
sed "s@/var/log/nginx/@$PWD/@" nginx-server.conf > fixture-server.conf
cat > nginx.conf <<CONF
pid $PWD/nginx.pid;
error_log $PWD/nginx-error.log crit;
events {}
http {
    access_log off;
    client_body_temp_path $PWD/body;
    proxy_temp_path $PWD/proxy;
    fastcgi_temp_path $PWD/fastcgi;
    uwsgi_temp_path $PWD/uwsgi;
    scgi_temp_path $PWD/scgi;
    include $PWD/fixture-http.conf;
    server {
        listen 127.0.0.1:18788;
        proxy_ssl_verify on;
        proxy_ssl_server_name on;
        proxy_ssl_name localhost;
        proxy_ssl_trusted_certificate $PWD/cert.pem;
        include $PWD/fixture-server.conf;
        location / {
            recursive_error_pages on;
            error_page 418 = @yuanhub_read_fast;
            if (\$yuanhub_read_fast) { return 418; }
            proxy_pass https://127.0.0.1:18787;
            proxy_next_upstream off;
        }
        location @yuanhub_read_origin {
            proxy_pass https://127.0.0.1:18787;
            proxy_next_upstream off;
        }
    }
}
CONF
nginx -t -p "$PWD" -c "$PWD/nginx.conf"
nginx -p "$PWD" -c "$PWD/nginx.conf" -g 'daemon off;' &
pids+=("$!")
node fixture.mjs origin &
pids+=("$!")
node fixture.mjs &
pids+=("$!")
ready() {
  for i in {1..40}; do
    if curl -fsS http://127.0.0.1:18786/health 2>/dev/null | grep -q '"ready":4'; then return; fi
    sleep .1
  done
  return 1
}
req() {
  curl -sS --max-time 3 -D "$1.headers" -o "$1.body" "${@:3}" "http://127.0.0.1:18788$2"
}
route() { grep -qi "^X-Fixture-Route: $2" "$1.headers"; }
ready
catalog='/v1/recruitment/catalog?game=%E5%A6%82%E9%B8%A2&_rev=fixture-1'
marker='X-YuanHub-Read-Canary: replace-with-window-marker'
req control "$catalog"
req fast "$catalog" -H "$marker"
route control origin
route fast fast
cmp control.body fast.body
grep -qi '^Cache-Control: private, no-store' fast.headers
test "$(grep -ci '^Set-Cookie:' fast.headers)" -eq 2
for status in 401 403 429 502 504; do
  req "status-$status" "/fixture?status=$status" -H "$marker"
  route "status-$status" fast
  grep -q "^HTTP/1.1 $status " "status-$status.headers"
done
for identity in A B; do
  path="/fixture?account_id=fixture-$identity&value=%2B%26"
  identity_headers=(-H "Authorization: Bearer fixture-$identity" -H "Cookie: session=fixture-$identity")
  req "original-$identity" "$path" "${identity_headers[@]}"
  req "preferred-$identity" "$path" -H "$marker" "${identity_headers[@]}"
  route "preferred-$identity" fast
  cmp "original-$identity.body" "preferred-$identity.body"
  req "fallback-$identity" "$path&mode=timeout" -H "$marker" "${identity_headers[@]}"
  req "timeout-control-$identity" "$path&mode=timeout" "${identity_headers[@]}"
  route "fallback-$identity" origin
  cmp "fallback-$identity.body" "timeout-control-$identity.body"
done
! cmp -s preferred-A.body preferred-B.body
private_paths=(
  '/v1/operator/organization?account_id=fixture-A'
  '/v1/operator/reserve-workspace?account_id=fixture-A'
  '/v1/recruitment/archive?account_id=fixture-A'
  '/v1/inventory/current?account_id=fixture-A&entity_type=item'
  '/v1/activity-calendar?game=%E5%A6%82%E9%B8%A2&from=2026-11-01&to=2026-11-30&category=ACTIVITY'
  '/v1/achievements/catalog?game=%E5%A6%82%E9%B8%A2'
  '/v1/achievements/archive?account_id=fixture-A'
  '/v1/bonds/catalog?game=%E4%BB%A3%E5%8F%B7%E9%B8%A2'
  '/v1/bonds/archive?account_id=fixture-A'
  '/v1/today/preferences/mobile'
)
for path in "${private_paths[@]}"; do
  auth=(-H 'Authorization: Bearer fixture-A' -H 'Cookie: session=fixture-A')
  req private-control "$path" "${auth[@]}"
  req private-fast "$path" -H "$marker" "${auth[@]}"
  route private-fast fast
  cmp private-control.body private-fast.body
  grep -qi '^Cache-Control: private, no-store' private-fast.headers
done
req account-denied '/v1/inventory/current?account_id=fixture-B' -H "$marker" -H 'Authorization: Bearer fixture-A'
route account-denied fast
grep -q '^HTTP/1.1 403 ' account-denied.headers
req private-anonymous "${private_paths[0]}" -H "$marker"
route private-anonymous origin
req private-timeout-control "${private_paths[0]}" -H 'Authorization: Bearer fixture-timeout'
req private-timeout "${private_paths[0]}" -H "$marker" -H 'Authorization: Bearer fixture-timeout'
route private-timeout origin
cmp private-timeout-control.body private-timeout.body
req seeded '/v1/operator/current?account_id=fixture-A' -H "$marker" -H 'Authorization: Bearer fixture-A'
route seeded origin
req malformed "${private_paths[0]}&account_id=fixture-B" -H "$marker" -H 'Authorization: Bearer fixture-A'
route malformed origin
req private-write "${private_paths[0]}" -H "$marker" -H 'Authorization: Bearer fixture-A' -X PUT -d fixture
route private-write origin
req anonymous "$catalog" -H "$marker" -H 'Authorization: Bearer fixture-A'
route anonymous origin
req range "$catalog" -H "$marker" -H 'Range: bytes=0-1'
route range origin
req sse "$catalog" -H "$marker" -H 'Accept: text/event-stream'
route sse origin
req write "$catalog" -H "$marker" -X POST -d fixture
route write origin
req counts /counts
grep -Fq "\"$catalog\":1" counts.body
req partial '/fixture?mode=truncate' -H "$marker"
route partial origin
req body-stall '/fixture?mode=body-stall' -H "$marker"
route body-stall origin
ready
req progress '/fixture?mode=progress' -H "$marker"
route progress fast
test "$(cat progress.body)" = abcd
req total '/fixture?mode=total' -H "$marker"
route total origin
ready
load_pids=()
for i in {1..4}; do
  req "load-$i" '/fixture?mode=load' -H "$marker" &
  load_pids+=("$!")
done
sleep .10
req saturation '/fixture?mode=load' -H "$marker"
route saturation origin
for pid in "${load_pids[@]}"; do wait "$pid"; done
for i in {1..4}; do route "load-$i" fast; done
curl -fsS http://127.0.0.1:18786/health | tee healthy.json
grep -q '"headerTimeout":3' healthy.json
grep -q '"bodyIdleTimeout":1' healthy.json
grep -q '"bodyTimeout":1' healthy.json
grep -q '"bodyError":1' healthy.json
kill "${pids[2]}"
wait "${pids[2]}" 2>/dev/null || :
node fixture.mjs empty &
pids[2]=$!
sleep .3
req empty "$catalog" -H "$marker"
route empty origin
curl -sS http://127.0.0.1:18786/health | tee empty.json
kill "${pids[2]}"
wait "${pids[2]}" 2>/dev/null || :
node fixture.mjs down &
pids[2]=$!
sleep .3
req stalled "$catalog" -H "$marker"
route stalled origin
kill "${pids[2]}"
wait "${pids[2]}" 2>/dev/null || :
req refused "$catalog" -H "$marker"
route refused origin
printf '\nPASS: isolated routing, framing, identity, statuses, saturation, timeout, refused connection and single POST\n'
