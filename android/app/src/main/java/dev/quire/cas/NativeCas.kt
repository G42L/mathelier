package dev.quire.cas

/** Entry point of libcas_jni.so. Load it only in the `:cas` process. */
class NativeCas {
    /** Returns JSON; [CasReply.parse] describes the format. */
    external fun evaluate(expression: String, limitMillis: Long): String

    companion object {
        init {
            System.loadLibrary("cas_jni")
        }
    }
}
