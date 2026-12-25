#!/bin/bash
# Downloads npm packages (registry tarballs, nothing is executed) for the final, never used corpus.
S=/tmp/claude-0/s/869047970030/scratchpad; cd $S/unseen/tgz
printf '%s\n' express hapi @hapi/hapi restify sequelize typeorm mongoose knex objection bookshelf mocha jest-circus jasmine-core chai sinon ava tap \
  gulp browserify grunt parcel vite esbuild-wasm webpack-dev-server coffeescript livescript marked markdown-it showdown highlight.js prismjs \
  jsdom cheerio puppeteer-core playwright-core cypress nightwatch request axios got node-fetch superagent \
  mithril riot inferno hyperapp lit @stencil/core aurelia-framework marionette@latest jquery-ui jquery-migrate fullcalendar select2 datatables.net \
  bluebird q async immutable mobx redux ramda-adjunct xstate rambda sugar mootools bignumber.js decimal.js bn.js elliptic crypto-js forge node-forge tweetnacl \
  sql.js jszip pako fflate xlsx exceljs pdf-lib pdfmake jspdf quill slate draft-js ckeditor5 froala-editor summernote cropperjs fabric konva paper two.js \
  babylonjs cannon-es matter-js p5 tone howler wavesurfer.js cesium openlayers ol cytoscape vis-network sigma d3-graphviz viz.js gojs \
  graphql @apollo/client relay-runtime apollo-server-core ws engine.io socket.io-client mqtt amqplib kafkajs ioredis redis pg mysql2 mongodb \
  aws-sdk firebase stripe twilio @octokit/rest googleapis-common yargs commander inquirer chalk ora listr2 shelljs zx nunjucks ejs pug mustache dustjs-linkedin \
  zone.js localforage dexie pouchdb idb workbox-sw moment-timezone luxon dayjs spacetime numeral validator joi yup zod ajv \
  | sort -u | xargs -P 8 -I{} sh -c 'timeout 60 npm pack --ignore-scripts --silent "{}" >/dev/null 2>&1 || echo "failed: {}"'
ls | wc -l
