import { useRef, type ReactNode } from "react";
import { useScrolled } from "./useScrolled";

export interface HubHeaderProps {
  title: string;
  children: ReactNode;
}

/**
 * Shared hub header (DESIGN §14.16): the 22/600 section title scrolls away with content,
 * and only the 48 px tab bar sticks; once the title is gone, a 15/600 title fades in on the left.
 */
export default function HubHeader({ title, children }: HubHeaderProps) {
  const barRef = useRef<HTMLDivElement>(null);
  const scrolled = useScrolled(barRef, 48);

  return (
    <>
      <div className="hub-title-wrap">
        <h1 className="hub-title">{title}</h1>
      </div>
      <div ref={barRef} className={scrolled ? "hub-tabs-bar is-scrolled" : "hub-tabs-bar"}>
        <div className="hub-tabs-inner">
          <span className={scrolled ? "hub-mini-title is-visible" : "hub-mini-title"} aria-hidden={!scrolled}>
            {title}
          </span>
          <div className="hub-bar">{children}</div>
        </div>
      </div>
    </>
  );
}
