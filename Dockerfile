# Boutique d'impression 3D : serveur Node sans dépendance + site statique
FROM node:22-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends tzdata && rm -rf /var/lib/apt/lists/*
WORKDIR /app
ARG BOUTIQUE_VERSION=dev
ENV NODE_ENV=production BOUTIQUE_VERSION=${BOUTIQUE_VERSION} BOUTIQUE_DATA=/data BOUTIQUE_WEB=/app/web BOUTIQUE_PORT=8430
COPY server/ /app/server/
COPY web/ /app/web/
VOLUME /data
EXPOSE 8430
LABEL org.opencontainers.image.source="https://github.com/Cedwik/Impression3D"
# le serveur tourne sans les droits root ; /data est d'abord remis à son nom
CMD ["/bin/sh", "-c", "mkdir -p /data && chown -R node:node /data && exec setpriv --reuid=node --regid=node --init-groups --no-new-privs node /app/server/server.js"]
