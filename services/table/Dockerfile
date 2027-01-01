# The table as a service. Build it from the top folder of the repository:
#
#   docker build -t civcraft-table -f services/table/Dockerfile .
#   docker run -p 8080:8080 -v civcraft-table:/data civcraft-table
#
# The link to the first seat is in the log. The toolchain is the one of rust-toolchain.toml; keep
# both in step.
FROM rust:1.100.0-slim-bookworm AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends g++ pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
WORKDIR /src/services/table
# A registry does not always answer, and cargo gives up on some of these errors at once.
RUN for wait in 5 15 30 0; do cargo fetch --locked && break; [ $wait -gt 0 ] || exit 1; sleep $wait; done \
    && RUSTFLAGS="-C link-arg=-s" cargo build --release --locked \
    && cp target/release/civcraft-table /usr/local/bin/

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 civcraft
COPY --from=build /usr/local/bin/civcraft-table /usr/local/bin/
COPY services/table/start.sh /etc/civcraft/start.sh
EXPOSE 8080
CMD ["sh", "/etc/civcraft/start.sh"]
