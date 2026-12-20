// Local X-ASR sidecar. The app writes one unique WAV per dictation.
// /stream/start is optional. /transcribe is authoritative even after a restart.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const service = 'qingyu-xasr-v1';
const model = 'X-ASR-zh-en-480ms-int8';
const rate = 16000;

function loadRecognizer(dir) {
  const sherpa = require('sherpa-onnx-node');
  function file(name) {
    const p = path.join(dir, name);
    fs.accessSync(p, fs.constants.R_OK);
    return p;
  }
  return new sherpa.OnlineRecognizer({
    featConfig: {sampleRate: rate, featureDim: 80},
    modelConfig: {
      transducer: {
        encoder: file('encoder.int8.onnx'), decoder: file('decoder.onnx'),
        joiner: file('joiner.int8.onnx'),
      },
      tokens: file('tokens.txt'), numThreads: 2, provider: 'cpu', debug: 0,
    },
    decodingMethod: 'greedy_search', enableEndpoint: false,
  });
}

// Recorder headers may include JUNK / LIST / FLLR, and data length is not
// reliable until close. Only consume complete samples that are on disk.
function wavInfo(fd, size, final) {
  const b = Buffer.alloc(24);
  if (fs.readSync(fd, b, 0, 12, 0) !== 12 ||
      b.toString('ascii', 0, 4) !== 'RIFF' || b.toString('ascii', 8, 12) !== 'WAVE') return;
  let pcm = false;
  for (let off = 12; off + 8 <= size;) {
    if (fs.readSync(fd, b, 0, 8, off) !== 8) return;
    const tag = b.toString('ascii', 0, 4);
    const len = b.readUInt32LE(4);
    off += 8;
    if (tag === 'fmt ') {
      if (len < 16 || fs.readSync(fd, b, 0, 16, off) !== 16) return;
      pcm = b.readUInt16LE(0) === 1 && b.readUInt16LE(2) === 1 &&
          b.readUInt32LE(4) === rate && b.readUInt16LE(14) === 16;
    }
    if (tag === 'data' && pcm) {
      if (final && off + len > size) throw Error('unfinished WAV');
      const bytes = final ? len : size - off;
      return {off, bytes: bytes - bytes % 2};
    }
    off += len + len % 2;
  }
}

