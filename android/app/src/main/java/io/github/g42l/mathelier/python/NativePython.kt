package io.github.g42l.mathelier.python

/** What a running script calls, on its own thread. */
interface PythonHost {
    fun write(text: String, error: Boolean)

    /** Something for the app to act on; see the Rust crate mathelier-python. */
    fun event(json: String)

    /** Waits for a line from the user; null if there won't be one. */
    fun input(): String?
}

/** Entry points of libpython_jni.so. Always call them from the same thread. */
class NativePython {
    /** Runs a program (see [io.github.g42l.mathelier.core.Core.prepareScript]) to its end. */
    external fun run(program: String, host: PythonHost)

    /** Runs a line with the variables that the program left. */
    external fun line(line: String, host: PythonHost)

    /** The memory in use, in bytes. May be called from any thread. */
    external fun usedMemory(): Long

    companion object {
        /** For the thread: a script may recurse deeply. */
        const val STACK_BYTES = 64L * 1024 * 1024

        init {
            System.loadLibrary("python_jni")
        }
    }
}
