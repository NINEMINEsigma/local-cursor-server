import { useEffect, useRef } from "react";
import type { ActivitySnapshot } from "../../shared/api";
import { createHalofluxRenderer, type HalofluxRenderer } from "./halo/haloflux/renderer.js";
import { presentScene } from "./halo/viewport";
import styles from "./ActivityPage.module.scss";

export function ActivityHalo({ snapshot, animate }: { snapshot: ActivitySnapshot | null; animate: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const renderer = useRef<HalofluxRenderer | null>(null);
  const enabled = useRef(animate);
  const syncAnimation = useRef<() => void>(() => {});

  useEffect(() => {
    const node = canvas.current;
    if (!node) return;
    const scene = createHalofluxRenderer(Math.min(window.devicePixelRatio || 1, 2));
    renderer.current = scene;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let frame = 0, last = 0;
    const paint = () => presentScene(node, scene.canvas);
    const tick = (now: number) => {
      if (now - last >= 1000 / 30) {
        scene.step((now - last) / 1000);
        last = now;
        paint();
      }
      frame = requestAnimationFrame(tick);
    };
    const sync = () => {
      cancelAnimationFrame(frame);
      if (enabled.current && !document.hidden && !reduced.matches) {
        last = performance.now();
        frame = requestAnimationFrame(tick);
      }
    };
    const resize = () => {
      const { width, height } = node.getBoundingClientRect();
      if (!width || !height) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      node.width = Math.max(1, Math.round(width * dpr));
      node.height = Math.max(1, Math.round(height * dpr));
      // Present the last frame even when paused; never rebuild or advance the scene.
      paint();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    window.addEventListener("resize", resize);
    reduced.addEventListener("change", sync);
    document.addEventListener("visibilitychange", sync);
    syncAnimation.current = sync;
    resize();
    sync();
    return () => {
      syncAnimation.current = () => {};
      renderer.current = null;
      cancelAnimationFrame(frame);
      observer.disconnect();
      window.removeEventListener("resize", resize);
      reduced.removeEventListener("change", sync);
      document.removeEventListener("visibilitychange", sync);
      scene.dispose();
    };
  }, []);

  useEffect(() => {
    enabled.current = animate;
    syncAnimation.current();
  }, [animate]);

  useEffect(() => {
    renderer.current?.setActivity(snapshot?.running ?? 0, snapshot?.requests_last_minute ?? 0);
  }, [snapshot]);

  return <canvas ref={canvas} className={styles.canvas} aria-hidden="true" />;
}
