package io.github.g42l.mathelier.ui

import java.math.BigDecimal
import java.math.RoundingMode
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

/** Axis marks at multiples of 1, 2 or 5 times a power of ten. */
data class Tick(val value: Double, val label: String)

fun ticks(min: Double, max: Double, target: Int): List<Tick> {
    val rough = (max - min) / target.coerceAtLeast(1)
    if (!rough.isFinite() || rough <= 0) return emptyList()
    val power = floor(log10(rough)).toInt()
    val lead = rough / 10.0.pow(power)
    val (digit, exponent) = when {
        lead <= 1.0 -> 1 to power
        lead <= 2.0 -> 2 to power
        lead <= 5.0 -> 5 to power
        else -> 1 to power + 1
    }
    // Decimal arithmetic, so that 3 * 0.1 is labelled 0.3.
    val step = BigDecimal(digit).scaleByPowerOfTen(exponent)
    val first = ceil(min / step.toDouble()).toLong()
    val last = floor(max / step.toDouble()).toLong()
    return (first..last).map {
        val value = step.multiply(BigDecimal(it))
        Tick(value.toDouble(), tickLabel(value))
    }
}

private fun tickLabel(value: BigDecimal): String {
    if (value.signum() == 0) return "0"
    val plain = value.stripTrailingZeros()
    val size = plain.precision() - plain.scale()
    return if (size in -3..6) {
        plain.toPlainString()
    } else {
        val exponent = size - 1
        plain.scaleByPowerOfTen(-exponent).setScale(6, RoundingMode.HALF_UP)
            .stripTrailingZeros().toPlainString() + "e$exponent"
    }
}
