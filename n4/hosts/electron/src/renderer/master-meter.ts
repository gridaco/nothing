const floorDb = -60;
const pollMs = 40;
const holdMs = 1000;
const levelFallDbPerMs = 0.045;
const holdFallDbPerMs = 0.025;

function dbfs(peak: number) {
  return Math.max(floorDb, Math.min(0, 20 * Math.log10(peak)));
}

function fillFraction(db: number) {
  return (db - floorDb) / -floorDb;
}

export function mountMasterMeter(panel: HTMLElement, readPeaks: () => Promise<[number, number]>) {
  const readouts = panel.querySelectorAll<HTMLElement>('[data-role=meter-peak]');
  const channels = Array.from(panel.querySelectorAll<HTMLElement>('.viewer-meter-track'), (track, i) => ({
    track,
    readout: readouts[i],
    fill: track.querySelector<HTMLElement>('.viewer-meter-fill')!,
    marker: track.querySelector<HTMLElement>('.viewer-meter-hold')!,
    level: floorDb,
    held: floorDb,
    holdUntil: 0,
  }));
  let timer: number | undefined;
  let reading = false;
  let disposed = false;
  let visibility = 0;
  let lastUpdate = performance.now();

  function render(channel: (typeof channels)[number], level: number, held: number) {
    if (level !== channel.level) {
      channel.level = level;
      channel.fill.style.transform = `scaleY(${fillFraction(level)})`;
      channel.track.setAttribute('aria-valuenow', String(Math.round(level)));
    }
    if (held !== channel.held) {
      channel.held = held;
      channel.readout.textContent = held > floorDb ? String(Math.round(held)) : '−∞';
      channel.marker.hidden = held <= floorDb;
      channel.marker.style.bottom = `${100 * fillFraction(held)}%`;
    }
  }

  function draw(peaks: [number, number], now: number) {
    for (const [i, channel] of channels.entries()) {
      const peak = dbfs(peaks[i]);
      const level = Math.max(peak, channel.level - (now - lastUpdate) * levelFallDbPerMs);
      if (peak >= channel.held && peak > floorDb) channel.holdUntil = now + holdMs;
      const held = Math.max(peak, channel.held - Math.max(0, now - Math.max(lastUpdate, channel.holdUntil)) * holdFallDbPerMs);
      render(channel, level, held);
    }
    lastUpdate = now;
  }

  function schedule(delay: number) {
    if (!disposed && !document.hidden && !reading && timer === undefined)
      timer = window.setTimeout(() => { void poll(); }, delay);
  }

  async function poll() {
    timer = undefined;
    if (disposed || document.hidden) return;
    reading = true;
    const visible = visibility;
    let next = pollMs;
    try {
      const peaks = await readPeaks();
      if (!disposed && !document.hidden && visible === visibility) draw(peaks, performance.now());
    } catch {
      // Optional telemetry can lose a request during document close or while the host is busy.
      if (!disposed && !document.hidden && visible === visibility) draw([0, 0], performance.now());
      next = 500;
    } finally {
      reading = false;
      schedule(next);
    }
  }

  function cancelTimer() {
    window.clearTimeout(timer);
    timer = undefined;
  }

  function visibilityChanged() {
    visibility++;
    cancelTimer();
    if (document.hidden) {
      for (const channel of channels) {
        channel.holdUntil = 0;
        render(channel, floorDb, floorDb);
      }
      lastUpdate = performance.now();
    } else schedule(0);
  }

  panel.hidden = false;
  document.addEventListener('visibilitychange', visibilityChanged);
  schedule(0);
  return () => {
    disposed = true;
    cancelTimer();
    document.removeEventListener('visibilitychange', visibilityChanged);
  };
}
