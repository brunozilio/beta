FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends chromium xvfb xauth fonts-dejavu fonts-liberation fonts-noto-color-emoji ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /tmp/.X11-unix \
    && chmod 1777 /tmp/.X11-unix
