// Optional local worker for TinyASR. Runs its WebAssembly build, so Node.js 18 or later is all it needs.
// node scripts/tinyasr-worker.cjs [model-directory] [port] [language]
'use strict';
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const zlib = require('node:zlib');
const {once} = require('node:events');
const {Worker, isMainThread, parentPort, workerData} = require('node:worker_threads');

const rate = 16000;
const stack = 1 << 20;
const spins = 2000; // The next step usually follows within microseconds, so look a few times before sleeping.
const now = () => performance.now() / 1000;

// One shared Int32Array drives the helpers. A step is task(context, i) for every i below COUNT.
const STEP = 0, COUNT = 1, NEXT = 2, DONE = 3, TASK = 4, CONTEXT = 5;

function runShare(control, run) {
  for (;;) {
    const i = Atomics.add(control, NEXT, 1);
    if (i >= control[COUNT]) return;
    run(control[TASK], control[CONTEXT], i);
  }
}

function help({module, memory, control, stackTop, tls}) {
  const wasm = new WebAssembly.Instance(module, {env: {memory, now, parallel_for() { throw Error('nested step'); }}}).exports;
  wasm.__stack_pointer.value = stackTop;
  wasm.__wasm_init_tls(tls);
  let seen = 0;
  parentPort.postMessage('ready');
  for (;;) {
    for (let k = 0; Atomics.load(control, STEP) === seen; ++k) if (k > spins) Atomics.wait(control, STEP, seen);
    seen = Atomics.load(control, STEP);
    runShare(control, wasm.tinyasr_web_task);
    Atomics.add(control, DONE, 1);
    Atomics.notify(control, DONE);
  }
}

/// Takes the file as downloaded (.gz) or unpacked.
function modelFile(dir, name) {
  const found = [name, name + '.gz'].map(file => path.join(dir, file)).find(file => fs.existsSync(file));
  if (!found) throw Error('Missing ' + name + ' in ' + dir);
  return found;
}

// A pack is named after its languages, such as zh.tzf or en-es-it-pt.tzf.
function languagePack(dir, language) {
  const base = language.toLowerCase().split('-')[0];
  const packs = fs.readdirSync(dir).filter(file => /\.tzf(\.gz)?$/.test(file)).sort();
  const pack = packs.find(file => file.split('.')[0].split('-').includes(base));
  if (!pack) throw Error('No model for "' + language + '" in ' + dir);
  return path.join(dir, pack);
}

// The first build is about a quarter faster, and Node.js 22 or later runs it.
function engine(dir) {
  const files = ['tinyasr-mt-relaxed.wasm', 'tinyasr-mt.wasm'].map(name => path.join(dir, name)).filter(file => fs.existsSync(file));
  const code = files.map(file => fs.readFileSync(file)).find(bytes => WebAssembly.validate(bytes));
  if (code) return new WebAssembly.Module(code);
  throw Error(files.length ? 'This Node.js needs tinyasr-mt.wasm in ' + dir : 'Missing tinyasr-mt.wasm in ' + dir);
}

// Helpers make Node.js 18 on ARM several times slower instead of faster.
const helpersPay = process.arch !== 'arm64' || parseInt(process.versions.node, 10) >= 20;

