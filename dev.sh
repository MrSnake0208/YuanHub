#!/usr/bin/env bash
#
# 一键启动开发环境：同时运行后端 (backend) + 前端 (frontend)
#
# 用法:
#   ./dev.sh          # 同时启动后端 + 前端（共用本机 Mongo/Redis 开发数据）
#   ./dev.sh preview  # 自动准备依赖并监听所有网卡，供 Orca 默认终端使用
#   ./dev.sh domestic # 国内站本机预览，复用当前树的后端，独立前端端口
#   ./dev.sh containers # 显式使用本树私有 Mongo/Redis 容器
#   ./dev.sh beta     # 同时启动后端 + 前端（隔离的本地内测模式）
#   tunnel 模式需单独授权配置每树 ingress；当前默认拒绝复用旧 Tunnel
#   ./dev.sh backend  # 只启动后端
#   ./dev.sh frontend # 只启动前端
#
# 说明:
#   - 默认 Rust（Rust 2024 工具链和 Cargo），YUANHUB_DEV_BACKEND=kotlin ./dev.sh 切换到 Kotlin（JDK 21 和 Gradle Wrapper）
#   - agent-test 自动使用 Kotlin。两种后端均在 backend/ 中运行
#   - 后端源码变化后会等待 2 秒，编译成功才自动重启；编译失败时保留当前后端
#   - 前端是 Vue3 + Vite 项目，用 npm run dev 启动
#   - 后端固定 local profile 与共享本机 Mongo/Redis；忽略继承的生产连接配置
#
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
BACKEND_DIR="$ROOT_DIR/backend"
FRONTEND_DIR="$ROOT_DIR/frontend"
RUST_DIR="$ROOT_DIR/backend-rs"
BACKEND_KIND="${YUANHUB_DEV_BACKEND-rust}"
case "$BACKEND_KIND" in
    rust|kotlin) ;;
    *) echo "错误: YUANHUB_DEV_BACKEND 只能为 rust 或 kotlin" >&2; exit 1 ;;
esac
if [[ "${YUANHUB_AGENT_TEST:-}" == true ]]; then
    BACKEND_KIND=kotlin
fi
if [[ "${1:-}" == preview ]]; then
    exec python3 "$ROOT_DIR/scripts/dev_preview.py"
fi
if [[ "${1:-}" == domestic ]]; then
    if [[ $# != 1 || "${YUANHUB_AGENT_TEST:-}" == true ]]; then
        echo "请单独运行 ./dev.sh domestic，不与其他模式混用。" >&2
        exit 1
    fi
    if [[ ! -d "$FRONTEND_DIR/node_modules" || ! -r "$ROOT_DIR/.dev/domestic-preview.json" ]]; then
        echo "国内站预览需要本树前端依赖和 .dev/domestic-preview.json，见 docs/monorepo-operations.md。" >&2
        exit 1
    fi
    cd "$ROOT_DIR"
    # 预览进程只需要应用端口，不读取或导出数据库凭据。
    ports="$(python3 - <<'PY'
from pathlib import Path
from scripts.worktree_env import check_port, configuration
ports = configuration(Path.cwd())['ports']
preview = ports['frontend'] + 13000
try:
    check_port('127.0.0.1', preview)
except RuntimeError as error:
    raise SystemExit(str(error))
print(preview, ports['backend'])
PY
)"
    read -r preview_port backend_port <<< "$ports"
    cd "$FRONTEND_DIR"
    printf '国内站预览（本机） http://127.0.0.1:%s/login\n' "$preview_port"
    printf '协议审阅稿 http://127.0.0.1:%s/_domestic/terms\n' "$preview_port"
    printf '隐私审阅稿 http://127.0.0.1:%s/_domestic/privacy\n' "$preview_port"
    printf '复用本机后端 http://127.0.0.1:%s，保存操作会写入开发数据。\n' "$backend_port"
    exec env -i HOME="$HOME" PATH="$PATH" \
        YUANHUB_FRONTEND_PORT="$preview_port" YUANHUB_DEV_API_TARGET="http://127.0.0.1:$backend_port" \
        YUANHUB_SITE_CONFIG= VITE_API_BASE= \
        npm run dev -- --config vite.domestic.config.mjs --mode domestic
fi
DATA_MODE=local
if [[ "${1:-}" == containers ]]; then
    DATA_MODE=containers
    shift
fi

# The opt-in agent launcher supplies a protected manifest, verified before datasource creation.
agent_test_json=""
if [[ "${YUANHUB_AGENT_TEST:-}" == true ]]; then
    agent_test_json="${SPRING_APPLICATION_JSON:?Agent launcher must supply its protected configuration}"
fi

# Ignore inherited live-service credentials; application ports belong to this tree; databases are shared local services.
for name in $(compgen -e); do
    case "$name" in SPRING_*|SHARE_*|DEBUG_*|YUANHUB_BETA_*|YUANHUB_OPENAPI_STORAGE_KEY|YUANHUB_RELEASE_METADATA_TOKEN|JAVA_TOOL_OPTIONS|JDK_JAVA_OPTIONS) unset "$name" ;; esac
