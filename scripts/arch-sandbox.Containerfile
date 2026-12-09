# Arch Linux test sandbox, the same userland `.github/workflows/gpui-arch.yml`
# uses. Built once, then `scripts/arch_sandbox.sh` runs commands inside it.
FROM docker.io/library/archlinux:base-devel

RUN pacman -Syu --noconfirm --needed \
      ca-certificates curl git python \
      pkgconf cmake clang fontconfig freetype2 \
      wayland wayland-protocols libxkbcommon libxkbcommon-x11 \
      libx11 libxcb mesa vulkan-headers vulkan-icd-loader \
      vulkan-swrast openssl xorg-server-xvfb \
 && pacman -Scc --noconfirm

ENV RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# The toolchain CI pins, so a sandbox run and a CI run agree.
RUN curl -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain 1.93.1 \
 && rustc --version && cargo --version

WORKDIR /src
