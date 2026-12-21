FROM node:24.15.0-bookworm-slim AS build

WORKDIR /thermopulse

RUN npm install -g npm@10.9.0

COPY package.json package-lock.json ./

RUN npm ci

COPY templates ./templates
COPY static ./static

RUN npm run build

RUN mkdir -p static/js/vendor \
    && cp node_modules/d3/dist/d3.min.js static/js/vendor/

FROM nginx:stable-alpine

COPY --from=build /thermopulse/templates /usr/share/nginx/html
COPY --from=build /thermopulse/static /usr/share/nginx/html/static

COPY nginx.conf /etc/nginx/conf.d/default.conf

EXPOSE 80