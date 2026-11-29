import { describe, expect, it } from "vitest";
import { formatDateTime, formatMoneyMinor } from "./format";

describe("formatMoneyMinor", () => {
  it("formats PKR minor units cleanly without floating point drift", () => {
    expect(formatMoneyMinor(125050)).toBe("Rs. 1,250.50");
    expect(formatMoneyMinor(0)).toBe("Rs. 0.00");
    expect(formatMoneyMinor(-505)).toBe("-Rs. 5.05");
  });
});

describe("formatDateTime", () => {
  it("formats UTC ISO timestamps in Asia/Karachi (+05:00)", () => {
    const formatted = formatDateTime("2026-11-29T10:00:00.000Z", "Asia/Karachi");
    expect(formatted).toContain("3:00");
  });
});