async function loadRecognizer(dir, language = 'zh', threads = helpersPay ? Math.max(2, Math.min(4, os.cpus().length)) : 1) {
  const module = engine(dir);
  // The engine asks for exactly these limits, in 64 KiB pages.
  const memory = new WebAssembly.Memory({initial: 1024, maximum: 16384, shared: true});
  const control = new Int32Array(new SharedArrayBuffer(32));
  const helpers = threads - 1;
  const wasm = new WebAssembly.Instance(module, {env: {memory, now, parallel_for(count, task, context) {
    control[COUNT] = count;
    control[TASK] = task;
    control[CONTEXT] = context;
    Atomics.store(control, NEXT, 0);
    Atomics.store(control, DONE, 0);
    Atomics.add(control, STEP, 1);
    Atomics.notify(control, STEP);
    runShare(control, wasm.tinyasr_web_task);
    // Every helper reports once per step. The context is gone after this returns.
    for (let k = 0, done; (done = Atomics.load(control, DONE)) < helpers; ++k) if (k > spins) Atomics.wait(control, DONE, done);
  }}}).exports;
  await Promise.all(Array.from({length: helpers}, () => {
    const helper = new Worker(__filename, {workerData: {module, memory, control,
      stackTop: wasm.tinyasr_alloc(stack) + stack, tls: wasm.tinyasr_alloc(wasm.__tls_size.value)}});
    helper.unref();
    return once(helper, 'message');
  }));

  // The memory grows, so take a fresh view each time.
  const bytes = () => new Uint8Array(memory.buffer);
  const problem = wasm.tinyasr_alloc(512);
  function text(at) {
    const all = bytes();
    return Buffer.from(all.slice(at, all.indexOf(0, at))).toString('utf8');
  }
  // Straight into the engine's memory. A copy in a JavaScript buffer would cost another 50 MB.
  async function load(file) {
    const packed = file.endsWith('.gz');
    let size = fs.statSync(file).size;
    if (packed) {
      const tail = Buffer.alloc(4);
      const fd = fs.openSync(file, 'r');
      try { fs.readSync(fd, tail, 0, 4, size - 4); } finally { fs.closeSync(fd); }
      size = tail.readUInt32LE(0);
    }
    const at = wasm.tinyasr_alloc(size);
    let used = 0;
    const input = fs.createReadStream(file);
    try {
      for await (const chunk of packed ? input.pipe(zlib.createGunzip()) : input) {
        if (used + chunk.length > size) break;
        bytes().set(chunk, at + used);
        used += chunk.length;
      }
    } catch { used = 0; }
    if (used !== size) throw Error('Damaged ' + path.basename(file) + ', download it again');
    return [at, size];
  }
  const model = await load(languagePack(dir, language));
  const vad = await load(modelFile(dir, 'silero_vad.onnx'));
  const models = wasm.tinyasr_load(...model, ...vad, problem, 512);
  if (!models) throw Error(text(problem));
  wasm.tinyasr_dealloc(...model);
  wasm.tinyasr_dealloc(...vad);
  wasm.tinyasr_set_parallel_for(models, wasm.tinyasr_web_parallel_for(), 0, threads);
  const code = Buffer.from(language + '\0');
  const languageAt = wasm.tinyasr_alloc(code.length);
  bytes().set(code, languageAt);

  function decode(samples) {
    const job = wasm.tinyasr_file_new(models, languageAt, 0, problem, 512);
    if (!job) throw Error(text(problem));
    let out = '';
    function drain() {
      for (let at; (at = wasm.tinyasr_file_next(job));)
        for (const word of JSON.parse(text(at))) out += (word.join || !out ? '' : ' ') + word.text;
    }
    // The engine finds the pauses itself, so long recordings need no cutting.
    const step = rate * 5;
    const at = wasm.tinyasr_alloc(step * 4);
    for (let start = 0; start < samples.length; start += step) {
      const part = samples.subarray(start, start + step);
      new Float32Array(memory.buffer, at, part.length).set(part);
      wasm.tinyasr_file_push(job, at, part.length);
      drain();
    }
    wasm.tinyasr_dealloc(at, step * 4);
    wasm.tinyasr_file_finish(job);
    drain();
    wasm.tinyasr_file_free(job);
    return out.trim().replace(/([\u3400-\u9fff，。！？；：]) +(?=[\u3400-\u9fff])/gu, '$1');
  }
  decode(new Float32Array(rate)); // Reports a language the pack lacks now, not at the first dictation.
  return {decode, name: 'TinyASR-' + language};
}

