import type { ReactNode } from "react";
import type { RowStatus } from "./types";

/** The mark for a status. The shape differs as well as the colour, so it reads without colour. */
export function Mark({ status, size = 18 }: { status: RowStatus; size?: number }) {
  const box = { x: 1, y: 1, width: 16, height: 16, stroke: "#111111", strokeWidth: 1.5 };
  return (
    <svg aria-hidden="true" width={size} height={size} viewBox="0 0 18 18" className="shrink-0">
      {status === "clear" && (
        <>
          <rect {...box} fill="#2FBF71" />
          <path d="M4.5 9.5 8 13l5.5-7.5" fill="none" stroke="#111111" strokeWidth="1.8" />
        </>
      )}
      {status === "check" && (
        <>
          <rect {...box} fill="#F6C90E" />
          <path d="M9 4.5v6M9 12.8v.4" stroke="#111111" strokeWidth="2" strokeLinecap="square" />
        </>
      )}
      {status === "alert" && (
        <>
          <rect {...box} fill="#C62828" />
          <path d="M5 5l8 8M13 5l-8 8" stroke="#FFFFFF" strokeWidth="2" strokeLinecap="square" />
        </>
      )}
      {status === "no_data" && (
        <>
          <rect {...box} fill="#FFFFFF" strokeDasharray="3 2" />
          <path d="M5.5 9h7" stroke="#111111" strokeWidth="1.8" strokeLinecap="square" />
        </>
      )}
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
  const look =
    variant === "solid" ? "bg-ink text-paper border-ink" : "bg-paper text-ink border-ink";
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`min-h-11 border-[1.5px] px-4 text-sm font-semibold disabled:opacity-50 ${look}`}
    >
      {children}
    </button>
  );
}

export function TextLink({ children, onClick }: { children: ReactNode; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="inline-flex min-h-11 items-center px-1.5 font-mono text-xs underline underline-offset-2"
    >
      {children}
    </button>
  );
}

export function Kicker({ children }: { children: ReactNode }) {
  return <div className="font-mono text-[11px] tracking-[0.08em] uppercase">{children}</div>;
}

export function Tag({ children }: { children: ReactNode }) {
  return (
    <span className="self-start border-[1.5px] border-ink px-1.5 py-px font-mono text-[11px] font-bold whitespace-nowrap">
      {children}
    </span>
  );
}

/** A page under the checklist: a back link, a titled band, the body, and a footer line. */
export function Page({
  back,
  onBack,
  kicker,
  title,
  lead,
  tint = "",
  footer,
  children,
}: {
  back: string;
  onBack: () => void;
  kicker: string;
  title: string;
  lead?: string;
  tint?: string;
  footer: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex min-h-full flex-col">
      <div className="border-b-[1.5px] border-ink px-5">
        <TextLink onClick={onBack}>{back}</TextLink>
      </div>
      <div className={`flex flex-col gap-1 border-b-[1.5px] border-ink px-5 py-4 ${tint}`}>
        <Kicker>{kicker}</Kicker>
        <h1 className="m-0 text-[22px] leading-tight font-bold">{title}</h1>
        {lead && <p className="m-0 text-sm leading-relaxed text-ink-soft">{lead}</p>}
      </div>
      <div className="flex grow flex-col">{children}</div>
      <Footer>{footer}</Footer>
    </div>
  );
}

export function Footer({ children }: { children: ReactNode }) {
  return (
    <div className="flex justify-between gap-3 border-t-[1.5px] border-ink px-5 py-3 font-mono text-[11px] text-ink-soft">
      {children}
    </div>
  );
}
