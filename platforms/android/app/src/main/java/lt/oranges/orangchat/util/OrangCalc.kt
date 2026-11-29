package lt.oranges.orangchat.util

import java.math.BigDecimal
import java.math.MathContext
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.round
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

data class OrangCalcResult(
    val expression: String,
    val formatted: String,
    val value: Double,
    val startIndex: Int,
    val endIndex: Int,
)

object OrangCalc {
    private const val MAX_INPUT_LENGTH = 256
    private const val MAX_DEPTH = 64
    private const val MAX_FACTORIAL = 170

    private val URL_RE = Regex("(?:https?://|www\\.|\\b[a-z0-9-]+\\.(?:com|net|org|lt|io|gg|app|dev|co|me)/)", RegexOption.IGNORE_CASE)
    private val DATE_RE = Regex(
        "^(?:\\d{4}[-/.]\\d{1,2}[-/.]\\d{1,2}|\\d{1,2}[-/.]\\d{1,2}[-/.]\\d{2,4}|\\d{1,2}:\\d{2}(?::\\d{2})?)$",
    )
    private val PHONE_RE = Regex("^\\+?\\d{1,3}[-\\s]\\d{2,4}[-\\s]\\d{3,4}$")
    private val PERCENT_OF_RE = Regex(
        "(\\d+(?:\\.\\d+)?)\\s*%\\s+of\\s+([+-]?\\d+(?:\\.\\d+)?)",
        RegexOption.IGNORE_CASE,
    )
    private val X_MUL_RE = Regex("(?<=[0-9a-fA-F)!π])\\s*[xX]\\s*(?=[0-9(π]|0[xX]|sqrt|sin|cos|tan|log|ln|abs|pi\\b|e\\b)")

    fun evaluate(input: String): OrangCalcResult? {
        if (input.isBlank() || input.length > MAX_INPUT_LENGTH) return null
        if (URL_RE.containsMatchIn(input)) return null
        val trimmedEnd = input.trimEnd()
        val hasEquals = trimmedEnd.endsWith("=")
        if (hasEquals) {
            val beforeEq = trimmedEnd.dropLast(1).trimEnd()
            if (beforeEq.isEmpty()) return null
            evaluateSlice(input, beforeEq, trimmedEnd.length, explicitEquals = true)?.let { return it }
            val tailStart = findExpressionStart(beforeEq)
            if (tailStart > 0 && tailStart < beforeEq.length) {
                val slice = beforeEq.substring(tailStart).trimStart()
                val actualStart = beforeEq.length - slice.length
                evaluateSlice(input, slice, trimmedEnd.length, explicitEquals = true, startOffset = actualStart)
                    ?.let { return it }
            }
            return null
        }
        val trimmed = input.trim()
        val startOffset = input.indexOf(trimmed)
        return evaluateSlice(input, trimmed, startOffset + trimmed.length, explicitEquals = false, startOffset = startOffset)
    }

    private fun findExpressionStart(text: String): Int {
        var i = text.length - 1
        while (i >= 0) {
            val ch = text[i]
            val ok = ch.isDigit() || ch.isWhitespace() || ch in "+-*/×÷·^%().,!π" ||
                ch == 'x' || ch == 'X' || ch.isLetter()
            if (!ok) return i + 1
            if (ch == ' ' && i > 0) {
                val prev = text.substring(0, i).trimEnd()
                val word = prev.takeLastWhile { it.isLetter() }.lowercase()
                val prevChar = prev.lastOrNull()
                if (prevChar != null && prevChar.isLetter() && word !in KEYWORDS) {
                    return i + 1
                }
            }
            i--
        }
        return 0
    }

    private val KEYWORDS = setOf("of", "sqrt", "sin", "cos", "tan", "log", "ln", "abs", "floor", "ceil", "round", "pi", "e", "x")

    private fun evaluateSlice(
        fullInput: String,
        rawExpr: String,
        endIndex: Int,
        explicitEquals: Boolean,
        startOffset: Int = fullInput.indexOf(rawExpr).coerceAtLeast(0),
    ): OrangCalcResult? {
        val expr = rawExpr.trim()
        if (expr.isEmpty() || DATE_RE.matches(expr) || PHONE_RE.matches(expr)) return null
        val normalized = normalize(expr)
        val parser = Parser(normalized)
        val value = runCatching { parser.parse() }.getOrNull() ?: return null
        if (!value.isFinite()) return null
        if (!explicitEquals && !parser.hasMeaningfulOp) return null
        val formatted = formatNumber(value) ?: return null
        return OrangCalcResult(
            expression = expr,
            formatted = formatted,
            value = value,
            startIndex = startOffset,
            endIndex = endIndex,
        )
    }

    private fun normalize(expr: String): String {
        var out = expr
            .replace('×', '*')
            .replace('÷', '/')
            .replace('·', '*')
            .replace('−', '-')
        out = PERCENT_OF_RE.replace(out) { m ->
            "((${m.groupValues[1]}/100)*${m.groupValues[2]})"
        }
        out = X_MUL_RE.replace(out, "*")
        return out
    }

    fun formatNumber(value: Double): String? {
        if (!value.isFinite()) return null
        val cleaned = if (abs(value) < 1e-12) 0.0 else value
        val roundedInt = round(cleaned)
        if (abs(cleaned - roundedInt) < 1e-9 && abs(roundedInt) < 1e15) {
            return roundedInt.toLong().toString()
        }
        val bd = BigDecimal(cleaned, MathContext(10)).stripTrailingZeros()
        return bd.toPlainString()
    }

