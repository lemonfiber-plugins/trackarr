# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
ARG VERSION=v1.6.2
ARG COMMIT=7e388e63f623c866a83eeb7f1555c71bdbdfcc9d

FROM docker.io/library/rust:1.100-alpine@sha256:b8769b1979dc43609b76fbdedeef1cf9eab05958d18dea18cf8a73e6f50a4ba8 AS builder
ARG COMMIT
RUN apk add --no-cache musl-dev
ADD --keep-git-dir=false https://github.com/florianjs/trackarr.git#${COMMIT} /src
WORKDIR /src/tracker
RUN cargo build --release --locked && mkdir -p /out/data

FROM scratch
COPY --from=builder /src/tracker/target/release/trackarr-tracker /trackarr-tracker
COPY --from=builder --chown=65534:65534 /out/data /data
USER 65534:65534
ENV TRACKER_SNAPSHOT_PATH=/data/swarms.bin
VOLUME /data
EXPOSE 8080 8090
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/trackarr-tracker", "--healthcheck"]
ENTRYPOINT ["/trackarr-tracker"]
