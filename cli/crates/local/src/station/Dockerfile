FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends chromium xvfb openbox xdotool maim python3 fonts-dejavu fonts-liberation fonts-noto-color-emoji ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN mkdir -m 1777 /tmp/.X11-unix
ENV LANG=C.UTF-8 DISPLAY=:99
