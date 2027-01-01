# SPDX-License-Identifier: Apache-2.0 OR MIT
# Cloud Agent image for Meldilorn. Do not COPY the working repository.
# Grok Build clones the repository after the image exists.
# BranchLore sources come from raw.githubusercontent.com only.

FROM node:22.24.0-bookworm@sha256:9e8b1147e80ab337b0f2f41bfac690fea276ca07260da6131096cee403152d63 AS pqnode

FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09

ARG BRANCHLORE_COMMIT=a7f7879df1873e78fbd46fa00b7ce67356ab429e
ARG BRANCHLORE_WITH_LLAMA=0
ARG RUST_TOOLCHAIN=1.100.1
ARG RUSTUP_INIT_SHA512=8001042452984f280a5ecf7de5654980361c5cbdc003c20b3fcd98426317201d0e21dca40d5f1bbdb1e46c6945d10a05ce3cf6f3a730489b54d4ac19fd312478

ENV DEBIAN_FRONTEND=noninteractive
ENV CC=gcc
ENV CXX=g++
ENV BRANCHLORE_PREFIX=/opt/branchlore
ENV BRANCHLORE_GRAMMARS=/opt/branchlore/build-deps/grammars
ENV RUSTUP_HOME=/usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo
ENV PATH="/opt/branchlore/bin:/usr/local/cargo/bin:/usr/local/bin:${PATH}"

COPY --from=pqnode /usr/local/bin/node /usr/local/bin/node
COPY fetch-raw.mjs /tmp/fetch-raw.mjs
COPY branchlore-sources.sha512 /tmp/branchlore-sources.sha512

