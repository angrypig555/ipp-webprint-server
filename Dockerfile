FROM rust:slim-trixie as builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /usr/src/ipp-webprint-server
COPY . .
RUN cargo build --release

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /usr/local/bin
COPY --from=builder /usr/src/ipp-webprint-server/target/release/ipp-webprint-server /usr/local/bin/ipp-webprint-server
COPY --from=builder /usr/src/ipp-webprint-server/target/release/build/*/out/pdfium/lib/libpdfium.so /usr/local/lib/
RUN ldconfig
EXPOSE 3000
CMD ["ipp-webprint-server"]
