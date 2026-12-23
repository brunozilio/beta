const SCALE = 90000;
const MATRIX = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000];

const u16 = (...all) => all.flatMap((each) => [(each >>> 8) & 255, each & 255]);
const u32 = (...all) => all.flatMap((each) => [(each >>> 24) & 255, (each >>> 16) & 255, (each >>> 8) & 255, each & 255]);
const text = (words) => [...words].map((each) => each.charCodeAt(0));
const none = (count) => new Array(count).fill(0);

function box(name, ...parts) {
  const size = parts.reduce((sum, part) => sum + part.length, 8);
  const whole = new Uint8Array(size);
  whole.set([...u32(size), ...text(name)]);
  parts.reduce((at, part) => (whole.set(part, at), at + part.length), 8);
  return whole;
}

function sample({ width, height, setup }) {
  const about = [...none(6), ...u16(1), ...none(16), ...u16(width, height), ...u32(0x480000, 0x480000, 0), ...u16(1), ...none(32), ...u16(24, 0xffff)];
  return box("stsd", u32(0, 1), box("avc1", about, box("avcC", setup)));
}

function table(film, start) {
  const { samples, step } = film;
  const keys = samples.flatMap((each, at) => (each.key ? [at + 1] : []));
  return box(
    "stbl",
    sample(film),
    box("stts", u32(0, 1, samples.length, step)),
    box("stss", u32(0, keys.length, ...keys)),
    box("stsc", u32(0, 1, 1, samples.length, 1)),
    box("stsz", u32(0, 0, samples.length, ...samples.map((each) => each.data.length))),
    box("stco", u32(0, 1, start)),
  );
}

function movie(film, start) {
  const { width, height, samples, step } = film;
  const lasts = samples.length * step;
  const track = box("tkhd", u32(3, 0, 0, 1, 0, lasts, 0, 0), u16(0, 0, 0, 0), u32(...MATRIX, width * 65536, height * 65536));
  const media = box(
    "mdia",
    box("mdhd", u32(0, 0, 0, SCALE, lasts), u16(0x55c4, 0)),
    box("hdlr", u32(0, 0), text("vide"), none(12), text("video\0")),
    box("minf", box("vmhd", u32(1), none(8)), box("dinf", box("dref", u32(0, 1), box("url ", u32(1)))), table(film, start)),
  );
  const head = box("mvhd", u32(0, 0, 0, SCALE, lasts, 0x10000), u16(0x100), none(10), u32(...MATRIX), none(24), u32(2));
  return box("moov", head, box("trak", track, media));
}

export function mp4({ width, height, rate, setup, samples }) {
  const film = { width, height, samples, setup, step: SCALE / rate };
  const kind = box("ftyp", text("isom"), u32(512), text("isomiso2avc1mp41"));
  const start = kind.length + movie(film, 0).length + 8;
  const size = samples.reduce((sum, each) => sum + each.data.length, 8);
  return [kind, movie(film, start), Uint8Array.from([...u32(size), ...text("mdat")]), ...samples.map((each) => each.data)];
}
