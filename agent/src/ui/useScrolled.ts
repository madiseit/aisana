import { useEffect, useState, type RefObject } from "react";

/** Tracks whether the page or the enclosing `.content` scroller has moved past `threshold` px. */
export function useScrolled(ref: RefObject<HTMLElement | null>, threshold = 4): boolean {
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const el = ref.current;
    const scroller = el?.closest(".content");
    const onScroll = () => {
      const y = Math.max(window.scrollY, scroller ? scroller.scrollTop : 0);
      setScrolled(y > threshold);
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    scroller?.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      scroller?.removeEventListener("scroll", onScroll);
    };
  }, [ref, threshold]);

  return scrolled;
}
