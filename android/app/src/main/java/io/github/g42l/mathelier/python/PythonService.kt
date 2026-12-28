package io.github.g42l.mathelier.python

import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import android.os.Process
import android.os.RemoteException
import java.util.concurrent.Executors

/**
 * Hosts Python in the isolated `:python` process. A script may run for as long
 * as it likes; stopping it means killing this process.
 */
class PythonService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private val python = Executors.newSingleThreadExecutor { task ->
        Thread(null, task, "python", NativePython.STACK_BYTES)
    }
    private val native by lazy { NativePython() }

    private var app: Messenger? = null

    /** The app has not yet dealt with the last batch. */
    private var busy = false
    private var scheduled = false

    private val queue = EventQueue { main.post(::schedule) }

    private val incoming = Messenger(
        object : Handler(Looper.getMainLooper()) {
            override fun handleMessage(msg: Message) {
                when (msg.what) {
                    MSG_RUN -> {
                        // What a script leaves behind isn't always freed. The app
                        // sends the program again, to a fresh process.
                        if (native.usedMemory() > CROWDED_BYTES) Process.killProcess(Process.myPid())
                        app = msg.replyTo
                        confirm()
                        val program = descriptor(msg.data)
                        work {
                            val text = ParcelFileDescriptor.AutoCloseInputStream(program).use { it.reader().readText() }
                            native.run(text, queue)
                        }
                    }
                    MSG_LINE -> {
                        app = msg.replyTo
                        confirm()
                        val line = msg.data.getString(KEY_TEXT).orEmpty()
                        work { native.line(line, queue) }
                    }
                    MSG_ANSWER -> queue.answer(msg.data.getString(KEY_TEXT).orEmpty())
                    MSG_READY -> {
                        busy = false
                        flush()
                    }
                    MSG_STOP -> Process.killProcess(Process.myPid())
                    else -> super.handleMessage(msg)
                }
            }
        },
    )

    override fun onBind(intent: Intent): IBinder = incoming.binder

    private fun confirm() = try {
        app?.send(Message.obtain(null, MSG_RECEIVED))
    } catch (_: RemoteException) {
        // The app is gone.
    }

    private fun work(task: () -> Unit) = python.execute {
        task()
        queue.done()
    }

    private fun schedule() {
        if (scheduled) return
        scheduled = true
        main.postDelayed({
            scheduled = false
            flush()
        }, BATCH_MILLIS)
    }

    private fun flush() {
        if (busy) return
        val batch = queue.take() ?: return
        val message = Message.obtain(null, MSG_EVENTS)
        message.data = Bundle().apply { putString(KEY_TEXT, batch) }
        try {
            app?.send(message)
            busy = true
        } catch (_: RemoteException) {
            // The app is gone, and this process soon will be too.
        }
    }

    private fun descriptor(data: Bundle): ParcelFileDescriptor {
        data.classLoader = ParcelFileDescriptor::class.java.classLoader
        return if (Build.VERSION.SDK_INT >= 33) {
            data.getParcelable(KEY_PROGRAM, ParcelFileDescriptor::class.java)!!
        } else {
            @Suppress("DEPRECATION")
            data.getParcelable(KEY_PROGRAM)!!
        }
    }

    companion object {
        /** Carries a pipe, because programs can be larger than a message. */
        const val MSG_RUN = 1
        const val MSG_LINE = 2
        const val MSG_ANSWER = 3
        const val MSG_STOP = 4

        /** The app can take the next events. */
        const val MSG_READY = 5
        const val MSG_EVENTS = 6

        /** A program or line has arrived, and will run. */
        const val MSG_RECEIVED = 7
        const val KEY_PROGRAM = "program"
        const val KEY_TEXT = "text"
        private const val CROWDED_BYTES = 100_000_000L
        private const val BATCH_MILLIS = 30L
    }
}