done
worktree_exports="$(cd "$ROOT_DIR" && python3 scripts/worktree_env.py "$DATA_MODE")"
eval "$worktree_exports"
if [[ -n "${YUANHUB_LOCAL_COS_ENV:-}" && "${YUANHUB_AGENT_TEST:-}" != true ]]; then
    if [[ ! -f "$YUANHUB_LOCAL_COS_ENV" || ! -r "$YUANHUB_LOCAL_COS_ENV" ]]; then
        printf '错误: YUANHUB_LOCAL_COS_ENV 指向的文件不存在或不可读\n' >&2
        exit 1
    fi
    cos_env_count=0
    while IFS= read -r cos_env_line || [[ -n "$cos_env_line" ]]; do
        cos_env_line="${cos_env_line%$'\r'}"
        if [[ "$cos_env_line" =~ ^(SHARE_COS_[A-Z_]+)=(.*)$ ]]; then
            cos_env_value="${BASH_REMATCH[2]}"
            cos_env_value="${cos_env_value#"${cos_env_value%%[!$' \t']*}"}"
            cos_env_value="${cos_env_value%"${cos_env_value##*[!$' \t']}"}"
            export "${BASH_REMATCH[1]}=$cos_env_value"
            cos_env_count=$((cos_env_count + 1))
        fi
    done < "$YUANHUB_LOCAL_COS_ENV"
    printf '已从 YUANHUB_LOCAL_COS_ENV 载入 %s 个 COS 配置项\n' "$cos_env_count"
fi
if [[ -n "$agent_test_json" ]]; then
    YUANHUB_AGENT_CONFIG="$agent_test_json" python3 - "$ROOT_DIR" <<'CHECK_AGENT'
import json, os, runpy, sys
agent = runpy.run_path(sys.argv[1] + '/scripts/agent-test/agent.py')
agent['validate_launch'](json.loads(os.environ['YUANHUB_AGENT_CONFIG']))
CHECK_AGENT
    export SPRING_PROFILES_ACTIVE=local,agent-test SPRING_APPLICATION_JSON="$agent_test_json"
    export SERVER_PORT=8080 MANAGEMENT_SERVER_PORT=8080 YUANHUB_FRONTEND_PORT=5173
    export YUANHUB_DEV_API_TARGET=http://127.0.0.1:8080
fi
if [[ "${1:-}" == "--print-env" ]]; then
    printf 'Worktree: %s\nFrontend: http://127.0.0.1:%s\nBackend: %s\nCompose: %s\n' "$ROOT_DIR" "$YUANHUB_FRONTEND_PORT" "$YUANHUB_DEV_API_TARGET" "$COMPOSE_PROJECT_NAME"
    printf 'Database mode: %s\n' "$DATA_MODE"
    exit 0
fi

SERVICE_MODE="all"
BETA_LOCAL_TEST=0
TUNNEL_ENABLED=0
TUNNEL_NAME="${YUANHUB_TUNNEL_NAME:-yuanhub-preview}"
TUNNEL_HOST="${YUANHUB_TUNNEL_HOST:-hubf.maayuan.fun}"
TUNNEL_CONFIG="${YUANHUB_CLOUDFLARED_CONFIG:-$HOME/.cloudflared/config.yml}"
TUNNEL_API_TARGET="${YUANHUB_TUNNEL_API_TARGET:-http://127.0.0.1:8080}"


for arg in "$@"; do
    case "$arg" in
        all)
            SERVICE_MODE="all"
            ;;
        beta)
            BETA_LOCAL_TEST=1
            ;;
        tunnel|t)
            TUNNEL_ENABLED=1
            ;;
        backend|b)
            SERVICE_MODE="backend"
            ;;
        frontend|f)
            SERVICE_MODE="frontend"
            ;;
        *)
            echo "未知模式: $arg" >&2
            echo "可用参数: all, beta, tunnel, backend, frontend" >&2
            exit 1
            ;;
    esac
