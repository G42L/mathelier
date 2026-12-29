package io.github.g42l.mathelier.core

/** How to solve an equation. Every line has passed a check by the CAS. */
data class Worked(
    val equation: String,
    val steps: List<Step>,
    val conclusion: String,
    /** Exact, and as a decimal number if that says more. */
    val answers: List<Pair<String, String?>>,
)

/** What is done, and the formulas it leads to. */
data class Step(val text: String, val lines: List<String>)