# apt verifies package signatures by default. Do not pass --allow-unauthenticated.
RUN apt-get update && apt-get install -y --no-install-recommends \
        git sudo ca-certificates curl openssl xz-utils \
        build-essential cmake ninja-build pkg-config make \
        libsqlite3-dev libssl-dev libboost-json-dev libboost-dev \
        python3 \
        podman docker.io uidmap \
        libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev \
        xvfb file wget \
    && rm -rf /var/lib/apt/lists/* \
    && (id -u ubuntu >/dev/null 2>&1 || useradd -m -s /bin/bash ubuntu) \
    && usermod -aG sudo ubuntu \
    && echo "ubuntu ALL=(ALL) NOPASSWD:ALL" > /etc/sudoers.d/ubuntu \
    && chmod 0440 /etc/sudoers.d/ubuntu \
    && node -e 'if (process.versions.openssl.split(".")[0] < 3 || (process.versions.openssl.startsWith("3.") && Number(process.versions.openssl.split(".")[1]) < 5)) { console.error("node OpenSSL is older than 3.5"); process.exit(1); } console.log("node", process.version, "openssl", process.versions.openssl);'

# Fetch every pinned file, check SHA-512, then build. Keep /opt/branchlore root-owned.
RUN set -eu; \
    prefix="${BRANCHLORE_PREFIX}"; \
    src=/tmp/branchlore-src; \
    deps=/tmp/branchlore-deps; \
    fetched=/tmp/branchlore-fetched; \
    mkdir -p "$prefix" "$deps" "$src" "$src/build-deps/grammars"; \
    node /tmp/fetch-raw.mjs --manifest /tmp/branchlore-sources.sha512 --dest "$fetched"; \
    test "$(find "$fetched" -type f | wc -l)" -eq 789; \
    cp -a "$fetched/branchlore/." "$src/"; \
    cp -a "$fetched/libgit2" "$deps/libgit2"; \
    cp -a "$fetched/tree-sitter" "$deps/tree-sitter"; \
    cp -a "$fetched/grammars/tree-sitter-c" "$src/build-deps/grammars/tree-sitter-c"; \
    cp -a "$fetched/grammars/tree-sitter-cpp" "$src/build-deps/grammars/tree-sitter-cpp"; \
    cp -a "$fetched/grammars/tree-sitter-ruby" "$src/build-deps/grammars/tree-sitter-ruby"; \
    cp -a "$fetched/grammars/tree-sitter-javascript" "$src/build-deps/grammars/tree-sitter-javascript"; \
    cp -a "$fetched/grammars/tree-sitter-python" "$src/build-deps/grammars/tree-sitter-python"; \
    grep -q "$BRANCHLORE_COMMIT" /tmp/branchlore-sources.sha512; \
    cmake -S "$deps/libgit2" -B "$deps/git-build" -G Ninja \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_BUILD_TYPE=Release \
        -DBUILD_TESTS=OFF -DBUILD_CLI=OFF -DUSE_HTTPS=OFF -DUSE_SSH=OFF \
        -DUSE_SHA256=Builtin -DBUILD_SHARED_LIBS=ON; \
    cmake --build "$deps/git-build" --parallel "$(nproc)" --target install; \
    make -C "$deps/tree-sitter" -j"$(nproc)" install PREFIX="$prefix"; \
    if [ "$BRANCHLORE_WITH_LLAMA" = "1" ]; then \
        echo "llama.cpp is off for this image" >&2; \
        exit 1; \
    fi; \
    (cd "$src" && GRAMMAR_OUT="$prefix/build-deps/grammars" sh cmake/build-local-grammars.sh); \
    export PKG_CONFIG_PATH="$prefix/lib/pkgconfig:${PKG_CONFIG_PATH:-}"; \
    cmake -S "$src" -B "$deps/branchlore-build" -G Ninja \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$prefix" \
        -DCMAKE_PREFIX_PATH="$prefix" \
        -DBUILD_TESTING=OFF \
        -DBRANCHLORE_LLAMA=OFF \
        -DBRANCHLORE_TREE_SITTER=ON \
        -DBRANCHLORE_GRAMMARS="$prefix/build-deps/grammars" \
        -DBRANCHLORE_BUNDLE=ON; \
    cmake --build "$deps/branchlore-build" --parallel "$(nproc)"; \
    cmake --install "$deps/branchlore-build"; \
    test -x "$prefix/bin/repomem"; \
    printf '%s\n' "$BRANCHLORE_COMMIT" > "$prefix/COMMIT"; \
    ln -sfn "$prefix/bin/repomem" /usr/local/bin/repomem; \
    chown -R root:root "$prefix"; \
    chmod -R u=rwX,go=rX "$prefix"; \
    rm -rf "$src" "$deps" "$fetched" /tmp/fetch-raw.mjs /tmp/branchlore-sources.sha512; \
    ldconfig

# Pinned Rust toolchain for this repository. Fetch rustup-init with the PQ Node client.
RUN set -eu; \
    node --input-type=module -e ' \
      import https from "node:https"; \
      import fs from "node:fs"; \
      import crypto from "node:crypto"; \
      const url = "https://static.rust-lang.org/rustup/archive/1.28.2/x86_64-unknown-linux-gnu/rustup-init"; \
      const expect = process.argv[1]; \
      const body = await new Promise((resolve, reject) => { \
        https.get(url, { minVersion: "TLSv1.3", maxVersion: "TLSv1.3", ecdhCurve: "X25519MLKEM768" }, (res) => { \
          if (res.statusCode !== 200) { reject(new Error("rustup-init HTTP " + res.statusCode)); return; } \
          const chunks = []; \
          res.on("data", (c) => chunks.push(c)); \
          res.on("end", () => resolve(Buffer.concat(chunks))); \
        }).on("error", reject); \
      }); \
      const digest = crypto.createHash("sha512").update(body).digest("hex"); \
      if (digest !== expect) { \
        console.error("rustup-init SHA-512 mismatch"); \
        process.exit(1); \
      } \
      fs.writeFileSync("/tmp/rustup-init", body); \
    ' "${RUSTUP_INIT_SHA512}"; \
    chmod 0755 /tmp/rustup-init; \
    /tmp/rustup-init -y --default-toolchain "${RUST_TOOLCHAIN}" --profile minimal \
        --component clippy --component rustfmt --target wasm32-unknown-unknown; \
    rm -f /tmp/rustup-init; \
    rustc --version; \
    cargo --version

USER ubuntu
WORKDIR /home/ubuntu
