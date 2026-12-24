// Runs the simulation for preview.js, away from the page's own thread.

// One game frame at the "fastest" setting, which all competitive games use.
const FRAME_MS = 42;
const PICTURE_MS = 1000 / 30;
// Faster than this, the numbers are unreadable.
const UNITS_MS = 500;
const UNIT_ROWS = 5;

onmessage = async ({ data: { module, replay, speed, units } }) => {
  try {
    await play(module, new Uint8Array(replay), speed, units);
  } catch (error) {
    postMessage({ error: String(error?.message ?? error) });
  }
};

// Names are UTF-8 or, from older games, nearly always ASCII or Korean.
function decodeName(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("euc-kr").decode(bytes);
  }
}

function readPlayers(game) {
  const data = new Uint8Array(game.memory.buffer, game.players(), game.players_len());
  const players = [];
  for (let i = 0; i < data.length; i += 4 + data[i + 3]) {
    const [red, green, blue, length] = data.subarray(i, i + 4);
    const name = decodeName(data.subarray(i + 4, i + 4 + length));
    players.push({ name, color: `rgb(${red}, ${green}, ${blue})` });
  }
  return players;
}

async function readUnitType(game, type) {
  const start = game.name(type);
  const name = new TextDecoder().decode(new Uint8Array(game.memory.buffer, start, game.name_len()));
  const width = game.icon_width();
  const height = game.icon_height();
  const picture = game.icon(type);
  const pixels = new Uint8ClampedArray(game.memory.buffer, picture, 4 * width * height).slice();
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext("2d").putImageData(new ImageData(pixels, width, height), 0, 0);
  // Unlike an object URL, a data URL still works after this worker has ended.
  const icon = new FileReaderSync().readAsDataURL(await canvas.convertToBlob());
  return { name, icon };
}

// `types` keeps the names and icons that were read before.
async function readUnits(game, types) {
  const start = game.units();
  const data = new Int32Array(game.memory.buffer, start, game.units_len()).slice();
  const entry = async (type, count) => {
    if (type < 0) return null;
    if (!types.has(type)) types.set(type, await readUnitType(game, type));
    return { ...types.get(type), count };
  };
  const players = [];
  for (let i = 0; i < data.length; i += 3 + 2 * UNIT_ROWS) {
    const workers = await entry(data[i + 1], data[i + 2]);
    const units = [];
    for (let row = 0; row < UNIT_ROWS; row++) {
      units.push(await entry(data[i + 3 + 2 * row], data[i + 4 + 2 * row]));
    }
    players.push({ supply: data[i], workers, units });
  }
  return players;
}

async function play(module, replay, speed, wantUnits) {
  const game = (await WebAssembly.instantiate(module)).exports;
  const input = game.input(replay.length);
  new Uint8Array(game.memory.buffer, input, replay.length).set(replay);
  if (!game.load()) {
    const text = new Uint8Array(game.memory.buffer, game.error(), game.error_len());
    throw new Error(new TextDecoder().decode(text));
  }
  postMessage({ players: readPlayers(game) });
  const width = game.width();
  const height = game.height();
  const send = (frame) => {
    const start = game.draw();
    const pixels = new Uint8ClampedArray(game.memory.buffer, start, 4 * width * height).slice();
    const seconds = (frame * FRAME_MS) / 1000;
    postMessage({ pixels, width, height, seconds, done: !!game.is_done() }, [pixels.buffer]);
  };
  const types = new Map();
  let unitsSent = -Infinity;
  const sendUnits = async () => {
    const due = performance.now() - unitsSent >= UNITS_MS || game.is_done();
    if (!wantUnits || !due) return;
    unitsSent = performance.now();
    postMessage({ units: await readUnits(game, types) });
  };
  const first = game.step(0);
  await sendUnits();
  send(first);

  let last = performance.now();
  let owed = 0;
  while (!game.is_done()) {
    await new Promise((resolve) => setTimeout(resolve, last + PICTURE_MS - performance.now()));
    const now = performance.now();
    // A slow computer plays slower instead of falling further and further behind.
    owed += (Math.min(now - last, 2 * PICTURE_MS) * speed) / FRAME_MS;
    last = now;
    const frames = Math.floor(owed);
    owed -= frames;
    const frame = game.step(frames);
    // Before the picture, as the page ends this worker with the last one.
    await sendUnits();
    send(frame);
  }
}
