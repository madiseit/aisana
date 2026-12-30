import { useState, type CSSProperties, type ReactNode } from "react";
import PhIcon from "./PhIcon";

export interface DisclosureProps {
  id?: string;
  title: ReactNode;
  subtitle?: ReactNode;
  children: ReactNode;
  defaultOpen?: boolean;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  className?: string;
  style?: CSSProperties;
}

/** Custom disclosure row replacing native <details> (DESIGN.md §4.15, §14.19).
 *  Body stays mounted with `hidden` so searchRegistry anchors stay findable and auto-expand. */
export default function Disclosure({
  id,
  title,
  subtitle,
  children,
  defaultOpen = false,
  open: controlledOpen,
  onOpenChange,
  className,
  style,
}: DisclosureProps) {
  const [innerOpen, setInnerOpen] = useState(defaultOpen);
  const isOpen = controlledOpen !== undefined ? controlledOpen : innerOpen;
  const toggle = () => {
    const next = !isOpen;
    if (controlledOpen === undefined) setInnerOpen(next);
    onOpenChange?.(next);
  };
  return (
    <div id={id} className={`disclosure${isOpen ? " open" : ""}${className ? ` ${className}` : ""}`} style={style}>
      <button
        type="button"
        className="disclosure-trigger"
        aria-expanded={isOpen}
        onClick={toggle}
      >
        <PhIcon name="caret-right" size={16} className={`disclosure-caret${isOpen ? " open" : ""}`} />
        <span className="disclosure-title">{title}</span>
        {subtitle && <span className="disclosure-subtitle muted">{subtitle}</span>}
      </button>
      <div className="disclosure-body" hidden={!isOpen}>
        {children}
      </div>
    </div>
  );
}
