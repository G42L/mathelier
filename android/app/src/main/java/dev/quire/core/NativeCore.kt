package dev.quire.core

/** Entry points of libcore_jni.so. Use [Core] instead. */
internal class NativeCore {
    external fun create(): Long
    external fun destroy(handle: Long)
    external fun call(handle: Long, request: String): String
    external fun curve(handle: Long, plot: Long, width: Int, height: Int): FloatArray?

    companion object {
        init {
            System.loadLibrary("core_jni")
        }
    }
}
