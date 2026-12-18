# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
ARG VERSION=v1.6.2
ARG COMMIT=7e388e63f623c866a83eeb7f1555c71bdbdfcc9d

FROM docker.io/library/node:26-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS base

FROM base AS source
ARG COMMIT
ADD --keep-git-dir=false https://github.com/florianjs/trackarr.git#${COMMIT} /src

FROM base AS builder
RUN apk add --no-cache libc6-compat
WORKDIR /app
COPY --from=source /src/ ./
RUN npm ci && npm run build

FROM base AS runner
WORKDIR /app
ENV NODE_ENV=production
RUN addgroup --system --gid 1001 nodejs && adduser --system --uid 1001 nuxtjs
COPY --from=builder --chown=nuxtjs:nodejs /app/.output ./.output
COPY --from=builder --chown=nuxtjs:nodejs /app/package.json /app/drizzle.config.ts ./
COPY --from=builder --chown=nuxtjs:nodejs /app/server/db ./server/db
COPY --from=builder --chown=nuxtjs:nodejs /app/scripts/seed-categories.ts /app/scripts/db-push.sh /app/scripts/with-migration-lock.mjs /app/scripts/apply-sql-migrations.mjs /app/scripts/entrypoint.sh ./scripts/
COPY --from=builder --chown=nuxtjs:nodejs /app/node_modules ./node_modules
RUN mkdir -p /app/public/uploads && chown -R nuxtjs:nodejs /app/public/uploads \
    && chmod +x ./scripts/db-push.sh ./scripts/entrypoint.sh
USER nuxtjs
EXPOSE 3000
ENV NUXT_HOST=0.0.0.0
ENV NUXT_PORT=3000
ENTRYPOINT ["./scripts/entrypoint.sh"]
