package io.github.g42l.mathelier.core

/** Distributions; [names] and [usual] are those of the parameters. */
enum class Family(val key: String, private val english: String, val names: List<String>, val usual: List<String>) {
    Normal("normal", word("Normal"), listOf("μ", "σ"), listOf("0", "1")),
    Student("student", "t", listOf("df"), listOf("10")),
    ChiSquare("chi_square", "χ²", listOf("df"), listOf("5")),
    F("f", "F", listOf("df₁", "df₂"), listOf("5", "10")),
    Binomial("binomial", word("Binomial"), listOf("n", "p"), listOf("10", "0.5")),
    Poisson("poisson", word("Poisson"), listOf("λ"), listOf("4")),
    Geometric("geometric", word("Geometric"), listOf("p"), listOf("0.2")),
    Exponential("exponential", word("Exponential"), listOf("λ"), listOf("1"));

    val label get() = tr(english)
}

/** Less, greater or both: the direction of a test, and the place of an area. */
enum class Side(val key: String) { Less("less"), Both("both"), Greater("greater") }

/** An end that is null is infinitely far away. */
data class Area(val from: Double?, val to: Double?)

data class Chance(
    val probability: String,
    val from: String?,
    val to: String?,
    val areas: List<Area>,
    /** Only whole numbers happen. */
    val discrete: Boolean,
    val mean: String?,
    val sd: String?,
    val points: List<Pair<Double, Double>>,
    val low: Double,
    val high: Double,
    val top: Double,
)

enum class Procedure(val key: String, private val english: String) {
    Mean("mean", word("Mean")),
    TwoMeans("two_means", word("Two means")),
    Paired("paired", word("Pairs")),
    Proportion("proportion", word("Proportion")),
    TwoProportions("two_proportions", word("Two proportions")),
    Independence("independence", word("Independence")),
    Goodness("goodness", word("Goodness of fit")),
    Correlation("correlation", word("Correlation"));

    val label get() = tr(english)
}

/** A column of the table, or typed values. */
sealed interface Sample {
    data class Column(val column: Int) : Sample
    data class Known(val n: String, val mean: String, val sd: String) : Sample
}

data class Inference(
    val procedure: Procedure,
    val samples: List<Sample> = emptyList(),
    /** Successes and trials. */
    val counts: List<Pair<String, String>> = emptyList(),
    val columns: List<Int> = emptyList(),
    val supposed: String = "0",
    val sigma: String = "",
    val side: Side = Side.Both,
    /** In percent. */
    val level: String = "95",
)

data class Interval(val about: String, val from: String, val to: String)

data class Findings(
    val p: String,
    val verdict: String,
    val lines: List<Pair<String, String>>,
    val interval: Interval?,
    val warning: String?,
    val chance: Chance,
)
