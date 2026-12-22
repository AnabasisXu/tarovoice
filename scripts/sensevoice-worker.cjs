// Optional local worker for SenseVoice or Paraformer. Uses an existing sherpa-onnx-node runtime and model.
// node scripts/sensevoice-worker.cjs [model-directory] [port] [sensevoice|paraformer]
'use strict';
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');

const engines = {
  sensevoice: {name: 'SenseVoice', health: 'SenseVoiceSmall-int8', folder: 'sensevoice-int8', port: 18413,
    threads: 6, pieces: [20, 25], tail: 0, config: model => ({senseVoice: {model, language: 'auto', useInverseTextNormalization: 1}})},
  // More than four threads costs CPU without saving time, and is slower on efficiency cores.
  // Recordings much longer than 15 s lose whole sentences. Without silence behind it, a soft last word can go too.
  paraformer: {name: 'Paraformer', health: 'Paraformer-zh-small-int8', folder: 'paraformer-small', port: 18415,
    threads: 4, pieces: [10, 15], tail: 0.4, config: model => ({paraformer: {model}})},
};
const kind = (process.argv[4] || 'sensevoice').toLowerCase();
if (!Object.hasOwn(engines, kind)) {
  console.error('Unknown engine. Use sensevoice or paraformer.');
  process.exit(1);
}
const engine = engines[kind];

let sherpa;
try {
  sherpa = require('sherpa-onnx-node');
} catch (err) {
  console.error('Cannot load sherpa-onnx-node. See docs/LOCAL_ASR.md#' + kind + ' (' + err.code + ')');
  process.exit(1);
}

const dir = path.resolve(process.argv[2] || path.join(__dirname, '..', 'data', 'models', engine.folder));
const port = Number(process.argv[3] || engine.port);
const model = path.join(dir, 'model.int8.onnx');
const tokens = path.join(dir, 'tokens.txt');
for (const file of [model, tokens]) fs.accessSync(file, fs.constants.R_OK);

// Only the speed depends on this. Half the logical CPUs, so slower efficiency cores don't hold up the rest.
const numThreads = Math.max(2, Math.min(engine.threads, Math.floor(os.cpus().length / 2)));

const recognizer = new sherpa.OfflineRecognizer({
  featConfig: {sampleRate: 16000, featureDim: 80},
  modelConfig: {...engine.config(model), tokens, numThreads, provider: 'cpu', debug: 0},
});

// Keep long recordings bounded. Look for a quiet 40 ms span before a cut.
function transcribe(filename) {
  // V8-sandboxed Electron requires a JS-owned buffer. The samples remain PCM floats.
  const {sampleRate, samples} = sherpa.readWave(filename, false);
  if (!samples?.length || !sampleRate) return '';
  const parts = [];
  const [shortest, longest] = engine.pieces;
  for (let start = 0; start < samples.length;) {
    let end = Math.min(samples.length, start + longest * sampleRate);
    if (end < samples.length) {
      const step = Math.max(1, Math.round(sampleRate * 0.04));
      // Leave enough audio for the final chunk even just beyond a boundary.
      end = Math.min(end, samples.length - sampleRate);
      let best = Infinity;
      for (let i = end; i > start + shortest * sampleRate; i -= step) {
        let power = 0;
        for (let j = i - step; j < i; ++j) power += samples[j] * samples[j];
        if (power < best) { best = power; end = i - Math.floor(step / 2); }
      }
    }
    let chunk = samples.slice(start, end);
    start = end;
    // A muted mic can produce digital silence. Do not let the model invent speech
    // for a constant waveform, or suppress real speech based on a volume threshold.
    if (chunk.every(value => value === chunk[0])) continue;
    if (engine.tail && end === samples.length) {
      const padded = new Float32Array(chunk.length + Math.round(engine.tail * sampleRate));
      padded.set(chunk);
      chunk = padded;
    }
    const stream = recognizer.createStream();
    stream.acceptWaveform({sampleRate, samples: chunk});
    recognizer.decode(stream);
    const part = recognizer.getResult(stream).text.trim();
    if (part) parts.push(part);
  }
  return parts.join(' ').replace(/([\u3400-\u9fff。！？]) (?=[\u3400-\u9fff])/gu, '$1');
}

const server = http.createServer(async (req, res) => {
  function reply(code, text, type = 'text/plain') {
    res.writeHead(code, {'Content-Type': type + '; charset=utf-8', 'Cache-Control': 'no-store'});
    res.end(text);
  }
  if (req.method === 'GET' && req.url === '/health') {
    return reply(200, JSON.stringify({ok: true, model: engine.health}), 'application/json');
  }
  if (req.method !== 'POST' || req.url !== '/transcribe') return reply(404, 'Not found');
  if (req.headers.origin || !/^application\/json\b/i.test(req.headers['content-type'] || '')) {
    return reply(415, 'Expected a local JSON request');
  }
  try {
    let body = '';
    req.setEncoding('utf8');
    for await (const s of req) {
      body += s;
      if (body.length > 65536) return reply(413, 'Invalid path');
    }
    const filename = JSON.parse(body).path;
    if (typeof filename !== 'string' || !path.isAbsolute(filename) || !/\.wav$/i.test(filename)
        || /^[\\/]{2}/.test(filename) || !fs.statSync(filename).isFile()) {
      return reply(400, 'Expected a local WAV file');
    }
    const text = transcribe(filename);
    res.setHeader('X-ASR-Model', engine.name);
    return text ? reply(200, text) : reply(422, 'no speech recognized');
  } catch {
    return reply(400, 'Cannot transcribe local WAV');
  }
});
server.on('error', err => {
  console.error(engine.name + ' could not bind to 127.0.0.1:' + port + ' (' + err.code + ')');
  process.exitCode = 1;
});
server.listen(port, '127.0.0.1', () => console.log(engine.name + ' ready on 127.0.0.1:' + port));
