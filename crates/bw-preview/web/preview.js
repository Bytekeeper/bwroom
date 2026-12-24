// Plays a classic StarCraft replay as a minimap time-lapse in a canvas.
//
//   import { playPreview } from "./preview/preview.js";
//   const stop = playPreview(canvas, replayUrl, { onTime: (seconds) => ... });

let compiled;

// Compiled once per page, so only the first preview waits for it.
function compile() {
  compiled ??= WebAssembly.compileStreaming(
    fetch(new URL("bw_preview.wasm", import.meta.url)),
  ).catch((error) => {
    compiled = undefined;
    throw error;
  });
  return compiled;
}

// Browsers refuse to start a worker from another site, but a local one may import from there.
function startWorker() {
  const source = `import ${JSON.stringify(new URL("worker.js", import.meta.url).href)};`;
  const url = URL.createObjectURL(new Blob([source], { type: "text/javascript" }));
  const worker = new Worker(url, { type: "module" });
  return { worker, url };
}

async function fetchReplay(url, signal) {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error(`replay: HTTP ${response.status}`);
  return response.arrayBuffer();
}

/**
 * Starts playing at once and returns a function that stops it.
 * `speed` is game time per real time: 60 plays one game minute per second.
 * `onStart` gets the players as `[{ name, color }]`, with the colours of the minimap.
 * `onUnits` gets, twice per second and in the order of `onStart`, each player's
 * `{ supply, workers, units }`. `workers` is `{ name, icon, count }`, where `icon` is an address
 * for an `<img>`. `units` holds five of these, the army units worth most; a type keeps its place
 * while it is listed, and an unused place is `null`.
 * `onTime` gets the game time in seconds with every picture.
 */
export function playPreview(canvas, replayUrl, options = {}) {
  const { speed = 60, onStart, onUnits, onTime, onEnd, onError = console.error } = options;
  const abort = new AbortController();
  let running;

  const stop = () => {
    abort.abort();
    running?.worker.terminate();
    if (running) URL.revokeObjectURL(running.url);
    running = undefined;
  };
  const fail = (error) => {
    if (abort.signal.aborted) return;
    stop();
    onError(error);
  };

  Promise.all([compile(), fetchReplay(replayUrl, abort.signal)])
    .then(([module, replay]) => {
      if (abort.signal.aborted) return;
      running = startWorker();
      const { worker } = running;
      const context = canvas.getContext("2d");
      worker.onerror = (event) => fail(new Error(event.message || "worker failed"));
      worker.onmessage = ({ data }) => {
        if (abort.signal.aborted) return;
        if (data.error) return fail(new Error(data.error));
        if (data.players) return onStart?.(data.players);
        if (data.units) return onUnits?.(data.units);
        if (canvas.width !== data.width || canvas.height !== data.height) {
          canvas.width = data.width;
          canvas.height = data.height;
        }
        context.putImageData(new ImageData(data.pixels, data.width, data.height), 0, 0);
        onTime?.(data.seconds);
        if (data.done) {
          stop();
          onEnd?.();
        }
      };
      worker.postMessage({ module, replay, speed, units: !!onUnits }, [replay]);
    })
    .catch(fail);
  return stop;
}
