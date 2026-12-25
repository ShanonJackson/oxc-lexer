#!/bin/bash
# Downloads npm packages (registry tarballs, nothing is executed) for the held-out corpus.
S=/tmp/claude-0/s/869047970030/scratchpad; cd $S/heldout/tgz
printf '%s\n' fastify koa undici pino standard webtorrent simple-peer mercurius vuex avvio light-my-request find-my-way \
  webpack rollup @babel/core @babel/parser @babel/traverse eslint prettier svelte acorn terser uglify-js handlebars ramda rxjs date-fns mathjs core-js \
  @mui/material lodash-es @angular/core ember-source knockout backbone underscore socket.io next \
  bootstrap echarts moment chart.js highcharts mermaid katex plotly.js-dist-min swiper hls.js video.js tinymce monaco-editor \
  codemirror prosemirror-view leaflet mapbox-gl phaser pixi.js ace-builds alpinejs preact solid-js \
  | xargs -P 6 -I{} sh -c 'npm pack --ignore-scripts --silent "{}" >/dev/null 2>&1 || echo "failed: {}"'
ls | wc -l
