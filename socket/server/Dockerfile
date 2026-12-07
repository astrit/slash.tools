# slash-socket-server — the Slash Socket runtime in a container.
# Build from the repo root, since the server embeds socket/client:
#
#   docker build -f socket/server/Dockerfile -t slash-socket-server .
#   docker run -p 8080:8080 -e SOCKET_ADMIN_KEY=… -v socket-data:/data slash-socket-server
#
# Published as ghcr.io/astrit/slash-socket-server (.github/workflows/socket-server.yml).

FROM rust:1-bookworm AS build
WORKDIR /src
COPY socket/client/socket.js socket/client/socket.d.ts ./socket/client/
COPY socket/server/Cargo.toml ./socket/server/
COPY socket/server/src ./socket/server/src
COPY socket/server/templates ./socket/server/templates
WORKDIR /src/socket/server
RUN cargo build --release --bin slash-socket-server

FROM debian:bookworm-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 10001 socket \
  && mkdir /data && chown socket /data
COPY --from=build /src/socket/server/target/release/slash-socket-server /usr/local/bin/slash-socket-server
USER socket
ENV PORT=8080 SOCKET_DATA_DIR=/data
VOLUME /data
EXPOSE 8080
CMD ["slash-socket-server"]