    private class Parser(private val src: String) {
        private var pos = 0
        private var depth = 0
        var hasMeaningfulOp = false
            private set

        fun parse(): Double {
            val result = parseAddSub()
            skipWs()
            if (pos != src.length) error("trailing")
            return result
        }

        private fun skipWs() {
            while (pos < src.length && src[pos].isWhitespace()) pos++
        }

        private fun peek(): Char? {
            skipWs()
            return if (pos < src.length) src[pos] else null
        }

        private fun parseAddSub(): Double {
            var left = parseMulDiv()
            while (true) {
                when (peek()) {
                    '+' -> {
                        pos++
                        hasMeaningfulOp = true
                        left += parseMulDiv()
                    }
                    '-' -> {
                        pos++
                        hasMeaningfulOp = true
                        left -= parseMulDiv()
                    }
                    else -> return left
                }
            }
        }

        private fun parseMulDiv(): Double {
            var left = parseUnary()
            while (true) {
                val ch = peek()
                when {
                    ch == '*' -> {
                        pos++
                        hasMeaningfulOp = true
                        left *= parseUnary()
                    }
                    ch == '/' -> {
                        pos++
                        hasMeaningfulOp = true
                        val right = parseUnary()
                        if (right == 0.0) error("div0")
                        left /= right
                    }
                    ch == '%' -> {
                        pos++
                        hasMeaningfulOp = true
                        val right = parseUnary()
                        if (right == 0.0) error("mod0")
                        left %= right
                    }
                    ch == '(' || ch == 'π' || (ch != null && ch.isLetter()) -> {
                        hasMeaningfulOp = true
                        left *= parseUnary()
                    }
                    else -> return left
                }
            }
        }

        private fun parseUnary(): Double {
            return when (peek()) {
                '+' -> {
                    pos++
                    parseUnary()
                }
                '-' -> {
                    pos++
                    -parseUnary()
                }
                else -> parsePower()
            }
        }

        private fun parsePower(): Double {
            val base = parsePostfix()
            if (peek() == '^') {
                pos++
                hasMeaningfulOp = true
                val exp = parseUnary()
                return base.pow(exp)
            }
            return base
        }

        private fun parsePostfix(): Double {
            var value = parsePrimary()
            while (peek() == '!') {
                pos++
                hasMeaningfulOp = true
                value = factorial(value)
            }
            return value
        }

        private fun parsePrimary(): Double {
            if (++depth > MAX_DEPTH) error("depth")
            try {
                skipWs()
                if (pos >= src.length) error("eof")
                val ch = src[pos]
                if (ch == '(') {
                    pos++
                    val inner = parseAddSub()
                    if (peek() != ')') error("paren")
                    pos++
                    return inner
                }
                if (ch == 'π') {
                    pos++
                    return Math.PI
                }
                if (ch == '0' && pos + 1 < src.length && (src[pos + 1] == 'x' || src[pos + 1] == 'X')) {
                    pos += 2
                    val start = pos
                    while (pos < src.length && src[pos].isHexDigit()) pos++
                    if (pos == start) error("hex")
                    hasMeaningfulOp = true
                    return src.substring(start, pos).toLong(16).toDouble()
                }
                if (ch.isDigit() || ch == '.') {
                    val start = pos
                    var dots = 0
                    while (pos < src.length && (src[pos].isDigit() || src[pos] == '.')) {
                        if (src[pos] == '.') dots++
                        if (dots > 1) error("dots")
                        pos++
                    }
                    val token = src.substring(start, pos)
                    if (token == ".") error("dot")
                    return token.toDouble()
                }
                if (ch.isLetter()) {
                    val start = pos
                    while (pos < src.length && src[pos].isLetter()) pos++
                    val ident = src.substring(start, pos).lowercase()
                    return when (ident) {
                        "pi" -> Math.PI
                        "e" -> Math.E
                        "sqrt", "sin", "cos", "tan", "log", "ln", "abs", "floor", "ceil", "round" -> {
                            hasMeaningfulOp = true
                            val arg = if (peek() == '(') {
                                pos++
                                val v = parseAddSub()
                                if (peek() != ')') error("paren")
                                pos++
                                v
                            } else {
                                parseUnary()
                            }
                            applyFunction(ident, arg)
                        }
                        else -> error("ident")
                    }
                }
                error("unexpected")
            } finally {
                depth--
            }
        }

        private fun applyFunction(name: String, arg: Double): Double = when (name) {
            "sqrt" -> {
                if (arg < 0.0) error("sqrt")
                sqrt(arg)
            }
            "sin" -> sin(arg)
            "cos" -> cos(arg)
            "tan" -> tan(arg)
            "log" -> {
                if (arg <= 0.0) error("log")
                log10(arg)
            }
            "ln" -> {
                if (arg <= 0.0) error("ln")
                ln(arg)
            }
            "abs" -> abs(arg)
            "floor" -> floor(arg)
            "ceil" -> ceil(arg)
            "round" -> round(arg)
            else -> error("fn")
        }

        private fun factorial(v: Double): Double {
            if (v < 0.0 || v > MAX_FACTORIAL || v != floor(v)) error("fact")
            var acc = 1.0
            for (i in 2..v.toInt()) acc *= i
            return acc
        }

        private fun Char.isHexDigit(): Boolean =
            this in '0'..'9' || this in 'a'..'f' || this in 'A'..'F'
    }
}