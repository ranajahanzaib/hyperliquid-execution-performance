function expandScientific(value: string): string {
  const sci = value.match(/^(-?)(\d+)(?:\.(\d+))?[eE]([+-]?\d+)$/);
  if (!sci) return value;
  const [, sign, whole, frac = "", expStr] = sci;
  const exp = Number.parseInt(expStr, 10);
  if (!Number.isFinite(exp)) return value;
  const digits = whole + frac;
  const pointPos = whole.length + exp;
  if (pointPos <= 0) {
    return `${sign}0.${"0".repeat(-pointPos)}${digits}`;
  }
  if (pointPos >= digits.length) {
    return `${sign}${digits}${"0".repeat(pointPos - digits.length)}`;
  }
  return `${sign}${digits.slice(0, pointPos)}.${digits.slice(pointPos)}`;
}

export function formatDecimal(
  value: string | number | null | undefined,
  digits = 2,
): string {
  if (value == null) return "—";
  if (typeof value === "number")
    return value.toLocaleString(undefined, { maximumFractionDigits: digits });
  const normalized = expandScientific(value.trim());
  const match = normalized.match(/^(-?)(\d+)(?:\.(\d+))?$/);
  if (!match) return value;
  const [, sign, whole, rawFraction = ""] = match;
  const kept = rawFraction.slice(0, digits).padEnd(digits, "0");
  const round = rawFraction.length > digits && rawFraction[digits] >= "5";
  const scale = BigInt(10) ** BigInt(digits);
  const base =
    BigInt(whole) * scale +
    BigInt(kept || "0") +
    (round ? BigInt(1) : BigInt(0));
  if (base === BigInt(0)) return "0";
  const roundedWhole = base / scale;
  const fraction = digits
    ? (base % scale).toString().padStart(digits, "0").replace(/0+$/, "")
    : "";
  return `${sign}${roundedWhole.toLocaleString()}${fraction ? `.${fraction}` : ""}`;
}

export function isPositiveDecimal(value: string | null): boolean {
  return !!value && !value.startsWith("-") && /[1-9]/.test(value);
}
