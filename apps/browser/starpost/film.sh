#!/bin/sh
set -eu
sh tools/reel.sh --encoder
sh apps/browser/starpost/check.sh --stage
node apps/browser/starpost/film.mjs
