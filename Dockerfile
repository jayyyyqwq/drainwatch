# syntax=docker/dockerfile:1
FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd -u 10001 app && mkdir /data && chown app /data
COPY --from=build /src/target/release/drainwatch /usr/local/bin/drainwatch
USER app
WORKDIR /data
ENTRYPOINT ["drainwatch"]
CMD ["--help"]
