import { describe, expect, test } from "vitest";
import type { MediaInfo } from "@aisana/shared";
import { currentPosition, formatTime } from "../src/widgets/mediaPos";

const media = (over: Partial<MediaInfo> = {}): MediaInfo => ({
  source: "Spotify.exe",
  title: "Midnight City",
  playing: true,
  positionSec: 42,
  durationSec: 244,
  positionAt: 1_000_000,
  ...over,
});

describe("currentPosition", () => {
  test("a playing track moves with the clock", () => {
    expect(currentPosition(media(), 1_000_000)).toBe(42);
    expect(currentPosition(media(), 1_010_500)).toBe(52);
  });

  test("a paused track stays at positionSec", () => {
    expect(currentPosition(media({ playing: false }), 1_500_000)).toBe(42);
  });

  test("no positionSec is unknown", () => {
    const m = media();
    delete m.positionSec;
    expect(currentPosition(m, 1_010_000)).toBeNull();
  });

  test("never beyond durationSec", () => {
    expect(currentPosition(media(), 1_900_000)).toBe(244);
  });

  test("without a duration it keeps counting", () => {
    const m = media();
    delete m.durationSec;
    expect(currentPosition(m, 1_100_000)).toBe(142);
  });

  test("a clock that is behind the agent does not move the position back", () => {
    expect(currentPosition(media(), 990_000)).toBe(42);
  });
});

describe("T56.5: the PC and the phone count one position", () => {
  // The agent keeps the fraction of a second in positionAt (whole_second_position in collectors/media.rs).
  const report = (truthMs: number, updatedAt: number, playing: boolean): MediaInfo =>
    media({ playing, positionSec: Math.floor(truthMs / 1000), positionAt: updatedAt - (truthMs % 1000) });
  const pcMs = (m: MediaInfo, now: number) => (m.positionSec ?? 0) * 1000 + (m.playing ? now - m.positionAt : 0);
  const SKEWS = [0, 1234, -3500, 86_400_000];

  test("within 100 ms of the player and of each other along the track, after a pause and after a seek", () => {
    for (const skew of SKEWS) {
      // Play from 10.37 s, pause at 40 s of wall time, resume, seek to 120.9 s.
      const segments = [
        { from: 0, truth0: 10_370, playing: true },
        { from: 40_000, truth0: 50_370, playing: false },
        { from: 50_000, truth0: 50_370, playing: true },
        { from: 80_000, truth0: 120_900, playing: true },
      ];
      for (let i = 0; i < segments.length; i++) {
        const s = segments[i]!;
        const end = segments[i + 1]?.from ?? 140_000;
        const base = 5_000_000;
        // The player reports at the start of the segment, truth at that moment known to the millisecond.
        const m = report(s.truth0, base + s.from, s.playing);
        const phone = { ...m, positionAt: m.positionAt - skew };
        for (let t = s.from; t < end; t += 37) {
          const now = base + t;
          const truth = s.playing ? s.truth0 + (t - s.from) : s.truth0;
          const onPc = pcMs(m, now);
          const onPhone = pcMs(phone, now - skew);
          expect(Math.abs(onPc - onPhone)).toBeLessThanOrEqual(100);
          if (s.playing) expect(Math.abs(onPc - truth)).toBeLessThanOrEqual(100);
          if (s.playing) expect(currentPosition(phone, now - skew)).toBe(Math.floor(truth / 1000));
        }
      }
    }
  });
});

describe("formatTime", () => {
  test("m:ss", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(5)).toBe("0:05");
    expect(formatTime(244)).toBe("4:04");
    expect(formatTime(3599)).toBe("59:59");
  });

  test("h:mm:ss from an hour", () => {
    expect(formatTime(3600)).toBe("1:00:00");
    expect(formatTime(3725)).toBe("1:02:05");
  });

  test("negative and fractional input", () => {
    expect(formatTime(-3)).toBe("0:00");
    expect(formatTime(61.9)).toBe("1:01");
  });
});