done

# ANSI 颜色
COLOR_BACKEND='\033[1;34m'   # 蓝
COLOR_FRONTEND='\033[1;32m'  # 绿
COLOR_RESET='\033[0m'

pids=()
backend_supervisor=""
BACKEND_DEBOUNCE_SECONDS=2

log() {
    local color="$1"
    local name="$2"
    local msg="$3"
    echo -e "${color}[$name]${COLOR_RESET} $msg"
}

backend_source_state() {
    # macOS stat: 用 mtime/ctime/大小/inode 生成轻量状态，避免持续读取源码内容。
    local paths=("$BACKEND_DIR/src/main")
    if [[ "$BACKEND_KIND" == rust ]]; then
        paths=("$RUST_DIR" "$BACKEND_DIR/src/main/resources"
               \( -path "$RUST_DIR/target" -o -path "$rust_target" \) -prune -o
               \( -name '*.rs' -o -name Cargo.toml -o -name Cargo.lock -o -path '*/resources/*' \) )
    fi
    find "${paths[@]}" -type f -exec stat -f '%m:%c:%z:%i:%N' {} + 2>/dev/null \
        | LC_ALL=C sort \
        | cksum
}

start_backend() {
    if [[ "$BACKEND_KIND" == rust ]]; then
        if ! command -v cargo >/dev/null 2>&1; then
            echo "错误: 未找到 cargo，请安装支持 Rust 2024 的 Rust 工具链，或设置 YUANHUB_DEV_BACKEND=kotlin。" >&2
            return 1
        fi
    elif [[ ! -f "$BACKEND_DIR/gradlew" ]]; then
        echo -e "${COLOR_BACKEND}错误: 未找到 $BACKEND_DIR/gradlew, 跳过后端${COLOR_RESET}" >&2
        return 1
    fi
    if [[ ! -d "$BACKEND_DIR/src/main" ]]; then
        echo -e "${COLOR_BACKEND}错误: 未找到 $BACKEND_DIR/src/main, 跳过后端${COLOR_RESET}" >&2
        return 1
    fi

    log "$COLOR_BACKEND" "后端" "启动中: $BACKEND_KIND (profile: ${SPRING_PROFILES_ACTIVE:-local}, 目录: $BACKEND_DIR)"
    if (( BETA_LOCAL_TEST == 1 )); then
        log "$COLOR_BACKEND" "后端" "本地内测模式：使用隔离活动 yuanhub-beta-local，不读写正式内测报名资格"
    fi
    log "$COLOR_BACKEND" "后端" "源码监听已启用：静默 ${BACKEND_DEBOUNCE_SECONDS}s 后编译，成功才重启"

    (
        cd "$BACKEND_DIR" || exit 1
        export SPRING_PROFILES_ACTIVE="${SPRING_PROFILES_ACTIVE:-local}"

        backend_pid=""
        cargo_pid=""
        running="$ROOT_DIR/.dev/backend-running"
        if [[ "$BACKEND_KIND" == rust ]]; then
            rust_target="${CARGO_TARGET_DIR:-target}"
            [[ "$rust_target" == /* ]] || rust_target="$RUST_DIR/$rust_target"
            backend_cmd=("$running")
        else
            backend_cmd=(java -jar "$running.jar")
        fi

        build_rust() {
            local status=0 tmp
            # 用 wait 让监听进程在编译期间也能及时处理 TERM。
            (cd "$RUST_DIR" && exec cargo build --locked -p yuanhub-server --bin yuanhub-server) &
            cargo_pid=$!
            wait "$cargo_pid" || status=$?
            cargo_pid=""
            (( status == 0 )) || return "$status"
            # macOS 上不能原地改写仍在执行的二进制。
            tmp="$(mktemp "$running.XXXXXX")" || return 1
            cp -p "$rust_target/debug/yuanhub-server" "$tmp" && mv -f "$tmp" "$running"
        }

        # Kotlin 2.2's daemon argument-file path escaping breaks Chinese worktree names.
        gradle=(./gradlew -Pkotlin.compiler.execution.strategy=in-process)

        build_backend() {
            if [[ "$BACKEND_KIND" == rust ]]; then
                build_rust
                return $?
            fi
            "${gradle[@]}" bootJar --console=plain || return $?
            jars=()
            for candidate in build/libs/*.jar; do
                [[ -f "$candidate" && "$candidate" != *-plain.jar ]] && jars+=("$candidate")
            done
            [[ "${#jars[@]}" == 1 ]] || { echo 'Expected one bootJar in build/libs; remove obsolete artifacts explicitly' >&2; return 1; }
        }

        launch_backend() {
            if [[ "$BACKEND_KIND" == kotlin ]]; then
                cp "${jars[0]}" "$running.jar" || return $?
            fi

            if (( BETA_LOCAL_TEST == 1 )); then
                YUANHUB_BETA_LOCAL_TEST=true \
                YUANHUB_BETA_CAMPAIGN_ID=yuanhub-beta-local \
                    "${backend_cmd[@]}" &
            else
                "${backend_cmd[@]}" &
            fi
            backend_pid=$!
        }

        stop_backend() {
            if [[ -n "$backend_pid" ]] && kill -0 "$backend_pid" 2>/dev/null; then
                kill -TERM "$backend_pid" 2>/dev/null || true
                wait "$backend_pid" 2>/dev/null || true
            fi
        }

        shutdown_backend_supervisor() {
            trap '' INT TERM
            if [[ -n "$cargo_pid" ]]; then
                kill -TERM "$cargo_pid" 2>/dev/null || true
            fi
            stop_backend
            if [[ -n "$cargo_pid" ]]; then
                wait "$cargo_pid" 2>/dev/null || true
            fi
            exit 0
        }

        trap shutdown_backend_supervisor INT TERM

        build_backend || exit $?
        launch_backend

        last_state="$(backend_source_state)"
        pending_restart=0
        last_change_at=$SECONDS

        while kill -0 "$backend_pid" 2>/dev/null; do
            sleep 0.5

            current_state="$(backend_source_state)"
            if [[ "$current_state" != "$last_state" ]]; then
                last_state="$current_state"
                pending_restart=1
                last_change_at=$SECONDS
            fi

            if (( pending_restart == 1 && SECONDS - last_change_at >= BACKEND_DEBOUNCE_SECONDS )); then
                pending_restart=0
                log "$COLOR_BACKEND" "后端" "检测到源码变化，正在编译..."

                if build_backend; then
                    log "$COLOR_BACKEND" "后端" "编译成功，正在重启 $BACKEND_KIND..."
                    stop_backend
                    launch_backend
                    log "$COLOR_BACKEND" "后端" "重启完成 (pid: $backend_pid)"
                else
                    log "$COLOR_BACKEND" "后端" "编译失败，保留当前运行中的后端；下次源码变化后会再次尝试"
                fi
            fi
        done

        wait "$backend_pid" 2>/dev/null || true
    ) &
    backend_supervisor=$!
    pids+=("$backend_supervisor")
}

start_frontend() {
    if [[ ! -d "$FRONTEND_DIR/node_modules" ]]; then
        echo -e "${COLOR_FRONTEND}错误: 未找到 $FRONTEND_DIR/node_modules, 请先 npm install${COLOR_RESET}" >&2
        return 1
    fi
    log "$COLOR_FRONTEND" "前端" "启动中: npm run dev (目录: $FRONTEND_DIR)"
    (
        cd "$FRONTEND_DIR" || exit 1
        if (( TUNNEL_ENABLED == 1 )); then
            YUANHUB_TUNNEL_HOST="$TUNNEL_HOST" \
            YUANHUB_TUNNEL_API_TARGET="$TUNNEL_API_TARGET" \
                exec npm run dev:tunnel
        else
            exec npm run dev
        fi
    ) &
    pids+=($!)
}

require_tunnel() {
    if ! command -v cloudflared >/dev/null 2>&1; then
        echo "错误: 未安装 cloudflared。请先执行: brew install cloudflared" >&2
        exit 1
    fi
    if [[ ! -f "$TUNNEL_CONFIG" ]]; then
        echo "错误: 未找到 Cloudflare Tunnel 配置: $TUNNEL_CONFIG" >&2
        echo "请先按 docs/local-preview-cloudflare.md 完成一次性 Named Tunnel 配置。" >&2
        exit 1
    fi
}

start_tunnel() {
    log "$COLOR_FRONTEND" "Tunnel" "启动中: $TUNNEL_HOST -> http://127.0.0.1:5173 (tunnel: $TUNNEL_NAME)"
    (
        exec cloudflared tunnel --config "$TUNNEL_CONFIG" run "$TUNNEL_NAME"
    ) &
    pids+=($!)
}

cleanup() {
    local status=$?
    trap - EXIT
    trap '' INT TERM
    echo ""
    echo "正在关闭所有开发进程..."
    for pid in ${pids[@]+"${pids[@]}"}; do
        if kill -0 "$pid" 2>/dev/null; then
            kill -TERM -"$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
        fi
    done
    if [[ "$BACKEND_KIND" == rust && -n "$backend_supervisor" ]]; then
        # Rust 自行限制排空时间为 30 秒，等监听进程回收服务。
        wait "$backend_supervisor" 2>/dev/null || true
    fi
    sleep 1
    for pid in ${pids[@]+"${pids[@]}"}; do
        if kill -0 "$pid" 2>/dev/null; then
            kill -KILL -"$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null
        fi
    done
    echo "已全部停止。"
    exit "$status"
}

if (( TUNNEL_ENABLED == 1 )); then
    echo "当前 Worktree 使用私有动态端口；请先按 docs/monorepo-operations.md 经授权配置独立 Tunnel，不复用主目录 Tunnel。" >&2
    exit 1
fi

# Vite/backend must not silently use another task's port or kill its process.
python3 - "$SERVICE_MODE" "$ROOT_DIR/scripts" <<'CHECK_PORTS'
import os, sys
sys.path.insert(0, sys.argv[2])
from worktree_env import check_port

keys = ['YUANHUB_FRONTEND_PORT'] if sys.argv[1] == 'frontend' else ['SERVER_PORT'] if sys.argv[1] == 'backend' else ['SERVER_PORT','YUANHUB_FRONTEND_PORT']
for key in keys:
    try:
        check_port('0.0.0.0' if key == 'YUANHUB_FRONTEND_PORT' else '127.0.0.1', int(os.environ[key]))
    except RuntimeError as error:
        raise SystemExit(f'{key}={os.environ[key]} {error}')
CHECK_PORTS
if [[ "$SERVICE_MODE" != "frontend" ]]; then
    if [[ "$DATA_MODE" == containers ]]; then
        bash "$BACKEND_DIR/scripts/dev-up.sh"
    else
        python3 "$ROOT_DIR/scripts/check_local_services.py"
    fi
fi

trap cleanup INT TERM EXIT

case "$SERVICE_MODE" in
    all)
        start_backend
        start_frontend
        ;;
    backend)
        start_backend
        ;;
    frontend)
        start_frontend
        ;;
esac

if (( TUNNEL_ENABLED == 1 )); then
    start_tunnel
fi

echo ""
echo "开发环境已启动，Ctrl+C 停止全部进程。"
echo "后端 pid(s): ${pids[*]}"

# 等待全部子进程结束，某一端先退出时另一端继续运行。
wait "${pids[@]}"
