# 从仓库根构建。只提供标准服务的 Linux 复测镜像，不含离线部署资源。
FROM rust:1.98.1-bookworm AS build
WORKDIR /src/backend-rs
COPY backend/src/main/resources/ ../backend/src/main/resources/
COPY backend-rs/Cargo.toml backend-rs/Cargo.lock ./
COPY backend-rs/resources/ resources/
COPY backend-rs/domain/ domain/
COPY backend-rs/application/ application/
COPY backend-rs/api/ api/
COPY backend-rs/server/ server/
ARG YH_GIT_ID
ARG YH_GIT_TIME
ARG YH_GIT_BRANCH
ARG TARGETARCH
ARG CARGO_BUILD_JOBS=4
# COPY 保留源文件的旧时间戳。复用第三方依赖时强制重编本仓 crate，避免误取上次的二进制。
RUN --mount=type=cache,id=yh-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=yh-release-${TARGETARCH},target=/src/backend-rs/target \
    set -eu; \
    echo "$YH_GIT_ID" | grep -Eq '^[0-9a-f]{40}$'; \
    echo "$YH_GIT_TIME" | grep -Eq '^[0-9]+$'; \
    test -n "$YH_GIT_BRANCH"; \
    rustc -vV; \
    cat /sys/fs/cgroup/cpu.max; \
    touch domain/src/lib.rs application/src/lib.rs api/src/lib.rs server/src/lib.rs server/src/main.rs server/build.rs; \
    cargo build --locked --release -p yuanhub-server --bin yuanhub-server; \
    cp target/release/yuanhub-server /yuanhub-server; \
    readelf -h /yuanhub-server | grep Machine; \
    readelf -V /yuanhub-server | grep -oE 'Name: (GLIBC|GCC|OPENSSL)_[0-9.]+' | sort -Vu; \
    sha256sum /yuanhub-server

FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /yuanhub-server /usr/local/bin/
RUN getconf GNU_LIBC_VERSION && ldd -r /usr/local/bin/yuanhub-server >/tmp/deps 2>&1 \
    && cat /tmp/deps && ! grep -Eq "not found|undefined symbol" /tmp/deps && rm /tmp/deps
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/yuanhub-server"]
