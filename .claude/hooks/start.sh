#!/bin/sh
git -C "${CLAUDE_PROJECT_DIR:-.}" config core.hooksPath .githooks
exit 0
