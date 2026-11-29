package lt.oranges.orangchat.util

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class OrangCalcTest {
    @Test
    fun `evaluates multiplication glyphs and trailing equals`() {
        val r1 = OrangCalc.evaluate("1×1=")
        assertNotNull(r1)
        assertEquals("1×1", r1?.expression)
        assertEquals("1", r1?.formatted)

        val r2 = OrangCalc.evaluate("1x1=")
        assertEquals("1", r2?.formatted)

        val r3 = OrangCalc.evaluate("6 x 7")
        assertEquals("42", r3?.formatted)
    }

    @Test
    fun `evaluates arithmetic precedence parentheses and power`() {
        assertEquals("14", OrangCalc.evaluate("2 + 3 * 4")?.formatted)
        assertEquals("20", OrangCalc.evaluate("(2 + 3) * 4")?.formatted)
        assertEquals("512", OrangCalc.evaluate("2^3^2")?.formatted)
        assertEquals("1", OrangCalc.evaluate("10 % 3")?.formatted)
        assertEquals("0.3", OrangCalc.evaluate("0.1 + 0.2")?.formatted)
        assertEquals("14", OrangCalc.evaluate("2(3 + 4)")?.formatted)
    }

    @Test
    fun `evaluates functions constants factorial percent-of and hex`() {
        assertEquals("4", OrangCalc.evaluate("sqrt(16)")?.formatted)
        assertEquals("0", OrangCalc.evaluate("sin(0)")?.formatted)
        assertEquals("1", OrangCalc.evaluate("cos(0)")?.formatted)
        assertEquals("0", OrangCalc.evaluate("tan(0)")?.formatted)
        assertEquals("2", OrangCalc.evaluate("log(100)")?.formatted)
        assertEquals("5", OrangCalc.evaluate("abs(-5)")?.formatted)
        assertEquals("120", OrangCalc.evaluate("5!")?.formatted)
        assertEquals("16", OrangCalc.evaluate("20% of 80")?.formatted)
        assertEquals("255", OrangCalc.evaluate("0xff")?.formatted)
        assertEquals("256", OrangCalc.evaluate("0xff + 1")?.formatted)
        assertEquals("6.283185307", OrangCalc.evaluate("2 * pi")?.formatted)
        assertEquals("2.718281828", OrangCalc.evaluate("e=")?.formatted)
    }

    @Test
    fun `evaluates trailing expression in sentence ending with equals`() {
        val res = OrangCalc.evaluate("total is 12*4=")
        assertNotNull(res)
        assertEquals("12*4", res?.expression)
        assertEquals("48", res?.formatted)
    }

    @Test
    fun `ignores bare numbers dates urls and invalid expressions`() {
        assertNull(OrangCalc.evaluate("42"))
        assertNull(OrangCalc.evaluate("-3.14"))
        assertNull(OrangCalc.evaluate("e"))
        assertNull(OrangCalc.evaluate("2026-11-26"))
        assertNull(OrangCalc.evaluate("11/26/2026"))
        assertNull(OrangCalc.evaluate("12:30"))
        assertNull(OrangCalc.evaluate("https://example.com/1+1"))
        assertNull(OrangCalc.evaluate("www.oranges.lt/2*2"))
        assertNull(OrangCalc.evaluate("1 / 0"))
        assertNull(OrangCalc.evaluate("sqrt(-1)"))
        assertNull(OrangCalc.evaluate("hello world"))
    }
}