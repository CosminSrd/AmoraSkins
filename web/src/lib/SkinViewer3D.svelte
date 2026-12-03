<script lang="ts">
  import { onMount } from "svelte";
  import { SkinViewer, WalkingAnimation } from "skinview3d";

  interface Props {
    skinUrl: string | null;
    capeUrl: string | null;
    model: "classic" | "slim";
  }

  let { skinUrl, capeUrl, model }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let viewer: SkinViewer | null = null;
  let walking = $state(true);

  onMount(() => {
    if (!canvasEl) return;
    viewer = new SkinViewer({
      canvas: canvasEl,
      width: 300,
      height: 390,
      skin: skinUrl ?? undefined,
      cape: capeUrl ?? undefined,
    });
    viewer.autoRotate = true;
    viewer.autoRotateSpeed = 0.65;
    viewer.animation = new WalkingAnimation();
    viewer.animation.speed = 0.7;

    return () => {
      viewer?.dispose();
      viewer = null;
    };
  });

  $effect(() => {
    if (!viewer) return;
    if (skinUrl) {
      viewer.loadSkin(skinUrl, { model: model === "slim" ? "slim" : "default" });
    } else {
      viewer.loadSkin(null);
    }
  });

  $effect(() => {
    if (!viewer) return;
    if (capeUrl) {
      viewer.loadCape(capeUrl);
    } else {
      viewer.loadCape(null);
    }
  });

  function toggleAnimation() {
    if (!viewer) return;
    walking = !walking;
    if (viewer.animation) {
      viewer.animation.paused = !walking;
    }
    viewer.autoRotate = walking;
  }
</script>

<div class="viewer-box">
  <canvas bind:this={canvasEl}></canvas>
  <div class="viewer-controls">
    <button class="btn" onclick={toggleAnimation}>
      {walking ? "Pausar rotación" : "Reanudar animación"}
    </button>
  </div>
</div>

<style>
  .viewer-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 14px;
    background: radial-gradient(circle at center, rgba(139, 92, 246, 0.14), rgba(10, 12, 18, 0.85) 72%);
    border-radius: 12px;
    border: 1px solid var(--border-subtle);
  }

  canvas {
    border-radius: 8px;
    cursor: grab;
  }

  canvas:active {
    cursor: grabbing;
  }

  .viewer-controls {
    display: flex;
    gap: 8px;
  }
</style>
