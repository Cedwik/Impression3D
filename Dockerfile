# Boutique d'impression 3D : un seul programme Rust (serveur + pages + feuille de style)
FROM rust:1-bookworm AS server
WORKDIR /src
COPY server/ ./
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends tzdata && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app --shell /usr/sbin/nologin boutique
WORKDIR /app
ARG BOUTIQUE_VERSION=dev
ENV BOUTIQUE_VERSION=${BOUTIQUE_VERSION} BOUTIQUE_DATA=/data BOUTIQUE_PORT=8430
COPY --from=server /src/target/release/impression3d-server /app/impression3d-server
VOLUME /data
EXPOSE 8430
LABEL org.opencontainers.image.source="https://github.com/Cedwik/Impression3D"
# le serveur tourne sans les droits root ; /data est d'abord remis à son nom
CMD ["/bin/sh", "-c", "mkdir -p /data && chown -R boutique:boutique /data && exec setpriv --reuid=boutique --regid=boutique --init-groups --no-new-privs /app/impression3d-server"]
