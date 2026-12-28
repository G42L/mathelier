package io.github.g42l.mathelier.cas

/** Entry point of libcas_jni.so. Load it only in the `:cas` process. */
class NativeCas {
    /** Returns a result as JSON; see [Cas]. */
    external fun evaluate(setup: Array<String>, expression: String, limitMillis: Long): String

    companion object {
        init {
            System.loadLibrary("cas_jni")
        }
    }
}
