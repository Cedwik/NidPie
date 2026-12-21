# ---------------------------------------------------------------- 1) serveur (Linux)
FROM rust:1-bookworm AS server
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY server/ ./
RUN cargo build --release --locked

# ---------------------------------------------------------------- 2) application Windows (NidPieBar.exe)
FROM rust:1-bookworm AS winbar
RUN apt-get update && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
WORKDIR /src
COPY nidpiebar/ ./
# Si la compilation Windows échoue, le serveur s'installe quand même (le détail est mis dans downloads/)
RUN mkdir -p /out && (cargo build --release --target x86_64-pc-windows-gnu > /out/build-windows.log 2>&1 \
      && cp target/x86_64-pc-windows-gnu/release/nidpiebar.exe /out/NidPieBar.exe && rm /out/build-windows.log \
      || echo "La compilation de NidPieBar.exe a échoué, voir build-windows.log")

# ---------------------------------------------------------------- 3) image finale
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app --shell /usr/sbin/nologin vigie
WORKDIR /app
COPY --from=server /src/target/release/vigie-server /app/vigie-server
COPY web/ /app/web/
COPY --from=winbar /out/ /app/downloads/
ENV VIGIE_DATA=/data VIGIE_WEB=/app/web VIGIE_DOWNLOADS=/app/downloads VIGIE_PORT=8420
VOLUME /data
EXPOSE 8420
# le serveur tourne sans les droits root ; /data est d'abord remis à son nom (anciennes installations)
CMD ["/bin/sh", "-c", "mkdir -p /data && chown -R vigie:vigie /data && exec setpriv --reuid=vigie --regid=vigie --init-groups --no-new-privs /app/vigie-server"]