function createWorker(recognizer) {
  const sessions = new Map();
  function drop(name) {
    const s = sessions.get(name);
    if (s) {
      clearInterval(s.timer);
      s.preview?.end();
    }
    sessions.delete(name);
    return s;
  }
  function session() {
    return {stream: recognizer.createStream(), consumed: 0, sound: false, updated: Date.now()};
  }
  function push(s, samples, sampleRate = rate) {
    if (!s.sound && samples.some(value => value !== 0)) s.sound = true;
    s.sampleRate = sampleRate;
    s.stream.acceptWaveform({sampleRate, samples});
    while (recognizer.isReady(s.stream)) {
      recognizer.decode(s.stream);
      s.decoded = true;
    }
  }
  function read(name, s, final) {
    const fd = fs.openSync(name, 'r');
    try {
      const {size, dev, ino} = fs.fstatSync(fd);
      const info = wavInfo(fd, size, final);
      if (!info) {
        if (!final) return;
        // Imported WAV files can have other sample rates.
        const wave = require('sherpa-onnx-node').readWave(name, false);
        if (!wave?.samples?.length || !wave.sampleRate) throw Error("empty WAV");
        s = session();
        push(s, wave.samples.slice(), wave.sampleRate);
        return {s, reused: 0};
      }
      const key = [dev, ino, info.off].join('/');
      if (!s || s.key !== key || s.consumed > info.bytes) s = session();
      s.key = key;
      const reused = s.consumed;
      // Limit work per tick so a slow recording can't starve the local API.
      const end = final ? info.bytes : Math.min(info.bytes, s.consumed + rate * 2);
      while (s.consumed < end) {
        const bytes = Buffer.alloc(Math.min(end - s.consumed, rate * 2));
        if (fs.readSync(fd, bytes, 0, bytes.length, info.off + s.consumed) !== bytes.length)
          throw Error('short read');
        const samples = new Float32Array(bytes.length / 2);
        for (let i = 0; i < samples.length; ++i) samples[i] = bytes.readInt16LE(i * 2) / 32768;
        push(s, samples);
        s.consumed += bytes.length;
        s.updated = Date.now();
      }
      return {s, reused};
    } finally { fs.closeSync(fd); }
  }
  function publish(entry, state) {
    const out = entry.preview;
    if (!out || !state.decoded || out.writableNeedDrain) return;
    state.decoded = false;
    // Only the changing end of the hypothesis fits in the single-line preview.
    // Preview errors never invalidate the decoder used by /transcribe.
    try {
      const text = Array.from(recognizer.getResult(state.stream).text.trim()
        .replace(/([，。！、？；：]) +(?=[\u3400-\u9fff])/gu, '$1')).slice(-96).join('');
      if (text !== entry.last) {
        out.write(JSON.stringify({text}) + '\n');
        entry.last = text;
      }
    } catch { out.end(); entry.preview = null; }
  }
  function start(name) {
    if (sessions.has(name)) return sessions.get(name);
    const entry = {state: null, started: Date.now()};
    entry.timer = setInterval(() => {
      try {
        if (!fs.existsSync(name) || Date.now() - (entry.state?.updated ?? entry.started) > 30000)
          return drop(name);
        const result = read(name, entry.state, false);
        if (result) {
          entry.state = result.s;
          publish(entry, result.s);
        }
      } catch { drop(name); } // Retry the finalized WAV at /transcribe.
    }, 120);
    entry.timer.unref();
    sessions.set(name, entry);
    return entry;
  }
  function finish(name) {
    const entry = drop(name);
    const {s, reused} = read(name, entry?.state, true);
    if (!s.sound) return {text: '', reused};
    // Push synthetic silence immediately, without sleeping. 800 ms loses
    // the last syllable of e.g. “实际测试” on the 480 ms punctuation model.
    // sherpa exits the process on a sample-rate change within a stream.
    const sampleRate = s.sampleRate;
    s.stream.acceptWaveform({sampleRate, samples: new Float32Array(sampleRate * 2)});
    s.stream.inputFinished();
    while (recognizer.isReady(s.stream)) recognizer.decode(s.stream);
    const text = recognizer.getResult(s.stream).text.trim()
      .replace(/([，。！、？；：]) +(?=[\u3400-\u9fff])/gu, '$1');
    return {text, reused};
  }
  const server = http.createServer(async (req, res) => {
    function reply(status, body, type = 'text/plain') {
      res.writeHead(status, {'Content-Type': type + '; charset=utf-8', 'Cache-Control': 'no-store'});
      res.end(body);
    }
    if (req.method === 'GET' && req.url === '/health')
      return reply(200, JSON.stringify({ok: true, service, model, preview: 'ndjson-v1'}), 'application/json');
    if (req.method !== 'POST' || !['/stream/start','/transcribe'].includes(req.url))
      return reply(404, 'Not found');
    if (req.headers.origin || !/^application\/json\b/i.test(req.headers['content-type'] || ''))
      return reply(415, 'Expected a local JSON request');
    try {
      let body = '';
      req.setEncoding('utf8');
      for await (const chunk of req) {
        body += chunk;
        if (body.length > 65536) return reply(413, 'Invalid path');
      }
      const name = JSON.parse(body).path;
      if (typeof name !== 'string' || !path.isAbsolute(name) || !/\.wav$/i.test(name) ||
          /^[\\/]{2}/.test(name) || !fs.statSync(name).isFile()) return reply(400, 'Invalid WAV');
      if (req.url === '/stream/start') {
        const entry = start(name);
        if (req.headers.accept !== 'application/x-ndjson' || entry.preview)
          return reply(202, 'OK');
        res.writeHead(200, {'Content-Type': 'application/x-ndjson', 'Cache-Control': 'no-store'});
        res.flushHeaders();
        entry.preview = res;
        entry.last = '';
        // Closing the UI must not cancel the streaming head start.
        res.on('close', () => { if (entry.preview === res) entry.preview = null; });
        return;
      }
      const {text, reused} = finish(name);
      res.setHeader('X-ASR-Model', 'X-ASR');
      res.setHeader('X-ASR-Streamed-Samples', String(reused / 2));
      return text ? reply(200, text) : reply(422, 'no speech recognized');
    } catch { return reply(400, 'Cannot transcribe local WAV'); }
  });
  server.on('close', () => { for (const name of sessions.keys()) drop(name); });
  return server;
}
module.exports = {createWorker, loadRecognizer};
if (require.main === module) {
  const dir = path.resolve(process.argv[2] || path.join(__dirname, '../data/models/xasr-int8'));
  const port = Number(process.argv[3] || 18414);
  const server = createWorker(loadRecognizer(dir));
  server.on('error', err => {
    console.error('X-ASR cannot bind to 127.0.0.1:' + port + ' (' + err.code + ')');
    process.exitCode = 1;
  });
  server.listen(port, '127.0.0.1', () => console.log('X-ASR ready on 127.0.0.1:' + port));
}
