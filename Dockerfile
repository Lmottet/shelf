# syntax=docker/dockerfile:1
# Multi-stage build: compile in the Rust image, run as non-root on distroless.
# Both images are Debian 13: the binary needs the glibc it was built against.

FROM rust:1.100.1-trixie AS build
WORKDIR /src
# sqlx macros use the committed .sqlx/ cache; there is no database in the build.
ENV SQLX_OFFLINE=true
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p shelf-api --bin server \
    && cp target/release/server /server

FROM gcr.io/distroless/cc-debian13:nonroot
# Commit SHA reported by /healthz; the deploy workflow passes it in.
ARG GIT_SHA=dev
ENV GIT_SHA=${GIT_SHA} \
    PORT=8080 \
    LOG_FORMAT=json
LABEL org.opencontainers.image.source="https://github.com/Lmottet/shelf" \
      org.opencontainers.image.revision=${GIT_SHA}
COPY --from=build /server /server
USER nonroot:nonroot
EXPOSE 8080
ENTRYPOINT ["/server"]
