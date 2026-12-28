# syntax=docker/dockerfile:1
# lime's container image (docs/deployment.md).
#
# `docker build .` builds lime from this source, and a build from source sends
# nothing (PRIVACY.md). The release workflow passes the binary it publishes as
# the `bin` build context, which takes the place of the stage of that name, so the
# published image holds the same binary as the archives and packages.

# Rust follows SemVer, so this follows its 1.x.
FROM rust:1-trixie AS build
ARG TARGETARCH
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
# amd64 at the x86-64-v3 level, as CI and the releases build it.
RUN if [ "$TARGETARCH" = amd64 ]; then export RUSTFLAGS="-C target-cpu=x86-64-v3"; fi \
    && cargo build --release --locked

FROM scratch AS bin
COPY --from=build /src/target/release/lime /lime

FROM ubuntu:26.04
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3t64 \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o 65532 -g 65532 /var/lib/lime
COPY --from=bin --chmod=0755 /lime /usr/bin/lime
COPY LICENSE.md PRIVACY.md README.md /usr/share/doc/lime/
# Where lime reads each Mac's password from, as systemd would set it: compose's
# secrets are mounted here.
ENV CREDENTIALS_DIRECTORY=/run/secrets
USER 65532:65532
ENTRYPOINT ["/usr/bin/lime"]
CMD ["/etc/lime/lime.toml"]
