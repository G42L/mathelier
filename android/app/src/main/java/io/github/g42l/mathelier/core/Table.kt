package io.github.g42l.mathelier.core

/** A cell, counted from 0. */
data class At(val column: Int, val row: Int) {
    val name get() = "${'A' + column}${row + 1}"
}

enum class CellKind { Empty, Number, Text, Error }

data class Cell(val typed: String, val shown: String, val kind: CellKind)

data class Column(
    val letter: String,
    val name: String,
    val formula: String,
    /** How many cells hold a number. */
    val numbers: Int,
    val cells: List<Cell>,
) {
    val title get() = name.ifEmpty { letter }
}

const val MAX_COLUMNS = 26
const val MAX_ROWS = 500

data class BoxPlot(
    val low: Double,
    val q1: Double,
    val median: Double,
    val q3: Double,
    val high: Double,
    val outliers: List<Double>,
)

data class Histogram(val start: Double, val width: Double, val counts: List<Int>)

data class Statistics(val lines: List<Pair<String, String>>, val box: BoxPlot, val histogram: Histogram)

enum class Model(val key: String, val label: String) {
    Linear("linear", "Linear"),
    Quadratic("quadratic", "Quadratic"),
    Cubic("cubic", "Cubic"),
    Exponential("exponential", "Exponential"),
    Logarithmic("logarithmic", "Logarithmic"),
    Power("power", "Power"),
}

data class Comparison(
    val points: List<Pair<Double, Double>>,
    val expr: String?,
    val r2: String?,
    val r: String?,
    val error: String?,
)
