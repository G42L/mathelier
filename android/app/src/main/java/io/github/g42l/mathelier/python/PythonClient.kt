package io.github.g42l.mathelier.python

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import android.os.RemoteException
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import java.io.IOException
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

/** Runs one script at a time. Use it from the main thread only. */
interface ScriptRunner {
    /** Gets the events of [EventQueue], and `lost` (`text`) if Python died. */
    var listener: (List<JSONObject>) -> Unit

    fun run(program: String)
    fun line(line: String)

    /** Answers a script that waits for input. */
    fun answer(line: String)
    fun stop()
    fun close()
}

fun events(json: String): List<JSONObject> = JSONArray(json).let { a -> List(a.length(), a::getJSONObject) }

/** App-side handle to [PythonService]. */
class PythonClient(context: Context) : ScriptRunner {
    private val context = context.applicationContext
    override var listener: (List<JSONObject>) -> Unit = {}

    private var connection: ServiceConnection? = null
    private var service: Messenger? = null
    private var waiting: Message? = null
    private val main = Handler(Looper.getMainLooper())

    /**
     * Sends the script once more, until it has arrived. The app can notice the
     * end of a process before Android does, and is then connected to the dead
     * one when it starts the next script.
     */
    private var again: (() -> Unit)? = null
    private var attempts = 0

    /** Belongs to one connection, so nothing arrives from an earlier process. */
    private inner class Incoming : Handler(Looper.getMainLooper()) {
        val messenger = Messenger(this)

        private fun ready() {
            if (incoming === this) send(Message.obtain(null, PythonService.MSG_READY))
        }

        override fun handleMessage(msg: Message) {
            if (incoming !== this) return
            again = null
            if (msg.what != PythonService.MSG_EVENTS) return
            listener(events(msg.data.getString(PythonService.KEY_TEXT)!!))
            // The listener may have stopped the script.
            if (incoming !== this) return
            // A script that prints without end would otherwise keep the app so
            // busy that taps, such as on Stop, have to wait. The second pause
            // starts once the screen has been drawn.
            postDelayed({ postDelayed(::ready, PAUSE_MILLIS) }, PAUSE_MILLIS)
        }
    }

    private var incoming: Incoming? = null

    override fun run(program: String) {
        attempts = 0
        again = { sendProgram(program) }
        sendProgram(program)
    }

    private fun sendProgram(program: String) {
        val (read, write) = ParcelFileDescriptor.createPipe()
        thread {
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(write).use { it.write(program.toByteArray()) }
            } catch (_: IOException) {
                // Python was stopped before it had read everything.
            }
        }
        val message = Message.obtain(null, PythonService.MSG_RUN)
        message.data = Bundle().apply { putParcelable(PythonService.KEY_PROGRAM, read) }
        start(message)
    }

    override fun line(line: String) {
        attempts = 0
        // Elsewhere the line wouldn't find the variables that it is about.
        again = if (service == null) ({ start(text(PythonService.MSG_LINE, line)) }) else null
        start(text(PythonService.MSG_LINE, line))
    }

    override fun answer(line: String) = send(text(PythonService.MSG_ANSWER, line))

    override fun stop() {
        if (connection == null && again == null) return
        again = null
        try {
            service?.send(Message.obtain(null, PythonService.MSG_STOP))
        } catch (_: RemoteException) {
            // Already gone.
        }
        lost(tr("Stopped"))
    }

    override fun close() {
        listener = {}
        stop()
    }

    private fun text(what: Int, text: String) = Message.obtain(null, what).apply {
        data = Bundle().apply { putString(PythonService.KEY_TEXT, text) }
    }

    private fun start(message: Message) {
        if (service != null) {
            send(message)
            return
        }
        waiting = message
        if (connection != null) return
        incoming = Incoming()
        val connecting = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, binder: IBinder) {
                if (connection !== this) return
                service = Messenger(binder)
                waiting?.let(::send)
                waiting = null
            }

            override fun onServiceDisconnected(name: ComponentName) {
                if (connection === this) lost(tr(DIED))
            }
        }
        connection = connecting
        context.bindService(Intent(context, PythonService::class.java), connecting, Context.BIND_AUTO_CREATE)
    }

    private fun send(message: Message) {
        message.replyTo = incoming?.messenger
        try {
            service?.send(message)
        } catch (_: RemoteException) {
            lost(tr(DIED))
        }
    }

    private fun lost(reason: String) {
        connection?.let(context::unbindService)
        connection = null
        service = null
        incoming = null
        waiting = null
        val retry = again
        if (retry != null && ++attempts <= MAX_RETRIES) {
            main.postDelayed({ if (again === retry) retry() }, RETRY_MILLIS * attempts)
            return
        }
        again = null
        listener(listOf(JSONObject().put("type", "lost").put("text", reason)))
    }

    private companion object {
        const val MAX_RETRIES = 4
        const val RETRY_MILLIS = 100L
        const val PAUSE_MILLIS = 50L
        val DIED = word("Python stopped unexpectedly. The script may have used too much memory.")
    }
}
