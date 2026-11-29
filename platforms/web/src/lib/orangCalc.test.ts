import { describe, expect, it } from "vitest";
import { evaluateOrangCalc } from "./orangCalc";

describe("evaluateOrangCalc", () => {
  it("evaluates core arithmetic and trailing equals", () => {
    expect(evaluateOrangCalc("1×1=")).toMatchObject({ displayExpr: "1×1", result: "1" });
    expect(evaluateOrangCalc("1x1=")).toMatchObject({ displayExpr: "1x1", result: "1" });
    expect(evaluateOrangCalc("2+2")).toMatchObject({ displayExpr: "2+2", result: "4" });
    expect(evaluateOrangCalc("(12+8)/4")).toMatchObject({ displayExpr: "(12+8)/4", result: "5" });
    expect(evaluateOrangCalc("2^10")).toMatchObject({ displayExpr: "2^10", result: "1024" });
    expect(evaluateOrangCalc("2^3^2")).toMatchObject({ displayExpr: "2^3^2", result: "512" });
  });

  it("evaluates percentages, functions, factorials, hex, and constants", () => {
    expect(evaluateOrangCalc("25% of 80")).toMatchObject({ displayExpr: "25% of 80", result: "20" });
    expect(evaluateOrangCalc("sqrt(144)")).toMatchObject({ displayExpr: "sqrt(144)", result: "12" });
    expect(evaluateOrangCalc("sin(30)")).toMatchObject({ displayExpr: "sin(30)", result: "0.5" });
    expect(evaluateOrangCalc("cos(0)")).toMatchObject({ displayExpr: "cos(0)", result: "1" });
    expect(evaluateOrangCalc("log(100)")).toMatchObject({ displayExpr: "log(100)", result: "2" });
    expect(evaluateOrangCalc("abs(-5)")).toMatchObject({ displayExpr: "abs(-5)", result: "5" });
    expect(evaluateOrangCalc("10!")).toMatchObject({ displayExpr: "10!", result: "3628800" });
    expect(evaluateOrangCalc("gcd(48, 18)")).toMatchObject({ displayExpr: "gcd(48, 18)", result: "6" });
    expect(evaluateOrangCalc("0xff")).toMatchObject({ displayExpr: "0xff", result: "255" });
    expect(evaluateOrangCalc("pi*2")?.result).toBe("6.28318530718");
    expect(evaluateOrangCalc("0.1 + 0.2")?.result).toBe("0.3");
  });

  it("supports inline trailing equals expressions", () => {
    const res = evaluateOrangCalc("total is 25% of 80=");
    expect(res).toMatchObject({ displayExpr: "25% of 80", result: "20" });
    expect("total is 25% of 80=".slice(res!.start, res!.end)).toBe("25% of 80=");
  });

  it("ignores plain numbers, dates, URLs, prose, and invalid math", () => {
    expect(evaluateOrangCalc("42")).toBeNull();
    expect(evaluateOrangCalc("-5")).toBeNull();
    expect(evaluateOrangCalc("3.14")).toBeNull();
    expect(evaluateOrangCalc("50%")).toBeNull();
    expect(evaluateOrangCalc("2026-11-26")).toBeNull();
    expect(evaluateOrangCalc("11/26/2026")).toBeNull();
    expect(evaluateOrangCalc("https://example.com/1+1")).toBeNull();
    expect(evaluateOrangCalc("hello world")).toBeNull();
    expect(evaluateOrangCalc("I have 2 cats and 3 dogs")).toBeNull();
    expect(evaluateOrangCalc("e")).toBeNull();
    expect(evaluateOrangCalc("1/0")).toBeNull();
    expect(evaluateOrangCalc("sqrt(-1)")).toBeNull();
    expect(evaluateOrangCalc("(-1)!")).toBeNull();
    expect(evaluateOrangCalc("(1+2")).toBeNull();
  });
});