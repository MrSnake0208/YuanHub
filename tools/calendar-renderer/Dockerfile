ARG NODE_IMAGE=node:22-bookworm-slim
FROM ${NODE_IMAGE} AS runtime
ARG DEBIAN_MIRROR=http://deb.debian.org
RUN sed -i "s|http://deb.debian.org|${DEBIAN_MIRROR}|g" /etc/apt/sources.list.d/debian.sources \
    && apt-get update -o APT::Update::Error-Mode=any \
    && apt-get install -y --no-install-recommends ca-certificates chromium-headless-shell fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY tools/release-card/package*.json ./
RUN npm ci --include=dev --ignore-scripts --no-audit --no-fund

FROM runtime
COPY frontend/public/brand/yuanhub-logo.webp tools/calendar-renderer/card.html tools/calendar-renderer/pools.html tools/calendar-renderer/activities.html tools/calendar-renderer/stamina.png tools/calendar-renderer/server.mjs ./
USER 65532:65532
ENV HOME=/tmp
CMD ["node", "server.mjs"]
