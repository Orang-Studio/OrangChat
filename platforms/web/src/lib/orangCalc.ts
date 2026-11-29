export interface OrangCalcResult {
  displayExpr: string;
  result: string;
  start: number;
  end: number;
}

type Token =
  | { type: "num"; value: number; nonDecimal?: boolean }
  | { type: "ident"; value: string }
  | { type: "op"; value: "+" | "-" | "*" | "/" | "%" | "^" | "!" }
  | { type: "lparen" }
  | { type: "rparen" }
  | { type: "comma" }
  | { type: "of" };

const CONSTANTS: Record<string, number> = {
  pi: Math.PI,
  π: Math.PI,
  e: Math.E,
  tau: Math.PI * 2,
};

const FUNCTIONS = new Set([
  "sqrt",
  "cbrt",
  "abs",
  "floor",
  "ceil",
  "round",
  "trunc",
  "sin",
  "cos",
  "tan",
  "asin",
  "acos",
  "atan",
  "log",
  "ln",
  "log2",
  "exp",
  "pow",
  "min",
  "max",
  "gcd",
  "lcm",
  "mod",
]);

const URL_RE = /(?:https?:\/\/|www\.)/i;
const DATE_PATTERNS = [
  /^\d{4}-\d{1,2}-\d{1,2}$/,
  /^\d{1,2}\/\d{1,2}\/\d{2,4}$/,
  /^\d{4}\/\d{1,2}\/\d{1,2}$/,
  /^\d{1,2}\.\d{1,2}\.\d{2,4}$/,
];

function cleanZero(n: number): number {
  return Math.abs(n) < 1e-12 ? 0 : n;
}

function gcdInt(a: number, b: number): number {
  let x = Math.abs(a);
  let y = Math.abs(b);
  while (y !== 0) {
    const t = x % y;
    x = y;
    y = t;
  }
  return x;
}

function factorial(n: number): number {
  if (!Number.isInteger(n) || n < 0 || n > 170) return Number.NaN;
  let out = 1;
  for (let i = 2; i <= n; i += 1) out *= i;
  return out;
}

function callFn(name: string, args: number[]): number {
  switch (name) {
    case "sqrt":
      return args.length === 1 ? Math.sqrt(args[0]!) : Number.NaN;
    case "cbrt":
      return args.length === 1 ? Math.cbrt(args[0]!) : Number.NaN;
    case "abs":
      return args.length === 1 ? Math.abs(args[0]!) : Number.NaN;
    case "floor":
      return args.length === 1 ? Math.floor(args[0]!) : Number.NaN;
    case "ceil":
      return args.length === 1 ? Math.ceil(args[0]!) : Number.NaN;
    case "round":
      return args.length === 1 ? Math.round(args[0]!) : Number.NaN;
    case "trunc":
      return args.length === 1 ? Math.trunc(args[0]!) : Number.NaN;
    case "sin":
      return args.length === 1 ? cleanZero(Math.sin((args[0]! * Math.PI) / 180)) : Number.NaN;
    case "cos":
      return args.length === 1 ? cleanZero(Math.cos((args[0]! * Math.PI) / 180)) : Number.NaN;
    case "tan": {
      if (args.length !== 1) return Number.NaN;
      const rad = (args[0]! * Math.PI) / 180;
      if (Math.abs(Math.cos(rad)) < 1e-12) return Number.NaN;
      return cleanZero(Math.tan(rad));
    }
    case "asin":
      return args.length === 1 ? (Math.asin(args[0]!) * 180) / Math.PI : Number.NaN;
    case "acos":
      return args.length === 1 ? (Math.acos(args[0]!) * 180) / Math.PI : Number.NaN;
    case "atan":
      return args.length === 1 ? (Math.atan(args[0]!) * 180) / Math.PI : Number.NaN;
    case "log":
      return args.length === 1 ? Math.log10(args[0]!) : Number.NaN;
    case "ln":
      return args.length === 1 ? Math.log(args[0]!) : Number.NaN;
    case "log2":
      return args.length === 1 ? Math.log2(args[0]!) : Number.NaN;
    case "exp":
      return args.length === 1 ? Math.exp(args[0]!) : Number.NaN;
    case "pow":
      return args.length === 2 ? Math.pow(args[0]!, args[1]!) : Number.NaN;
    case "min":
      return args.length >= 1 ? Math.min(...args) : Number.NaN;
    case "max":
      return args.length >= 1 ? Math.max(...args) : Number.NaN;
    case "gcd":
      if (args.length !== 2 || !Number.isInteger(args[0]) || !Number.isInteger(args[1])) {
        return Number.NaN;
      }
      return gcdInt(args[0]!, args[1]!);
    case "lcm": {
      if (args.length !== 2 || !Number.isInteger(args[0]) || !Number.isInteger(args[1])) {
        return Number.NaN;
      }
      const [a, b] = args as [number, number];
      return a === 0 || b === 0 ? 0 : Math.abs((a / gcdInt(a, b)) * b);
    }
    case "mod":
      return args.length === 2 && args[1] !== 0 ? args[0]! % args[1]! : Number.NaN;
    default:
      return Number.NaN;
  }
}

