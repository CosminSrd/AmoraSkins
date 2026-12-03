FROM node:22-alpine AS web
RUN corepack enable && corepack prepare pnpm@12.21.0 --activate
WORKDIR /app/web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1.86-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY --from=web /app/web/dist ./web/dist
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/amora-skins /usr/local/bin/amora-skins
ENV PORT=8090
ENV DATA_DIR=/data
VOLUME ["/data"]
EXPOSE 8090
CMD ["amora-skins"]
