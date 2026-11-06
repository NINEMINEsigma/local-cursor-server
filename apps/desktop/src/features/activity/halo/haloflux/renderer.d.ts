export interface HalofluxRenderer {
  readonly canvas: HTMLCanvasElement;
  setActivity(concurrent: number, perMinute: number): void;
  step(dt: number): void;
  dispose(): void;
}

export function createHalofluxRenderer(pixelRatio?: number): HalofluxRenderer;
