#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
node tools/browser/pages.mjs "$@"
