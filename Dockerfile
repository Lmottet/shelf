# syntax=docker/dockerfile:1
# Multi-stage build: compile in the Rust image, run as non-root on distroless.
# Both images are Debian 13: the binary needs the glibc it was built against.
# cargo-chef builds the dependencies in their own layer, which the gha cache keeps (it does not
# keep `--mount=type=cache` mounts): a source change recompiles only this workspace.

FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS chef
WORKDIR /src
# sqlx macros use the committed .sqlx/ cache; there is no database in the build.
ENV SQLX_OFFLINE=true
# rust-toolchain.toml decides the compiler: rustup installs its version whatever the base image
# ships (a matching image only saves that download; one Renovate group, the image may trail).
# First, so that the recipe, the dependencies and the binary come from the same toolchain.
COPY rust-toolchain.toml ./
# renovate: datasource=crate depName=cargo-chef versioning=semver
ARG CARGO_CHEF_VERSION=0.1.79
RUN exit 1
RUN rustup toolchain install \
    && cargo install --locked cargo-chef@${CARGO_CHEF_VERSION}

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
# Only the manifests and the lock file: this layer is rebuilt when a dependency changes.
COPY --from=planner /src/recipe.json ./
RUN cargo chef cook --release --locked -p shelf-api --bin server --recipe-path recipe.json
COPY . .
RUN cargo build --release --locked -p shelf-api --bin server \
    && cp target/release/server /server

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
# Commit SHA reported by /healthz; the deploy workflow passes it in.
ARG GIT_SHA=dev
ENV GIT_SHA=${GIT_SHA} \
    PORT=8080 \
    LOG_FORMAT=json
LABEL org.opencontainers.image.source="https://github.com/Lmottet/shelf" \
      org.opencontainers.image.revision=${GIT_SHA}
COPY --from=build /server /server
# The distroless `nonroot` user, by number.
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/server"]
