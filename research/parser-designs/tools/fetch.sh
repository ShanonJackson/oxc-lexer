#!/bin/bash
# fetch.sh <directory>: downloads the npm packages that the numbers in the README come from, about 60 MB, and unpacks their script files to
# <directory>/js and <directory>/ts. `npm pack` only fetches the published archives; nothing in them is run.
set -u
to=${1:?usage: fetch.sh <directory>}; mkdir -p "$to/tgz" "$to/js" "$to/ts" && cd "$to" || exit 1
js="angular@1.8.3 antd@5.12.8 d3@7.8.5 jquery@3.7.1 lodash@4.17.21 pdfjs-dist@4.0.269 react-dom@18.3.1 three@0.160.0 typescript@5.4.5 vue@3.4.21"
ts="@blueprintjs/core@6.25.1 @docusaurus/theme-classic@3.10.2 @reduxjs/toolkit@2.17.0 @tanstack/query-core@5.108.9 @tanstack/router-core@1.173.1
  @tiptap/core@3.35.3 @wordpress/components@45.2.1 @xterm/xterm@6.0.0 ajv@8.20.0 ethers@6.18.0 immer@11.2.26 maplibre-gl@6.23.1
  matrix-js-sdk@45.4.0 mobx@7.1.8 pdf-lib@1.17.1 puppeteer-core@26.3.0 react-native-gesture-handler@3.5.2 react-native-paper@5.15.5
  react-native-reanimated@4.9.0 react-native-svg@15.16.2 rxjs@7.8.1 vega-lite@6.5.0 viem@2.58.15 zod@4.6.7 zrender@6.1.0"
fetch() { # <js or ts> <package> <pattern>...
  local kind=$1 package=$2 file; shift 2
  file=$(cd tgz && npm pack --ignore-scripts --silent "$package") || { echo "cannot fetch $package"; return; }
  mkdir -p "$kind/${file%.tgz}"
  tar -xzf "tgz/$file" -C "$kind/${file%.tgz}" --no-same-owner --no-same-permissions --wildcards "$@" 2> /dev/null
  echo "$kind/${file%.tgz}"
}
for p in $js; do fetch js "$p" '*.js' '*.mjs' '*.cjs'; done
for p in $ts; do fetch ts "$p" '*.ts' '*.tsx' '*.mts' '*.cts'; done
