package io.github.g42l.mathelier.core

import java.nio.ByteBuffer

/** Entry points of libcore_jni.so. Use [Core] instead. */
internal class NativeCore {
    external fun create(): Long
    external fun destroy(handle: Long)
    external fun call(handle: Long, request: String): String
    external fun curve(handle: Long, plot: Long, width: Int, height: Int): FloatArray?

    /** Draws into [buffer], which must be direct; returns labels as JSON. */
    external fun surfaces(
        handle: Long,
        colors: IntArray,
        width: Int,
        height: Int,
        smooth: Int,
        density: Float,
        buffer: ByteBuffer,
    ): String?

    companion object {
        init {
            System.loadLibrary("core_jni")
        }
    }
}
