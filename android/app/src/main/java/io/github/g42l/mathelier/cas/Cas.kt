package io.github.g42l.mathelier.cas

/**
 * A computer algebra system.
 *
 * Results are JSON in the format of the Rust crate cas-core, either
 * `{"Ok":{"exact":...,"approx":...}}` or `{"Err":{"kind":...,"message":...}}`.
 * The app passes them on to the document without looking inside.
 */
interface Cas {
    /** Evaluates [expression] after the definitions in [setup]. Keeps no state. */
    suspend fun evaluate(setup: List<String>, expression: String): String

    /** Aborts the running calculation, if any. */
    fun stop()

    fun close()
}
