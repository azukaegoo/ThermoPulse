FROM rust:1.94.0-bookworm AS build

WORKDIR /thermopulse

COPY . .

RUN cargo build --release --locked

FROM debian:bookworm-slim

WORKDIR /thermopulse

COPY --from=build /thermopulse/target/release/thermopulse-backend /usr/local/bin/thermopulse-backend

EXPOSE 8080

CMD ["thermopulse-backend"]