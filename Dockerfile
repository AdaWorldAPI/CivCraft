# CivCraft as a service, see services/civcraft. This is what Railway builds.
#
#   docker build -t civcraft .
#   docker run -p 8080:8080 civcraft                    # a new game with every start
#   docker run -p 8080:8080 -v civcraft:/data civcraft  # the game goes on
#
# lance-graph and ndarray stand beside this repository, as on a developer's machine. Both are
# public: a clone inside a build has no credentials, and a token given to one ends up in its log.
# The toolchain is the one of rust-toolchain.toml; keep both in step.
FROM rust:1.100.0-slim-bookworm AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends git g++ pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
RUN git clone --depth 1 https://github.com/AdaWorldAPI/lance-graph.git \
    && git clone --depth 1 https://github.com/AdaWorldAPI/ndarray.git
COPY . CivCraft
WORKDIR /src/CivCraft/services/civcraft
# GitHub does not always answer, and cargo gives up on some of these errors at once.
RUN for wait in 5 15 30 0; do cargo fetch && break; [ $wait -gt 0 ] || exit 1; sleep $wait; done \
    && RUSTFLAGS="-C link-arg=-s" cargo build --release \
    && cp target/release/civcraft-service /usr/local/bin/

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 civcraft
COPY --from=build /usr/local/bin/civcraft-service /usr/local/bin/
COPY services/civcraft/start.sh /etc/civcraft/start.sh
EXPOSE 8080
CMD ["sh", "/etc/civcraft/start.sh"]
