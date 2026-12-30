# An old system, so that what is built here runs in the newer ones (glibc 2.35 or later).
FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends build-essential ca-certificates curl git libasound2-dev pkg-config && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.97.0
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /build