function canPrecedeMultiplyX(tok: Token | undefined): boolean {
  if (!tok) return false;
  return (
    tok.type === "num" ||
    tok.type === "rparen" ||
    (tok.type === "op" && (tok.value === "!" || tok.value === "%")) ||
    (tok.type === "ident" && tok.value in CONSTANTS)
  );
}

function tokenize(src: string): { tokens: Token[]; hasNonDecimal: boolean } | null {
  const tokens: Token[] = [];
  let hasNonDecimal = false;
  let i = 0;

  while (i < src.length) {
    const ch = src[i]!;
    if (/\s/.test(ch)) {
      i += 1;
      continue;
    }

    if (ch === "0" && i + 1 < src.length && /[xXbBoO]/.test(src[i + 1]!)) {
      const prefix = src[i + 1]!.toLowerCase();
      const rest = src.slice(i + 2);
      const match =
        prefix === "x"
          ? /^[0-9a-fA-F]+/.exec(rest)
          : prefix === "b"
            ? /^[01]+/.exec(rest)
            : /^[0-7]+/.exec(rest);
      if (!match) return null;
      const radix = prefix === "x" ? 16 : prefix === "b" ? 2 : 8;
      const value = Number.parseInt(match[0], radix);
      if (!Number.isFinite(value)) return null;
      tokens.push({ type: "num", value, nonDecimal: true });
      hasNonDecimal = true;
      i += 2 + match[0].length;
      continue;
    }

    if (/[0-9]/.test(ch) || (ch === "." && i + 1 < src.length && /[0-9]/.test(src[i + 1]!))) {
      const match = /^(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?/.exec(src.slice(i));
      if (!match) return null;
      const value = Number(match[0]);
      if (!Number.isFinite(value)) return null;
      tokens.push({ type: "num", value });
      i += match[0].length;
      continue;
    }

    if ((ch === "x" || ch === "X") && canPrecedeMultiplyX(tokens[tokens.length - 1])) {
      tokens.push({ type: "op", value: "*" });
      i += 1;
      continue;
    }

    if (/[a-zA-Zπ]/.test(ch)) {
      const match = /^[a-zA-Zπ][a-zA-Z0-9π]*/.exec(src.slice(i));
      if (!match) return null;
      const word = match[0].toLowerCase();
      if (word === "of") {
        tokens.push({ type: "of" });
        i += match[0].length;
        continue;
      }
      if (word in CONSTANTS || FUNCTIONS.has(word)) {
        tokens.push({ type: "ident", value: word });
        i += match[0].length;
        continue;
      }
      return null;
    }

    if (ch === "*" && src[i + 1] === "*") {
      tokens.push({ type: "op", value: "^" });
      i += 2;
      continue;
    }
    if (ch === "×") {
      tokens.push({ type: "op", value: "*" });
      i += 1;
      continue;
    }
    if (ch === "÷") {
      tokens.push({ type: "op", value: "/" });
      i += 1;
      continue;
    }
    if (ch === "−" || ch === "–") {
      tokens.push({ type: "op", value: "-" });
      i += 1;
      continue;
    }
    if (ch === "+" || ch === "-" || ch === "*" || ch === "/" || ch === "%" || ch === "^" || ch === "!") {
      tokens.push({ type: "op", value: ch });
      i += 1;
      continue;
    }
    if (ch === "(") {
      tokens.push({ type: "lparen" });
      i += 1;
      continue;
    }
    if (ch === ")") {
      tokens.push({ type: "rparen" });
      i += 1;
      continue;
    }
    if (ch === ",") {
      tokens.push({ type: "comma" });
      i += 1;
      continue;
    }
    return null;
  }

  return tokens.length > 0 ? { tokens, hasNonDecimal } : null;
}

class Parser {
  private pos = 0;
  hasOperation = false;

  constructor(private readonly tokens: Token[]) {}

  private peek(offset = 0): Token | undefined {
    return this.tokens[this.pos + offset];
  }

  private consume(): Token {
    return this.tokens[this.pos++]!;
  }

  private startsPrimary(tok: Token | undefined): boolean {
    if (!tok) return false;
    return tok.type === "num" || tok.type === "ident" || tok.type === "lparen";
  }

  private startsUnary(tok: Token | undefined): boolean {
    if (!tok) return false;
    return this.startsPrimary(tok) || (tok.type === "op" && (tok.value === "+" || tok.value === "-"));
  }

  parse(): number {
    const val = this.parseAddSub();
    if (this.pos !== this.tokens.length) return Number.NaN;
    return val;
  }

  private parseAddSub(): number {
    let left = this.parseMulDiv();
    while (true) {
      const tok = this.peek();
      if (tok?.type === "op" && (tok.value === "+" || tok.value === "-")) {
        this.consume();
        this.hasOperation = true;
        const right = this.parseMulDiv();
        left = tok.value === "+" ? left + right : left - right;
      } else {
        break;
      }
    }
    return left;
  }

  private parseMulDiv(): number {
    let left = this.parseUnary();
    while (true) {
      const tok = this.peek();
      if (tok?.type === "op" && (tok.value === "*" || tok.value === "/")) {
        this.consume();
        this.hasOperation = true;
        const right = this.parseUnary();
        if (tok.value === "/") {
          if (right === 0) return Number.NaN;
          left /= right;
        } else {
          left *= right;
        }
      } else if (tok?.type === "op" && tok.value === "%") {
        const after = this.peek(1);
        if (after?.type === "of") {
          this.consume();
          this.consume();
          this.hasOperation = true;
          const right = this.parseUnary();
          left = (left / 100) * right;
        } else if (this.startsUnary(after)) {
          this.consume();
          this.hasOperation = true;
          const right = this.parseUnary();
          if (right === 0) return Number.NaN;
          left %= right;
        } else {
          break;
        }
      } else if (tok && (tok.type === "lparen" || tok.type === "ident")) {
        this.hasOperation = true;
        left *= this.parseUnary();
      } else {
        break;
      }
    }
    return left;
  }

  private parseUnary(): number {
    const tok = this.peek();
    if (tok?.type === "op" && (tok.value === "+" || tok.value === "-")) {
      this.consume();
      const val = this.parseUnary();
      return tok.value === "-" ? -val : val;
    }
    return this.parsePower();
  }

  private parsePower(): number {
    const base = this.parsePostfix();
    const tok = this.peek();
    if (tok?.type === "op" && tok.value === "^") {
      this.consume();
      this.hasOperation = true;
      const exp = this.parseUnary();
      return Math.pow(base, exp);
    }
    return base;
  }

  private parsePostfix(): number {
    let val = this.parsePrimary();
    while (true) {
      const tok = this.peek();
      if (tok?.type === "op" && tok.value === "!") {
        this.consume();
        this.hasOperation = true;
        val = factorial(val);
      } else if (
        tok?.type === "op" &&
        tok.value === "%" &&
        this.peek(1)?.type !== "of" &&
        !this.startsUnary(this.peek(1))
      ) {
        this.consume();
        val /= 100;
      } else {
        break;
      }
    }
    return val;
  }

  private parsePrimary(): number {
    const tok = this.peek();
    if (!tok) return Number.NaN;

    if (tok.type === "num") {
      this.consume();
      return tok.value;
    }

    if (tok.type === "ident") {
      this.consume();
      if (FUNCTIONS.has(tok.value) && this.peek()?.type === "lparen") {
        this.consume();
        this.hasOperation = true;
        const args: number[] = [];
        if (this.peek()?.type !== "rparen") {
          args.push(this.parseAddSub());
          while (this.peek()?.type === "comma") {
            this.consume();
            args.push(this.parseAddSub());
          }
        }
        if (this.peek()?.type !== "rparen") return Number.NaN;
        this.consume();
        return callFn(tok.value, args);
      }
      if (tok.value in CONSTANTS) {
        return CONSTANTS[tok.value]!;
      }
      return Number.NaN;
    }

    if (tok.type === "lparen") {
      this.consume();
      const inner = this.parseAddSub();
      if (this.peek()?.type !== "rparen") return Number.NaN;
      this.consume();
      return inner;
    }

    return Number.NaN;
  }
}

function formatResult(value: number): string | null {
  if (!Number.isFinite(value)) return null;
  const cleaned = Object.is(value, -0) || Math.abs(value) < 1e-15 ? 0 : value;
  const rounded = Number(cleaned.toPrecision(12));
  if (!Number.isFinite(rounded)) return null;
  return String(rounded);
}

function evaluateSegment(expr: string, hasEquals: boolean): string | null {
  const trimmed = expr.trim();
  if (!trimmed || trimmed.length > 200) return null;
  if (URL_RE.test(trimmed)) return null;
  if (DATE_PATTERNS.some((re) => re.test(trimmed))) return null;

  const tokenized = tokenize(trimmed);
  if (!tokenized) return null;

  const parser = new Parser(tokenized.tokens);
  const value = parser.parse();
  const hasConstantWithEq =
    hasEquals && tokenized.tokens.length === 1 && tokenized.tokens[0]?.type === "ident";
  if (!parser.hasOperation && !tokenized.hasNonDecimal && !hasConstantWithEq) {
    return null;
  }
  return formatResult(value);
}

export function evaluateOrangCalc(input: string): OrangCalcResult | null {
  if (!input || URL_RE.test(input)) return null;
  const leading = input.length - input.trimStart().length;
  const trimmed = input.trim();
  if (!trimmed) return null;

  const hasTrailingEquals = trimmed.endsWith("=");
  const body = hasTrailingEquals ? trimmed.slice(0, -1).trimEnd() : trimmed;
  if (body) {
    const fullResult = evaluateSegment(body, hasTrailingEquals);
    if (fullResult !== null) {
      return {
        displayExpr: body,
        result: fullResult,
        start: leading,
        end: leading + trimmed.length,
      };
    }
  }

  if (hasTrailingEquals && body) {
    const match = /([0-9a-zA-Zπ.+\-*/×÷%^!(),\s]+)$/.exec(body);
    if (match) {
      const rawTail = match[1]!;
      const words = rawTail.trim();
      const parts = words.split(/\s+/);
      for (let i = 0; i < parts.length; i += 1) {
        const candidate = parts.slice(i).join(" ");
        const candidateIdx = body.lastIndexOf(candidate);
        if (candidateIdx < 0) continue;
        const result = evaluateSegment(candidate, true);
        if (result !== null) {
          return {
            displayExpr: candidate,
            result,
            start: leading + candidateIdx,
            end: leading + trimmed.length,
          };
        }
      }
    }
  }

  return null;
}