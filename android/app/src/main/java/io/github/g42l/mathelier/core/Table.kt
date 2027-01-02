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

data class Histogram(val start: Double, val width: Double, val counts: List<Long>)

data class Statistics(val lines: List<Pair<String, String>>, val box: BoxPlot, val histogram: Histogram)

/** One of several columns on the same scale. */
data class ColumnBox(
    val column: Int,
    val n: String,
    val mean: String,
    val median: String,
    val sd: String?,
    val min: Double,
    val max: Double,
    val box: BoxPlot,
    /** Numbers and how dense the values are there, from 0 to 1; only with enough values. */
    val violin: List<Pair<Double, Double>>?,
)

enum class Model(val key: String, private val english: String) {
    Linear("linear", word("Linear")),
    Quadratic("quadratic", word("Quadratic")),
    Cubic("cubic", word("Cubic")),
    Exponential("exponential", word("Exponential")),
    Logarithmic("logarithmic", word("Logarithmic")),
    Power("power", word("Power")),
    Sine("sine", word("Sine")),
    Logistic("logistic", word("Logistic"));

    val label get() = tr(english)
}

data class Comparison(
    val points: List<Pair<Double, Double>>,
    /** How far each point lies above the curve. */
    val residuals: List<Pair<Double, Double>>,
    val expr: String?,
    /** The same with fewer digits, for reading. */
    val short: String?,
    val r2: String?,
    val r: String?,
    val error: String?,
)

/** What a fitted curve says about a number; [beyond] the data it is a guess. */
data class Prediction(val values: List<String>, val beyond: Boolean)
