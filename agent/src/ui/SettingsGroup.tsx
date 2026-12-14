import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import PhIcon from "./PhIcon";

export interface PageHeaderProps {
  icon?: string;
  title: string;
  subtitle?: string;
  right?: ReactNode;
  className?: string;
  style?: CSSProperties;
}

export function PageHeader({ icon, title, subtitle, right, className, style }: PageHeaderProps) {
  const ref = useRef<HTMLElement>(null);
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const el = ref.current;
    const scroller = el?.closest(".content");
    const onScroll = () => {
      const y = Math.max(window.scrollY, scroller ? scroller.scrollTop : 0);
      setScrolled(y > 4);
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    scroller?.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      scroller?.removeEventListener("scroll", onScroll);
    };
  }, []);

  return (
    <header ref={ref} className={`settings-page-header${scrolled ? " is-scrolled" : ""}${className ? ` ${className}` : ""}`} style={style}>
      <div className="settings-page-header-main">
        {icon && (
          <span className="settings-page-header-icon" aria-hidden="true">
            <PhIcon name={icon} size={24} color="var(--accent)" />
          </span>
        )}
        <div className="settings-page-header-text">
          <h2 className="settings-page-title">{title}</h2>
          {subtitle && <p className="settings-page-subtitle">{subtitle}</p>}
        </div>
      </div>
      {right && <div className="settings-page-header-right">{right}</div>}
    </header>
  );
}

export interface SectionHeaderProps {
  title: string;
  subtitle?: string;
  className?: string;
  style?: CSSProperties;
  id?: string;
}

export function SectionHeader({ title, subtitle, className, style, id }: SectionHeaderProps) {
  return (
    <div id={id} className={`settings-section-header${className ? ` ${className}` : ""}`} style={style}>
      <h3 className="settings-section-title">{title}</h3>
      {subtitle && <p className="settings-section-subtitle">{subtitle}</p>}
    </div>
  );
}

export interface GroupProps {
  children: ReactNode;
  className?: string;
  style?: CSSProperties;
  id?: string;
}

export function Group({ children, className, style, id }: GroupProps) {
  return (
    <section id={id} className={`settings-group-card${className ? ` ${className}` : ""}`} style={style}>
      {children}
    </section>
  );
}

export interface RowProps {
  id?: string;
  icon?: string;
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  htmlFor?: string;
}

export function Row({ id, icon, title, description, children, className, style, htmlFor }: RowProps) {
  const titleNode = htmlFor ? (
    <label htmlFor={htmlFor} className="settings-row-title">
      {title}
    </label>
  ) : (
    <span className="settings-row-title">{title}</span>
  );
  return (
    <div id={id} className={`settings-row${className ? ` ${className}` : ""}`} style={style}>
      <div className="settings-row-info">
        {icon ? (
          <span className="settings-row-title-line">
            <PhIcon name={icon} size={18} color="var(--muted)" />
            {titleNode}
          </span>
        ) : (
          titleNode
        )}
        {description && <div className="settings-row-desc">{description}</div>}
      </div>
      {children && <div className="settings-row-control">{children}</div>}
    </div>
  );
}

export function SettingsEmpty({
  icon = "tray",
  action,
  children,
  className,
}: {
  icon?: string;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`settings-empty${className ? ` ${className}` : ""}`}>
      <div className="settings-empty-icon" aria-hidden="true">
        <PhIcon name={icon} size={40} color="var(--accent)" />
      </div>
      <p className="settings-empty-text">{children}</p>
      {action}
    </div>
  );
}

export default {
  Group,
  Row,
  PageHeader,
  SectionHeader,
  SettingsEmpty,
};
