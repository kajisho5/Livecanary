import type { ReactNode } from "react";
import { statusLabel } from "./i18n";
import type { Lang, RowStatus } from "./types";

/** The Livecanary mark, drawn in the text colour. Inside the window it is never coloured. */
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg aria-hidden="true" width={size} height={size} viewBox="0 0 256 256" fill="currentColor" className="shrink-0">
      <path
        fillRule="evenodd"
        d="M20 132a92 92 0 1 0 184 0a92 92 0 1 0-184 0ZM130 104a18 18 0 1 0 36 0a18 18 0 1 0-36 0Z"
      />
      <path d="M188 98 250 132 188 166Z" />
    </svg>
  );
}

/** The mark for a status. Shape first, colour second, so it reads without colour. */
export function Glyph({ status, lang, size = 26 }: { status: RowStatus; lang: Lang; size?: number }) {
  return (
    <svg role="img" aria-label={statusLabel[status][lang]} width={size} height={size} viewBox="0 0 26 26" className="block shrink-0">
      {status === "clear" && (
        <>
          <circle cx="13" cy="13" r="12" className="fill-panel stroke-ink" strokeWidth="2" />
          <path d="M8 13.4 11.6 17 18.4 9.6" fill="none" className="stroke-ink" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
        </>
      )}
      {status === "check" && (
        <>
          <circle cx="13" cy="13" r="12" className="fill-amber" />
          <path d="M13 7.2v7M13 17.6v.4" className="stroke-on-amber" strokeWidth="2.4" strokeLinecap="round" />
        </>
      )}
      {status === "alert" && (
        <>
          <circle cx="13" cy="13" r="12" className="fill-red" />
          <path d="M9 9l8 8M17 9l-8 8" className="stroke-on-red" strokeWidth="2.2" strokeLinecap="round" />
        </>
      )}
      {status === "no_data" && <circle cx="13" cy="13" r="11" className="fill-panel stroke-faint" strokeWidth="2" strokeDasharray="3 4" />}
    </svg>
  );
}

export function Button({
  children,
  onClick,
  variant = "solid",
  disabled,
}: {
  children: ReactNode;
  onClick: () => void;
  variant?: "solid" | "outline";
  disabled?: boolean;
}) {
  const look = variant === "solid" ? "bg-ink text-panel border-ink" : "bg-transparent text-ink border-faint";
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`min-h-11 rounded-full border-[1.5px] px-[18px] text-sm font-semibold whitespace-nowrap disabled:opacity-50 ${look}`}
    >
      {children}
    </button>
  );
}

export function TextLink({ children, onClick }: { children: ReactNode; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="inline-flex min-h-11 items-center text-left text-sm text-ink underline underline-offset-2">
      {children}
    </button>
  );
}

/** A small rounded label. `tone` fills it; without a tone it is only an outline. */
export function Chip({ children, tone }: { children: ReactNode; tone?: "amber" | "red" }) {
  const look =
    tone === "amber"
      ? "bg-amber text-on-amber font-semibold"
      : tone === "red"
        ? "bg-red text-on-red font-semibold"
        : "text-ink shadow-[inset_0_0_0_1px_var(--color-edge)]";
  // Cut short when too long: the whole text is in the tooltip.
  return (
    <span title={typeof children === "string" ? children : undefined} className={`max-w-full truncate rounded-full px-2.5 py-[5px] text-[13px] ${look}`}>
      {children}
    </span>
  );
}

/** The big line at the top of a screen: what is going on, in one sentence. */
export function Hero({ children, sub, tone = "ink", small }: { children: ReactNode; sub?: ReactNode; tone?: "ink" | "red"; small?: boolean }) {
  return (
    <div className="flex flex-col gap-1.5">
      <h1 className={`m-0 leading-[1.15] font-semibold tracking-[-0.02em] ${small ? "text-[26px]" : "text-[28px]"} ${tone === "red" ? "text-red" : "text-ink"}`}>
        {children}
      </h1>
      {sub && <p className="m-0 text-sm leading-normal text-mute">{sub}</p>}
    </div>
  );
}

/** The top strip: the mark, the name, and one thing on the right. */
export function TopBar({ right }: { right?: ReactNode }) {
  return (
    <header className="flex h-16 shrink-0 items-center justify-between gap-4 px-5">
      <div className="flex items-center gap-3">
        <Logo />
        <div className="text-base font-semibold tracking-[-0.01em]">Livecanary</div>
      </div>
      {right}
    </header>
  );
}

/**
 * One stop on the line. The line runs from the first stop to the last, behind the marks.
 * `quiet` draws the line faint, for a stop that has not been read.
 */
export function Station({
  status,
  lang,
  title,
  sub,
  first,
  last,
  children,
}: {
  status: RowStatus;
  lang: Lang;
  title: ReactNode;
  sub?: ReactNode;
  first?: boolean;
  last?: boolean;
  children?: ReactNode;
}) {
  const quiet = status === "no_data";
  const span = first && last ? "hidden" : first ? "top-[13px] bottom-0" : last ? "top-0 h-[13px]" : "top-0 bottom-0";
  return (
    <div className="flex gap-3.5">
      <div className="relative w-[26px] shrink-0">
        <div aria-hidden="true" className={`absolute left-3 w-0.5 ${span} ${quiet ? "bg-faint" : "bg-ink"}`} />
        <div className="absolute top-0 left-0">
          <Glyph status={status} lang={lang} />
        </div>
      </div>
      <div className={`flex min-w-0 grow flex-col gap-2.5 ${last ? "" : "pb-[22px]"}`}>
        <div className="flex min-h-[26px] flex-col justify-center gap-0.5">
          <div className={`text-[17px] leading-snug font-semibold tracking-[-0.005em] ${quiet ? "text-mute" : "text-ink"}`}>{title}</div>
          {sub && <div className="text-sm leading-snug text-mute">{sub}</div>}
        </div>
        {children}
      </div>
    </div>
  );
}

/** A screen under the checklist: a Back button, one sentence at the top, the body, a footer line. */
export function Page({
  back,
  onBack,
  title,
  lead,
  footer,
  children,
}: {
  back: string;
  onBack: () => void;
  title: string;
  lead?: ReactNode;
  footer: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex min-h-full flex-col">
      <TopBar
        right={
          <Button variant="outline" onClick={onBack}>
            {back}
          </Button>
        }
      />
      <div className="flex grow flex-col gap-[18px] px-5 pt-3 pb-4">
        <Hero small sub={lead}>
          {title}
        </Hero>
        {children}
      </div>
      <Footer>{footer}</Footer>
    </div>
  );
}

export function Footer({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap justify-between gap-x-3 gap-y-1 px-5 pb-4 text-[13px] text-mute">{children}</div>;
}

/** A plain heading inside a screen. Sentence case, no box. */
export function Heading({ children }: { children: ReactNode }) {
  return <h2 className="m-0 border-t border-edge pt-4 text-sm font-semibold text-mute">{children}</h2>;
}
