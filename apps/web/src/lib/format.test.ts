import { describe, expect, it } from "vitest";
import { formatDecimal, isPositiveDecimal } from "./format";

describe("financial decimal display", () => {
  it("keeps integer precision beyond JavaScript's safe integer range", () => {
    expect(formatDecimal("18446744073709551615.1234567890", 10)).toBe(
      "18,446,744,073,709,551,615.123456789",
    );
  });

  it("rounds decimal strings without converting through floating point", () => {
    expect(formatDecimal("0.005", 2)).toBe("0.01");
    expect(formatDecimal("-1.005", 2)).toBe("-1.01");
    expect(formatDecimal("-1.510466374250063e-12", 3)).toBe("0");
    expect(formatDecimal("1.2345e3", 2)).toBe("1,234.5");
  });

  it("labels null metrics as unavailable and checks signed values", () => {
    expect(formatDecimal(null)).toBe("—");
    expect(isPositiveDecimal("0.001")).toBe(true);
    expect(isPositiveDecimal("-0.001")).toBe(false);
    expect(isPositiveDecimal("0")).toBe(false);
  });
});
