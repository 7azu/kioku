const DAY = 86_400;

/** Calendar date of a study day relative to today (0 = today). */
export function dayDate(nextDayAt: number, day: number): Date {
  // The study day ends at `nextDayAt`; noon of that day avoids DST edges.
  const d = new Date((nextDayAt - DAY / 2) * 1000);
  d.setDate(d.getDate() + day);
  return d;
}

const dateFmt = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric" });
const shortFmt = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const monthFmt = new Intl.DateTimeFormat("en-GB", { month: "short" });
const weekdayFmt = new Intl.DateTimeFormat("en-GB", { weekday: "short" });
const numFmt = new Intl.NumberFormat("en-GB");

export const fmtDate = (d: Date) => dateFmt.format(d);
export const fmtShortDate = (d: Date) => shortFmt.format(d);
/** Three letters, so the names over the year stay apart ("Sep", not "Sept"). */
export const fmtMonth = (d: Date) => monthFmt.format(d).slice(0, 3);
/** Two letters: "Mo", "Tu", … They sit in narrow tiles and under thin bars. */
export const fmtWeekday = (d: Date) => weekdayFmt.format(d).slice(0, 2);
export const fmtNum = (n: number) => numFmt.format(n);

export function fmtTimestamp(secs: number | null): string {
  return secs ? dateFmt.format(new Date(secs * 1000)) : "–";
}

/** How long ago a moment (Unix seconds) was: "just now", "5 min ago", "3 h ago", then the date. */
export function fmtSince(secs: number | null, now = Date.now()): string {
  if (!secs) return "never";
  const mins = Math.round((now / 1000 - secs) / 60);
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(secs * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "long" });
}

/** "12 min", "1 h 5 min", "40 s". */
export function fmtDuration(millis: number): string {
  const secs = Math.round(millis / 1000);
  if (secs < 60) return `${secs} s`;
  const mins = Math.round(secs / 60);
  if (mins < 60) return `${mins} min`;
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  return m ? `${h} h ${m} min` : `${h} h`;
}

/** Interval in days as "3 days", "2.1 months", "1.4 years". */
export function fmtInterval(days: number): string {
  if (days < 1) return "< 1 day";
  if (days < 30) return days === 1 ? "1 day" : `${days} days`;
  if (days < 365) return `${(days / 30).toLocaleString("en-GB", { maximumFractionDigits: 1 })} months`;
  return `${(days / 365).toLocaleString("en-GB", { maximumFractionDigits: 1 })} years`;
}

export function fmtBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toLocaleString("en-GB", { maximumFractionDigits: 1 })} MB`;
}

export function percent(part: number, whole: number): number | null {
  return whole > 0 ? (part / whole) * 100 : null;
}

export function fmtPercent(value: number | null, digits = 0): string {
  return value === null ? "–" : `${value.toLocaleString("en-GB", { maximumFractionDigits: digits })} %`;
}

/** The greeting, worded as in the Accretion Atlas plugin. */
export function greeting(name: string): string {
  return name ? `Welcome, ${name}.` : "Welcome.";
}

/** Hours and minutes of the clock, apart, so the colon can be styled. */
export function clockParts(now = new Date()): [string, string] {
  const two = (n: number) => String(n).padStart(2, "0");
  return [two(now.getHours()), two(now.getMinutes())];
}

export function errorText(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}
