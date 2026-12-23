import { mp4 } from "./mp4.js";
import { drive, preview } from "./preview.js";

export const RATE = 30;
const CODEC = "avc1.42E028";
const BITS = 8_000_000;
const QUEUE = 8;

const setupOf = ({ width, height }) => ({ codec: CODEC, width, height, bitrate: BITS, framerate: RATE, avc: { format: "avc" } });
const even = (side) => Math.max(2, Math.round(side / 2) * 2);
const addressed = (svg) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

export function sizeOf(svg) {
  const root = String(svg).match(/<svg\b[^>]*>/i)?.[0] || "";
  const box = root.match(/viewBox\s*=\s*["']([^"']+)/)?.[1].trim().split(/[\s,]+/).map(Number) || [];
  const side = (name) => parseFloat(root.match(new RegExp(`\\s${name}\\s*=\\s*["']([\\d.]+)`))?.[1]);
  const [width, height] = box.length === 4 ? box.slice(2) : [side("width"), side("height")];
  return width > 0 && height > 0 ? { width, height } : { width: 1080, height: 1080 };
}

export function canvasOf(svg, rest = {}) {
  const size = sizeOf(svg);
  return preview(`<style>body > svg { display: block; width: ${size.width}px; height: ${size.height}px; }</style>${svg}`, { ...size, ...rest });
}

export async function films({ width, height }) {
  if (typeof VideoEncoder === "undefined") return false;
  const found = await VideoEncoder.isConfigSupported(setupOf({ width: even(width), height: even(height) })).catch(() => null);
  return Boolean(found?.supported);
}

async function drawn(svg, { width, height }, canvas = document.createElement("canvas")) {
  const image = new Image();
  image.src = addressed(svg);
  await image.decode();
  if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
  const paper = canvas.getContext("2d");
  paper.fillStyle = "#fff";
  paper.fillRect(0, 0, width, height);
  paper.drawImage(image, 0, 0, width, height);
  return canvas;
}

const sized = (svg, { width, height }) => String(svg).replace(/<svg\b[^>]*>/i, (root) => root.replace(/\s(?:width|height)\s*=\s*("[^"]*"|'[^']*')/g, "").replace(/^<svg/i, `<svg width="${width}" height="${height}"`));

export async function png(svg) {
  const { width, height } = sizeOf(svg);
  const most = Math.max(1, 1080 / width);
  const size = { width: Math.round(width * most), height: Math.round(height * most) };
  const canvas = await drawn(sized(svg, size), size);
  return new Promise((done, failed) => canvas.toBlob((blob) => (blob ? done(blob) : failed(new Error("empty"))), "image/png"));
}

function stage(svg, size) {
  const element = canvasOf(svg, { label: "", driven: true });
  element.classList.add("film-set");
  document.body.append(element);
  let answer = null;
  const led = drive(element, (said) => said.svg && answer?.(said.svg));
  const frame = (at) => new Promise((done) => ((answer = done), led.tell({ act: "frame", at, ...size })));
  return { frame, end: () => (led.stop(), element.remove()) };
}

const breath = () => new Promise((done) => setTimeout(done));

export async function filmed(scenes, { onStep = () => null, stopped = () => false } = {}) {
  const [first] = scenes;
  const { width, height } = sizeOf(first.svg);
  const size = { width: even(width), height: even(height) };
  const samples = [];
  let setup = null;
  let broken = null;
  const encoder = new VideoEncoder({
    output: (chunk, about) => {
      setup ||= about?.decoderConfig?.description && new Uint8Array(about.decoderConfig.description);
      const data = new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      samples.push({ key: chunk.type === "key", data });
    },
    error: (error) => (broken = error),
  });
  encoder.configure(setupOf(size));
  const canvas = document.createElement("canvas");
  const total = scenes.reduce((sum, scene) => sum + scene.seconds * RATE, 0);
  let count = 0;
  try {
    for (const scene of scenes) {
      const set = stage(scene.svg, size);
      try {
        for (let at = 0; at < scene.seconds * RATE; at += 1) {
          if (stopped()) return null;
          await drawn(await set.frame((at * 1000) / RATE), size, canvas);
          const frame = new VideoFrame(canvas, { timestamp: Math.round((count * 1e6) / RATE), duration: Math.round(1e6 / RATE) });
          encoder.encode(frame, { keyFrame: count % (RATE * 2) === 0 });
          frame.close();
          count += 1;
          while (encoder.encodeQueueSize > QUEUE && !broken) await breath();
          if (broken) throw broken;
          onStep(count / total);
        }
      } finally {
        set.end();
      }
    }
    await encoder.flush();
  } finally {
    if (encoder.state !== "closed") encoder.close();
  }
  return new Blob(mp4({ ...size, rate: RATE, setup, samples }), { type: "video/mp4" });
}
