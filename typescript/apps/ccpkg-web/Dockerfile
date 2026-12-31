# Build the SvelteKit frontend with bun.
# The build context is the repository root: the bun workspace lockfile
# lives there, alongside the root manifest.
FROM oven/bun:1 AS build
WORKDIR /app
COPY package.json bun.lock ./
COPY typescript/apps/ccpkg-web/package.json ./typescript/apps/ccpkg-web/package.json
RUN bun install --frozen-lockfile
COPY typescript/apps/ccpkg-web ./typescript/apps/ccpkg-web
RUN bun run build

# Minimal runtime serving the adapter-node output.
FROM oven/bun:1-slim AS runtime
WORKDIR /app
COPY --from=build /app/typescript/apps/ccpkg-web/build ./build
COPY --from=build /app/typescript/apps/ccpkg-web/package.json ./package.json
ENV NODE_ENV=production
ENV HOST=0.0.0.0
ENV PORT=3000
EXPOSE 3000
CMD ["bun", "./build/index.js"]