function readWave(file) {
  const data = fs.readFileSync(file);
  if (data.toString('latin1', 0, 4) !== 'RIFF' || data.toString('latin1', 8, 12) !== 'WAVE') throw Error('Not a WAV file');
  let pcm = false;
  for (let at = 12; at + 8 <= data.length;) {
    const tag = data.toString('latin1', at, at + 4);
    const size = data.readUInt32LE(at + 4);
    at += 8;
    if (tag === 'fmt ')
      pcm = data.readUInt16LE(at) === 1 && data.readUInt16LE(at + 2) === 1 && data.readUInt32LE(at + 4) === rate && data.readUInt16LE(at + 14) === 16;
    if (tag === 'data') {
      if (!pcm) break;
      const samples = new Float32Array(Math.floor(Math.min(size, data.length - at) / 2));
      for (let i = 0; i < samples.length; ++i) samples[i] = data.readInt16LE(at + i * 2) / 32768;
      return samples;
    }
    at += size + size % 2;
  }
  throw Error('Expected 16 kHz mono PCM16');
}

function transcribe(recognizer, samples) {
  // A muted mic can produce digital silence. Do not let the model invent speech for it.
  if (samples.every(value => value === samples[0])) return '';
  const heard = recognizer.decode(samples);
  if (heard) return heard;
  // Speech that starts at once can be missed. Silence in front brings it back.
  const padded = new Float32Array(samples.length + rate * 0.3);
  padded.set(samples, rate * 0.3);
  return recognizer.decode(padded);
}

function createWorker(recognizer) {
  return http.createServer(async (req, res) => {
    function reply(code, text, type = 'text/plain') {
      res.writeHead(code, {'Content-Type': type + '; charset=utf-8', 'Cache-Control': 'no-store'});
      res.end(text);
    }
    if (req.method === 'GET' && req.url === '/health')
      return reply(200, JSON.stringify({ok: true, model: recognizer.name}), 'application/json');
    if (req.method !== 'POST' || req.url !== '/transcribe') return reply(404, 'Not found');
    if (req.headers.origin || !/^application\/json\b/i.test(req.headers['content-type'] || ''))
      return reply(415, 'Expected a local JSON request');
    try {
      let body = '';
      req.setEncoding('utf8');
      for await (const chunk of req) {
        body += chunk;
        if (body.length > 65536) {
          res.setHeader('Connection', 'close'); // The rest of the body is never read.
          return reply(413, 'Invalid path');
        }
      }
      const file = JSON.parse(body).path;
      if (typeof file !== 'string' || !path.isAbsolute(file) || !/\.wav$/i.test(file)
          || /^[\\/]{2}/.test(file) || !fs.statSync(file).isFile()) return reply(400, 'Expected a local WAV file');
      const text = transcribe(recognizer, readWave(file));
      res.setHeader('X-ASR-Model', 'TinyASR');
      return text ? reply(200, text) : reply(422, 'no speech recognized');
    } catch (err) {
      reply(400, 'Cannot transcribe local WAV');
      // The engine's memory can't be trusted after a crash inside it.
      if (err instanceof WebAssembly.RuntimeError) {
        console.error('TinyASR stopped: ' + err.message);
        process.exitCode = 1;
        res.on('close', () => process.exit());
      }
    }
  });
}

module.exports = {createWorker, loadRecognizer};
if (!isMainThread) help(workerData);
else if (require.main === module) {
  const dir = path.resolve(process.argv[2] || path.join(__dirname, '..', 'data', 'models', 'tinyasr'));
  const port = Number(process.argv[3] || 18416);
  loadRecognizer(dir, process.argv[4]).then(recognizer => {
    const server = createWorker(recognizer);
    server.on('error', err => {
      console.error('TinyASR could not bind to 127.0.0.1:' + port + ' (' + err.code + ')');
      process.exitCode = 1;
    });
    server.listen(port, '127.0.0.1', () => console.log('TinyASR ready on 127.0.0.1:' + port));
  }).catch(err => {
    console.error('TinyASR cannot start. ' + err.message + '. See docs/LOCAL_ASR.md#tinyasr');
    process.exitCode = 1;
  });
}
