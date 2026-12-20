# syntax=docker/dockerfile:1

FROM node:22-alpine AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run check && npm run build

FROM rust:1-bookworm AS builder
ARG PARLEY_BUILD_NUMBER=dev
ARG PARLEY_BUILD_COMMIT=unknown
ENV PARLEY_BUILD_NUMBER=${PARLEY_BUILD_NUMBER}
ENV PARLEY_BUILD_COMMIT=${PARLEY_BUILD_COMMIT}
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY brand/ ./brand/
COPY --from=web /src/web/dist ./web/dist
RUN cargo build --release -p parley-server && mkdir -p /var/lib/parley

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /src/target/release/parley-server /usr/local/bin/parley-server
COPY --from=builder --chown=65532:65532 /var/lib/parley /var/lib/parley
ENV PARLEY_LISTEN=0.0.0.0:8080
ENV PARLEY_DATA_DIR=/var/lib/parley
USER 65532:65532
EXPOSE 8080
VOLUME ["/var/lib/parley"]
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/parley-server", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/parley-server"]
CMD ["serve"]
