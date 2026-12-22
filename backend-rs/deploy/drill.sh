#!/usr/bin/env bash
# Run from a local Docker host. No host mounts, published ports or shared databases.
set -euo pipefail
cd "$(dirname "$0")/../.."
prefix="yh-be-drill-$(date +%s)-$$"
src=backend-rs/deploy
cleanup() {
  docker rm -fv "$prefix-app" "$prefix-mongo" "$prefix-cache" "$prefix-bin" 2>/dev/null || true
  docker network rm "$prefix" 2>/dev/null || true
  docker image rm "$prefix-build" "$prefix-system" 2>/dev/null || true
}
commit=$(git rev-parse HEAD)
if [[ -n ${DRILL_BINARY:-} ]]; then
  [[ -f $DRILL_BINARY ]]
  commit=$(git rev-parse --verify --end-of-options "${DRILL_COMMIT:?}^{commit}")
elif [[ ${1:-} != --ssh ]]; then
  docker build --target build -f "$src/Dockerfile" --build-arg YH_GIT_ID="$commit" \
    --build-arg YH_GIT_TIME="$(git show -s --format=%ct "$commit")" --build-arg YH_GIT_BRANCH=main -t "$prefix-build" .
fi
trap cleanup EXIT
docker build -t "$prefix-system" - < "$src/drill.Dockerfile"
if [[ ${1:-} == --ssh ]]; then
  docker run -d --name "$prefix-app" --network none --privileged --cgroupns=private \
    --tmpfs /run --tmpfs /run/lock --tmpfs /tmp --memory=3600m "$prefix-system"
else
docker network create --internal "$prefix"
docker run -d --pull never --name "$prefix-mongo" --network "$prefix" --network-alias mongo \
  mongo:7.0.28 --replSet rs0 --bind_ip_all
docker run -d --pull never --name "$prefix-cache" --network "$prefix" --network-alias cache redis:7.4.10-alpine3.21
docker run -d --name "$prefix-app" --network "$prefix" --privileged --cgroupns=private \
  --tmpfs /run --tmpfs /run/lock --tmpfs /tmp --memory=3600m "$prefix-system"
if [[ -n ${DRILL_BINARY:-} ]]; then
  docker cp "$DRILL_BINARY" "$prefix-app:/yuanhub-server"
else
  docker create --name "$prefix-bin" "$prefix-build"
  docker cp "$prefix-bin:/yuanhub-server" - | docker cp - "$prefix-app:/"
fi
fi
docker exec "$prefix-app" mkdir /drill
for file in upgrade.py install-upgrade.py feature-guard.py yuanhub-backend@.service \
  rust-selected.conf kotlin-selected.conf upgrade-maintenance.conf yuanhub-upgrade-boot.service drill.py drill-stub.py; do
  docker cp "$src/$file" "$prefix-app:/drill/"
done
docker cp backend/src/main/resources/yuanhub/feature-settings.tsv "$prefix-app:/drill/"
docker cp backend/deploy/yuanhub-backend@.service "$prefix-app:/drill/kotlin.service"
call() { docker exec "$prefix-app" /usr/bin/python3 -I -u /drill/drill.py "$@"; }
call setup "$commit"
if [[ ${1:-} == --ssh ]]; then
  docker exec "$prefix-app" mkdir -p /drill/scripts/deploy /drill/backend-rs/deploy
  docker cp "$src/upgrade.py" "$prefix-app:/drill/backend-rs/deploy/"
  docker cp "$src/drill-ssh.py" "$prefix-app:/drill/"
  docker cp scripts/release_gate.py "$prefix-app:/drill/scripts/"
  for file in install_backend.py backend_entry.py backend_release.py frontend_entry.py pull_release.py download_artifact.py; do
    docker cp "scripts/deploy/$file" "$prefix-app:/drill/scripts/deploy/"
  done
  docker exec "$prefix-app" /usr/bin/python3 -I -u /drill/drill-ssh.py
  exit
fi
docker exec "$prefix-mongo" mongosh --quiet --eval \
  'rs.initiate({_id:"rs0",members:[{_id:0,host:"mongo:27017"}]}); while(!db.hello().isWritablePrimary) sleep(100)'
call seed | docker exec -i "$prefix-mongo" mongosh --quiet --file /dev/stdin
call exercise
count=$(docker exec "$prefix-app" cat /drill/write-count)
[[ $count =~ ^[1-9][0-9]*$ ]]
docker exec -e COUNT="$count" "$prefix-mongo" mongosh --quiet --eval '
const expected = Array.from({length:Number(process.env.COUNT)}, (_,i)=>"ntf_drill_"+i).sort();
const actual = db.getSiblingDB("drill_hub").notifications.find({readAt:{$type:"date"}}).toArray().map(r=>r._id).sort();
const updates = db.getSiblingDB("local").getCollection("oplog.rs").aggregate([
  {$unwind:"$o.applyOps"},{$match:{"o.applyOps.ns":"drill_hub.notifications","o.applyOps.op":"u"}}
]).toArray().map(r=>r.o.applyOps.o2._id).sort();
for (const ids of [actual,updates]) {
  if (ids.length!==expected.length || ids.some((id,i)=>id!==expected[i])) throw Error("notification update mismatch");
}
print("Mongo final rows and updates",updates.length)'
call overlap_boot
docker restart --timeout 10 "$prefix-app"
call reboot
