// Runs the simulation for preview.js, away from the page's own thread.

// One game frame at the "fastest" setting, which all competitive games use.
const FRAME_MS = 42;
const PICTURE_MS = 1000 / 30;

onmessage = async ({ data: { module, replay, speed } }) => {
  try {
    await play(module, new Uint8Array(replay), speed);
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

async function play(module, replay, speed) {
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
  send(game.step(0));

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
    send(game.step(frames));
  }
}
