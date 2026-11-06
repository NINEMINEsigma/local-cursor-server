/** One scale for both axes preserves circular geometry at every viewport size. */
export function presentScene(target: HTMLCanvasElement, scene: HTMLCanvasElement) {
  const ctx = target.getContext("2d", { alpha: false });
  if (!ctx) return;
  const scale = Math.max(target.width / scene.width, target.height / scene.height);
  const width = scene.width * scale;
  const height = scene.height * scale;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(scene, (target.width - width) / 2, (target.height - height) / 2, width, height);
}
