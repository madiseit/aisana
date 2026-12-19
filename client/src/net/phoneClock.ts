import type { MediaInfo } from "@aisana/shared";

/**
 * `positionAt` is a PC timestamp, but the phone counts the track on from it with its own clock, so the difference
 * between the two clocks (the skew, PC time minus phone time) has to be taken out. It is measured by ping/pong: the
 * PC puts its time into the answer, which was made about half way through the round trip. The measurement with the
 * shortest round trip is the most exact one; the last `KEEP` are held, so a clock that was set anew is followed.
 * The time of `welcome` is only the first guess: the message is large, and its way to the phone counts as skew.
 */
export class PhoneClock {
  private static readonly KEEP = 6;
  /** A smaller correction is not worth drawing the player again. */
  private static readonly STEP_MS = 20;
  private samples: { skewMs: number; rttMs: number }[] = [];
  skewMs = 0;

  /** A new connection: what was measured before does not count. */
  restart(welcomeNow: number | undefined, receivedAt: number): void {
    this.samples = [];
    this.skewMs = welcomeNow === undefined ? 0 : welcomeNow - receivedAt;
  }

  /** One answer: sent at `t0` and received at `t1` (phone clock), made at `pcNow`. True when the skew changed. */
  measure(t0: number, pcNow: number, t1: number): boolean {
    if (t1 < t0) return false;
    this.samples = [...this.samples, { skewMs: pcNow - (t0 + t1) / 2, rttMs: t1 - t0 }].slice(-PhoneClock.KEEP);
    const best = this.samples.reduce((a, b) => (b.rttMs <= a.rttMs ? b : a));
    if (Math.abs(best.skewMs - this.skewMs) < PhoneClock.STEP_MS) return false;
    this.skewMs = best.skewMs;
    return true;
  }

  /** The media of the PC with its timestamp moved onto the phone clock. */
  onPhone<T extends MediaInfo | null | undefined>(media: T): T {
    return media && this.skewMs !== 0 ? ({ ...media, positionAt: media.positionAt - this.skewMs } as T) : media;
  }
}
