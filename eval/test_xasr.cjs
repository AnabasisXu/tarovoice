// node eval/test_xasr.cjs [model-directory synthetic-16k-mono-pcm16.wav]
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {once} = require('node:events');
const {setTimeout: delay} = require('node:timers/promises');
const {createWorker, loadRecognizer} = require('../scripts/xasr-worker.cjs');

function mock() {
  return {
    createStream() {
      return {
        samples: [], acceptWaveform({samples}) { this.samples.push(...samples); },
        inputFinished() { this.finished = true; },
      };
    },
    isReady: s => !s.finished && s.samples.length > (s.decoded || 0),
    decode(s) { s.decoded = s.samples.length; },
    getResult(s) {
      if (!s.finished) return {text: '实机 test'};
      assert(s.finished);
      assert.equal(s.samples.length, 80000); // 3 s of audio and 2 s of immediate padding.
      assert.equal(s.samples[0], 0.5);
      assert.equal(s.samples[47999], -0.5);
      assert(s.samples.slice(48000).every(x => x === 0));
      return {text: '实际测试。'};
    },
  };
}
function synthetic() {
  const wav = Buffer.alloc(44 + 96000);
  Buffer.from('524946460000000057415645666d74201000000001000100803e0000007d0000020010006461746100000000', 'hex').copy(wav);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.writeUInt32LE(wav.length - 44, 40);
  wav.writeInt16LE(16384, 44);
  wav.writeInt16LE(-16384, wav.length - 2);
  return wav;
}

async function run() {
  const [dir, file] = process.argv.slice(2);
  const wav = file ? fs.readFileSync(file) : synthetic();
  assert.equal(wav.toString('ascii', 36, 40), 'data', 'Use a canonical 44-byte test WAV');
  assert.equal(wav.readUInt32LE(24), 16000);
  const server = createWorker(dir ? loadRecognizer(dir) : mock());
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'xasr-'));
  try {
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    const url = 'http://127.0.0.1:' + server.address().port;
    const sample = path.join(tmp, '中文 sample.wav');
    const cancelled = path.join(tmp, 'cancel.wav');
    const post = (route, name = sample, preview = false) => fetch(url + '/' + route, {
      method: 'POST', headers: {'Content-Type': 'application/json', Accept: preview ? 'application/x-ndjson' : '*/*'}, body: JSON.stringify({path: name}),
    });
    const health = await (await fetch(url + '/health')).json();
    assert.equal(health.service, 'qingyu-xasr-v1');
    assert.equal(health.preview, 'ndjson-v1');
    assert.equal((await post('stream/start', 'relative.wav')).status, 400);
    const partial = Buffer.from(wav.subarray(0, Math.min(48045, wav.length - 2)));
    partial.writeUInt32LE(0, 4);
    partial.writeUInt32LE(0, 40);
    fs.writeFileSync(cancelled, partial);
    const cancelStream = await post('stream/start', cancelled, true);
    const cancelFinished = cancelStream.text();
    assert.equal(cancelStream.status, 200);
    await delay(180);
    fs.unlinkSync(cancelled);
    await cancelFinished;
    fs.writeFileSync(sample, partial.subarray(0, 42));
    assert.equal((await post('stream/start')).status, 202);
    await delay(160);
    fs.appendFileSync(sample, partial.subarray(42));
    await delay(610);
    fs.appendFileSync(sample, wav.subarray(partial.length));
    const fd = fs.openSync(sample, 'r+');
    try { fs.writeSync(fd, wav, 0, 44, 0); } finally { fs.closeSync(fd); }
    const start = performance.now();
    const result = await post('transcribe');
    const transcript = await result.text();
    const ms = Math.round(performance.now() - start);
    assert.equal(result.status, 200, transcript);
    const count = Number(result.headers.get('X-ASR-Streamed-Samples'));
    assert(count > 0 && count <= (wav.length - 44) / 2);
    const retry = await post('transcribe');
    assert.equal(retry.headers.get('X-ASR-Streamed-Samples'), '0');
    assert.equal(await retry.text(), transcript);
    assert.equal((await post('transcribe', cancelled)).status, 400);
    const preview = await post('stream/start', sample, true);
    assert.equal(preview.headers.get('content-type'), 'application/x-ndjson');
    const reader = preview.body.getReader();
    const first = reader.read();
    await delay(850);
    const live = await post('transcribe');
    assert.equal(await live.text(), transcript);
    let stream = '';
    for (let chunk = await first; !chunk.done; chunk = await reader.read())
      stream += Buffer.from(chunk.value).toString('utf8');
    const updates = stream.trim().split('\n').filter(Boolean).map(line => JSON.parse(line).text);
    if (!dir || wav.length > 64044) assert(updates.some(Boolean), 'no draft from a long clip');
    assert(updates.every((s, i) => s !== updates[i - 1]));
    const disconnected = await post('stream/start', sample, true);
    await disconnected.body.cancel();
    await delay(460);
    const afterDisconnect = await post('transcribe');
    assert(Number(afterDisconnect.headers.get('X-ASR-Streamed-Samples')) > 0);
    assert.equal(await afterDisconnect.text(), transcript);
    const extra = Buffer.concat([wav.subarray(0, 36), Buffer.from('JUNK\x01\0\0\0Z\0'), wav.subarray(36)]);
    extra.writeUInt32LE(extra.length - 8, 4);
    fs.writeFileSync(sample, extra);
    assert.equal(await (await post('transcribe')).text(), transcript);
    fs.writeFileSync(sample, wav.subarray(0, -6));
    assert.equal((await post('transcribe')).status, 400);
    fs.writeFileSync(sample, Buffer.from(wav).fill(0, 44));
    assert.equal((await post('transcribe')).status, 422);
    if (dir) {
      // An imported 48 kHz file must finish at its original rate. A rate change
      // inside an online stream aborts the native recognizer, killing /health too.
      const highRate = Buffer.alloc(44 + (wav.length - 44) * 3);
      wav.copy(highRate, 0, 0, 44);
      highRate.writeUInt32LE(highRate.length - 8, 4);
      highRate.writeUInt32LE(48000, 24);
      highRate.writeUInt32LE(96000, 28);
      highRate.writeUInt32LE(highRate.length - 44, 40);
      for (let i = 44; i < wav.length; i += 2)
        for (let j = 0; j < 3; ++j) highRate.writeInt16LE(wav.readInt16LE(i), 44 + (i - 44) * 3 + j * 2);
      fs.writeFileSync(sample, highRate);
      const imported = await post('transcribe');
      assert.equal(imported.status, 200, await imported.text());
      assert.equal((await fetch(url + '/health')).status, 200);
    }
    console.log(JSON.stringify({transcript, updates, streamedSamples: count, finishMs: ms}));
  } finally {
    server.close();
    fs.rmSync(tmp, {recursive: true, force: true});
  }
}
run().catch(e => { console.error(e); process.exitCode = 1; });
