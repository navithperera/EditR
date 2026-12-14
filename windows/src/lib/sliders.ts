// Every slider's fill, 0 to 1, as the CSS variable `--fill-n`, so Retro can draw its tray of lit cells up to the
// value, as the Mac's StyledSlider does for every Retro slider (0.6.8). Kept on each range input
// as it changes, and as sliders appear.
export function fillOf(input: { min: string; max: string; value: string }): number {
  const min = Number(input.min || 0);
  const max = Number(input.max || 100);
  const value = Number(input.value);
  if (!(max > min) || !Number.isFinite(value)) return 0;
  return Math.min(Math.max((value - min) / (max - min), 0), 1);
}

export function followSliders(root: Document = document) {
  const mark = (input: HTMLInputElement) => input.style.setProperty("--fill-n", fillOf(input).toFixed(4));
  const all = () => root.querySelectorAll<HTMLInputElement>('input[type="range"]').forEach(mark);
  root.addEventListener("input", (event) => {
    const input = event.target as HTMLInputElement | null;
    if (input?.type === "range") mark(input);
  });
  // Sliders that appear, or whose value a setting changes, are marked on the next frame.
  let queued = false;
  new MutationObserver(() => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      all();
    });
  }).observe(root.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ["value", "max", "min"] });
  all();
}
