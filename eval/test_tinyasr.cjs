// node eval/test_tinyasr.cjs [model-directory synthetic-16k-mono-pcm16.wav [language]]
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {once} = require('node:events');
const {createWorker, loadRecognizer} = require('../scripts/tinyasr-worker.cjs');

function wave(samples, {rate = 16000, junk = false} = {}) {
  const extra = junk ? Buffer.from('JUNK\x01\0\0\0Z\0', 'latin1') : Buffer.alloc(0);
  const wav = Buffer.alloc(44 + extra.length + samples.length * 2);
  Buffer.from('524946460000000057415645666d74201000000001000100803e0000007d000002001000', 'hex').copy(wav);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate * 2, 28);
  extra.copy(wav, 36);
  wav.write('data', 36 + extra.length, 'latin1');
  wav.writeUInt32LE(samples.length * 2, 40 + extra.length);
  samples.forEach((value, i) => wav.writeInt16LE(value, 44 + extra.length + i * 2));
  return wav;
}

async function run() {
  const [dir, file, language] = process.argv.slice(2);
  // Hears nothing when speech starts at once, like the real model now and then.
  const heard = [];
  const mock = {name: 'TinyASR-zh', decode(samples) {
    heard.push(samples.length);
    if (samples[1] === 0.25) throw new Error('decoder');
    return samples[0] === 0 && samples.some(value => value === 0.5) ? '实际测试。' : '';
  }};
  const server = createWorker(dir ? await loadRecognizer(dir, language) : mock);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'tinyasr-'));
  try {
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    const url = 'http://127.0.0.1:' + server.address().port;
    const sample = path.join(tmp, '中文 sample.wav');
    const post = (body, headers = {'Content-Type': 'application/json'}) => fetch(url + '/transcribe', {method: 'POST', headers, body});
    const transcribe = async wav => {
      fs.writeFileSync(sample, wav);
      const reply = await post(JSON.stringify({path: sample}));
      return {status: reply.status, text: await reply.text(), model: reply.headers.get('x-asr-model')};
    };
    const health = await (await fetch(url + '/health')).json();
    assert.equal(health.ok, true);
    assert(health.model.startsWith('TinyASR-'));
    assert.equal((await fetch(url + '/status')).status, 404);
    assert.equal((await post(JSON.stringify({path: 'relative.wav'}))).status, 400);
    assert.equal((await post(JSON.stringify({path: path.join(tmp, 'missing.wav')}))).status, 400);
    assert.equal((await post('{}', {'Content-Type': 'text/plain'})).status, 415);
    assert.equal((await post('{}', {'Content-Type': 'application/json', Origin: 'https://example.com'})).status, 415);
    assert.equal((await post(JSON.stringify({path: 'x'.repeat(70000)}))).status, 413);
    assert.equal((await transcribe(Buffer.from('not audio'))).status, 400);

    const silence = await transcribe(wave(Array(16000).fill(0)));
    assert.deepEqual([silence.status, silence.text], [422, 'no speech recognized']);
    if (!dir) {
      assert.deepEqual(heard, [], 'digital silence never reaches the model');
      const speech = [16384, ...Array(15998).fill(1), -16384];
      const result = await transcribe(wave(speech));
      assert.deepEqual(result, {status: 200, text: '实际测试。', model: 'TinyASR'});
      assert.deepEqual(heard, [16000, 20800], 'one retry, with 0.3 s of silence in front');
      assert.equal((await transcribe(wave(speech, {junk: true}))).text, '实际测试。');
      assert.equal((await transcribe(wave(speech, {rate: 48000}))).status, 400);
      heard.length = 0;
      assert.equal((await transcribe(wave(Array(16000).fill(0).map((_, i) => i % 2)))).status, 422);
      assert.deepEqual(heard, [16000, 20800], 'gives up after one retry');
      assert.equal((await transcribe(wave([1, 8192, 1]))).status, 400);
      assert.equal((await fetch(url + '/health')).status, 200, 'one bad recording does not end the service');
      console.log('OK');
      return;
    }
    const start = performance.now();
    const first = await transcribe(fs.readFileSync(file));
    const ms = Math.round(performance.now() - start);
    assert.equal(first.status, 200, first.text);
    assert.equal(first.model, 'TinyASR');
    assert.equal((await transcribe(fs.readFileSync(file))).text, first.text);
    console.log(JSON.stringify({transcript: first.text, ms}));
  } finally {
    server.close();
    fs.rmSync(tmp, {recursive: true, force: true});
  }
}
run().catch(err => { console.error(err); process.exitCode = 1; });
