# The Linux build machine for packaging/build-local.sh: the same Ubuntu 22.04 (glibc 2.35) and build libraries as the
# release workflow's linux job, so the .deb, AppImage and .rpm built on a Mac match the ones GitHub builds.
#
#   docker build --platform linux/amd64 -t kruboffice-linux-build packaging/linux
#
# On Apple silicon it runs as amd64 under emulation (OrbStack or Docker Desktop with Rosetta).
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates curl git jq file build-essential python3 dpkg-dev \
      pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev libgtk-3-dev libasound2-dev \
      desktop-file-utils rpm \
 && rm -rf /var/lib/apt/lists/*

# Rust stable, as dtolnay/rust-toolchain@stable in the workflow (build-local.sh updates it on each run).
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path

# The sources are bind-mounted from the Mac and owned by another user: let git read their commits (the About box
# shows each program's source commit).
RUN git config --system --add safe.directory '*'
